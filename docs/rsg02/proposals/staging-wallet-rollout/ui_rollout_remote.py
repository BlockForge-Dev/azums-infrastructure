"""Replace only two staging presentation services using the prepended pure spec."""
import datetime,hashlib,json,os,pathlib,subprocess,sys,time
from urllib.request import build_opener,ProxyHandler,Request
ROOT=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
MANIFEST='sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0'
CONFIG='sha256:5ad25d3965ee33024c2eedf8e78ea6f1eabc038317f9aa859d6617087e73399b'
ARCHIVE='610b56ed41324c79ee220f0b4c05996fb4872185664d77ace40a7d28c3d7b9e3'
SOURCE='c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03'
folder=None;phase='header';changed=False;rollback=None;deadline=time.monotonic()+570
def run(args,seconds=30):
    p=subprocess.run(args,capture_output=True,timeout=min(seconds,max(1,deadline-time.monotonic())))
    if p.returncode:raise RuntimeError('Bounded staging UI operation failed; raw output withheld')
    return p.stdout
def inspect(name):return json.loads(run(['docker','inspect','azums-staging-'+name+'-1']))[0]
def save(name,value):
    with (folder/name).open('x') as output:json.dump(value,output,indent=2);output.flush();os.fsync(output.fileno())
def ready(service):
    item=inspect(service);networks=item['NetworkSettings']['Networks'];key='azums_hosted_ingress' if 'azums_hosted_ingress' in networks else next(iter(networks))
    address=networks[key]['IPAddress'];port=8080 if service=='presentation' else 3000;opener=build_opener(ProxyHandler({}))
    for _ in range(40):
        try:
            request=Request('http://'+address+':'+str(port)+'/app/wallets',headers={'Host':'staging.getazums.com'})
            with opener.open(request,timeout=2) as response:
                content=response.read(8*1024**2+1)
                if response.status==200 and len(content)<=8*1024**2 and b'<html' in content.lower():return {'status':200,'html_sha256':hashlib.sha256(content).hexdigest()}
        except Exception:time.sleep(.25)
    raise RuntimeError('Local presentation readiness failed')
try:
    header=json.loads(sys.stdin.buffer.readline(65537));assert header['source_sha256']==SOURCE and header['archive_sha256']==ARCHIVE and header['archive_bytes']==82852352
    assert header['image_manifest']==MANIFEST
    old={name:inspect(name) for name in ['web','presentation']};new_spec=prepare(old,MANIFEST)
    api=inspect('api');pg=inspect('postgres');assert api['Image']=='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b' and api['State']['Running'] and pg['State']['Running']
    for name in ['payment-worker','native-observer','mailer']:assert not inspect(name)['State']['Running']
    os.umask(0o077);folder=ROOT/'ui_enrollment_c78eaf2d3100';folder.mkdir(mode=0o700)
    save('before.private.json',old)
    archive=folder/'ui-verified-oci.tar';digest=hashlib.sha256();left=header['archive_bytes']
    with archive.open('xb') as output:
        while left:
            chunk=sys.stdin.buffer.read(min(65536,left));assert chunk;output.write(chunk);digest.update(chunk);left-=len(chunk)
        output.flush();os.fsync(output.fileno())
    assert digest.hexdigest()==ARCHIVE and not sys.stdin.buffer.read(1)
    phase='load_verified_ui_image';run(['docker','load','--input',str(archive)],seconds=120)
    image=json.loads(run(['docker','image','inspect','azums-wallet-ui:c78eaf2d3100']))[0]
    assert image['Id'] in [MANIFEST,CONFIG] and image['Config']['Labels']['com.azums.accepted-source']==SOURCE and image['Config']['User']=='node'
    for item in new_spec['services'].values():item['image']=image['Id']
    old_spec=json.loads(json.dumps(new_spec))
    for item in old_spec['services'].values():item['image']=OLD
    save('new.compose.json',new_spec);save('rollback.compose.json',old_spec);rollback=folder/'rollback.compose.json'
    phase='replace_two_ui_services_once';save('dispatch.json',{'phase':phase,'provider_requests':0,'backend_unchanged':True});changed=True
    run(['docker','compose','-p','azums-staging','-f',str(folder/'new.compose.json'),'up','-d','--no-deps','--pull','never','web','presentation'],seconds=120)
    checks={name:ready(name) for name in ['web','presentation']}
    for name in ['web','presentation']:
        item=inspect(name);assert item['Image']==image['Id'] and not item['Mounts'] and not item['HostConfig'].get('PortBindings')
        assert all(item['NetworkSettings']['Networks'][n]['IPAddress']==v['IPAddress'] for n,v in old[name]['NetworkSettings']['Networks'].items())
    assert inspect('api')['Id']==api['Id'] and inspect('postgres')['Id']==pg['Id']
    for name in ['payment-worker','native-observer','mailer']:assert not inspect(name)['State']['Running']
    result={'status':'PASS_TWO_STAGING_UI_SERVICES_UPDATED','frontend_source_sha256':SOURCE,'image_manifest':MANIFEST,'host_image_id':image['Id'],'archive_sha256':ARCHIVE,'checks':checks,'backend_and_database_containers_unchanged':True,'provider_requests':0,'wallet_created':False,'financial_workers_paused':True,'gateway_ips_preserved':True,'no_secrets_mounted':True,'completed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
    save('completed.json',result);print(json.dumps(result),flush=True)
except BaseException as error:
    recovered=False
    if changed and rollback:
        try:
            run(['docker','compose','-p','azums-staging','-f',str(rollback),'up','-d','--no-deps','--pull','never','web','presentation'],seconds=120)
            ready('web');ready('presentation');recovered=True
        except Exception:pass
    result={'status':'FAILED_OR_UNCERTAIN_NO_RETRY','phase':phase,'failure_type':type(error).__name__,'old_ui_restored_and_ready':recovered,'provider_requests':0,'backend_migration_or_rollback_attempted':False}
    if folder and folder.is_dir():
        try:save('failure.json',result)
        except Exception:pass
    print(json.dumps(result),flush=True);sys.exit(1)
