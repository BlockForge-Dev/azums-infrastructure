"""Fresh read-only staging metadata for the user-requested browser wallet rollout."""
from pathlib import Path
import argparse, datetime, json, os, subprocess

ROOT = Path(__file__).resolve().parents[4]
REMOTE = r'''
import json, subprocess, pathlib
def run(args, seconds=12):
 try:
  p=subprocess.run(args,capture_output=True,text=True,timeout=seconds)
  return {'exit_code':p.returncode,'stdout':p.stdout[:40000]}
 except subprocess.TimeoutExpired:return {'exit_code':124,'stdout':''}
 except FileNotFoundError:return {'exit_code':127,'stdout':''}
out={'scope':'READ_ONLY_BROWSER_WALLET_ROLLOUT_METADATA','provider_requests':0,'remote_mutations':False}
out['images']={}
for image in ['rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55','node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9','postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675','debian:bookworm-slim@sha256:99c0b25c46d0214d5a2091092e7908907dcaecd6a962cde0ac700acee222b6f3']:
 p=run(['docker','image','inspect',image,'--format','{{json .Id}}|{{json .Os}}|{{json .Architecture}}|{{json .Size}}'])
 out['images'][image]=p
out['vendor_directories']=run(['find','/opt/azums','-maxdepth','5','-type','d','-name','vendor','-print'])
out['rust_version']=run(['rustc','--version']);out['cargo_version']=run(['cargo','--version'])
out['containers']=[]
for service in ['api','web','presentation','postgres','payment-worker','native-observer','mailer']:
 name='azums-staging-'+service+'-1';p=run(['docker','inspect',name])
 if p['exit_code']!=0:out['containers'].append({'name':name,'inspection_exit_code':p['exit_code']});continue
 c=json.loads(p['stdout'])[0];env=dict(v.split('=',1) for v in c['Config'].get('Env',[]) if '=' in v)
 assert c['Config']['Labels'].get('com.docker.compose.project')=='azums-staging'
 out['containers'].append({'name':name,'running':c['State']['Running'],'image_id':c['Image'],'image':c['Config']['Image'],'labels':c['Config']['Labels'],'networks':{k:{'ip':v['IPAddress']} for k,v in c['NetworkSettings']['Networks'].items()},'mounts':[{'source':m['Source'],'target':m['Destination'],'read_only':not m['RW']} for m in c['Mounts']],'environment_names':sorted(env)})
query="""BEGIN READ ONLY;
SELECT json_build_object('enrollments',(SELECT json_agg(json_build_object('id',id,'state',state,'dispatch_attempts',dispatch_attempts,'manual_attempt_id',manual_attempt_id,'provider_suborganization',provider_suborganization,'provider_wallet',provider_wallet,'expires_at',expires_at)) FROM native_wallet_enrollments WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'), 'oneoffs',(SELECT json_agg(json_build_object('id',id,'state',state,'dispatch_attempts',dispatch_attempts,'closed',closed_at IS NOT NULL,'provider_activity',provider_activity,'provider_child',provider_child)) FROM turnkey_oneoff_creations WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'), 'original_dispositions',(SELECT count(*) FROM turnkey_original_case_dispositions),'oneoff_resolutions',(SELECT count(*) FROM turnkey_oneoff_resolutions),'native_replies',(SELECT count(*) FROM turnkey_native_provider_replies),'founder_active_mfa_sessions',(SELECT count(*) FROM iam_sessions WHERE user_id='163af4f1-ed18-4aad-ba8f-a791e2464c2e' AND mfa_verified AND expires_at>clock_timestamp()));
COMMIT;"""
out['wallet_metadata']=run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=10000 -c lock_timeout=3000','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',query],15)
print(json.dumps(out))
'''

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--execute',action='store_true')
    parser.add_argument('--wallet-only',action='store_true')
    args=parser.parse_args()
    if not args.execute:
        print(json.dumps({'status':'INERT_READ_ONLY_STAGING_METADATA','provider_requests':0}));return
    state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text(encoding='utf-8'))
    client=Path(os.environ['SYSTEMROOT'])/'System32/OpenSSH/ssh.exe'
    folder=ROOT/'.local/rsg02'/('browser-rollout-metadata-'+datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ'));folder.mkdir()
    command=[str(client),'-F','NUL','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','UserKnownHostsFile='+str(ROOT/'.local/deploy-keys/known_hosts'),'-o','GlobalKnownHostsFile=NUL','-o','UpdateHostKeys=no','-o','IdentitiesOnly=yes','-o','IdentityAgent=none','-o','ForwardAgent=no','-o','ClearAllForwardings=yes','-o','ConnectionAttempts=1','-o','ConnectTimeout=12','-o','ServerAliveInterval=15','-o','ServerAliveCountMax=2','-i',state['private_key'],state['user']+'@'+state['host'],'python3 -']
    remote=REMOTE
    if args.wallet_only:
        remote=REMOTE[:REMOTE.index("out={'scope'")]+"out={'scope':'READ_ONLY_WALLET_CASE_METADATA','provider_requests':0,'remote_mutations':False}\n"+REMOTE[REMOTE.index('query='):];compile(remote,'read_only_wallet_metadata','exec')
    result=subprocess.run(command,input=remote.encode(),capture_output=True,timeout=180)
    assert len(result.stdout)<500000
    if result.returncode:
        (folder/'failure.stderr').write_bytes(result.stderr[:12000]);raise RuntimeError('Read-only metadata failed; private diagnostics retained')
    record=json.loads(result.stdout);(folder/'metadata.json').write_text(json.dumps(record,indent=2),encoding='utf-8')
    print(json.dumps({'status':'PASS_READ_ONLY_METADATA','folder':str(folder.relative_to(ROOT)),'provider_requests':0,'remote_mutations':False}))

if __name__=='__main__':main()
