"""Reviewed staged74 ->76 rollout. Default inert; no SSH/provider client.

Root runs this frozen control on the known staging host. Prepare is read-only
except a new private plan. Quiesce/export, install and deadline recovery are
explicit execution actions. Only api/web/presentation may be replaced. No old74
API can be selected after the atomic schema transaction commits76.
"""
from pathlib import Path
import argparse,datetime,hashlib,json,os,re,subprocess,sys,time,uuid
try:import fcntl
except ImportError:fcntl=None
from urllib.request import build_opener,ProxyHandler
import remote_candidate as candidate
import service_specs as specs
from data_snapshot import columns,snapshot
from migration_sql import atomic_upgrade

BASE=Path('/opt/azums/rsg02/browser-wallet-rollout')
PG='azums-staging-postgres-1'
WORKERS=['payment-worker','native-observer','mailer']
NOW=lambda:datetime.datetime.now(datetime.timezone.utc)

def load(path):return json.loads(Path(path).read_text())
def save(path,value):candidate.save(path,value)
def call(args,seconds=30,**kwargs):return candidate.command(args,timeout=seconds,**kwargs).stdout
def inspect(name):return json.loads(call(['docker','inspect',name],15))[0]
def schema():return sql("SELECT count(*)||'|'||max(version)||'|'||count(*) FILTER(WHERE NOT success) FROM _sqlx_migrations;")
def sql(statement,actor='azums_staging',seconds=60):
    return call(['docker','exec','-i','--env','PGOPTIONS=-c statement_timeout=60000 -c lock_timeout=5000',PG,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',actor,'-d','azums_staging'],seconds,input=statement.encode()).decode().strip()
def private(path):
    assert path.resolve().is_relative_to(BASE) and path.resolve()!=BASE and not path.is_symlink()
    path.mkdir(mode=0o700);path.chmod(0o700)
def digest(value):return candidate.canonical(value)

def stable_container(value):
    return {'id':value['Id'],'image':value['Image'],'running':value['State']['Running'],'started':value['State']['StartedAt'],'pid':value['State']['Pid'],'restarts':value['RestartCount'],'mounts':value['Mounts'],'networks':{k:v['IPAddress'] for k,v in value['NetworkSettings']['Networks'].items()}}

def preserved():
    ids=call(['docker','ps','--all','--quiet'],15).decode().split()
    result={}
    if ids:
        for row in json.loads(call(['docker','inspect',*ids],30)):
            name=row['Name'].lstrip('/')
            if name in ['azums-staging-'+s+'-1' for s in ['api','web','presentation']]:continue
            result[name]=stable_container(row)
    return result

def boundaries(plan):
    assert preserved()==plan['preserved_containers'],'a non-target container changed; never restart it here'
    for service in WORKERS:
        row=inspect('azums-staging-'+service+'-1')
        assert not row['State']['Running'],'financial/indexer/mailer workers must remain paused'
    pg=inspect(PG);assert pg['Image']==specs.PG and pg['State']['Running']
    labels=pg['Config']['Labels'];assert labels['com.docker.compose.project']=='azums-staging' and labels['com.docker.compose.service']=='postgres'

def owned_plan(path):
    path=path.resolve();assert path.name=='plan.json' and path.is_relative_to(BASE) and not path.is_symlink()
    plan=load(path);folder=Path(plan['candidate']);accepted=candidate.validate(folder);candidate.client_config(folder)
    assert accepted['source_fingerprint']==plan['source_fingerprint'] and path.parent.parent==folder
    assert digest(plan['request'])==plan['request_sha256']
    for name,expected in plan['control_hashes'].items():assert candidate.sha(Path(__file__).parent/name)==expected
    for name,expected in plan['specs_sha256'].items():assert candidate.sha(path.parent/name)==expected
    for name,expected in plan['proofs'].items():assert candidate.sha(Path(name))==expected
    assert candidate.sha(Path(specs.API_COMPOSE))==plan['donor_api_sha256'] and candidate.sha(Path(specs.UI_COMPOSE))==plan['donor_ui_sha256']
    return plan

def proof(folder,path,status,source):
    path=path.resolve();assert path.is_relative_to(folder) and not path.is_symlink()
    value=load(path);assert value['status']==status and value['source_fingerprint']==source
    assert value['provider_requests']==0
    return value

def prepare(folder,build_path,runtime_path,ui_path):
    folder=folder.resolve();accepted=candidate.validate(folder);candidate.client_config(folder);source=accepted['source_fingerprint']
    build=proof(folder,build_path,'PASS_CANDIDATE_LINUX_COMPILE_AND_PORTABLE_LOAD_PENDING_RUNTIME',source)
    runtime=proof(folder,runtime_path,'PASS_ACTUAL_SCHEMA76_LINUX_STARTUP_AND_AUTHORITY',source)
    ui=proof(folder,ui_path,'PASS_PORTABLE_FRONTEND_AND_ACTUAL_LINUX_RUNTIME',source)
    assert runtime['actual_staging_data_tested'] and build['cleanup']==0 and ui['cleanup']==0 and all(row['removed'] for row in runtime['cleanup'])
    artifacts={row['role']:row for row in build['artifacts']};api=artifacts['staging-browser-wallet']['image_id'];closed=artifacts['schema-compatible-closed-recovery']['image_id'];web=ui['image_id']
    assert runtime['api_image']==api and runtime['closed_image']==closed
    for image in [api,closed,web]:
        meta=candidate.metadata(image);assert meta['Os']=='linux' and meta['Architecture']=='amd64' and meta['Config']['Labels']['com.azums.source-sha256']==source
    donor_api=load(specs.API_COMPOSE);donor_ui=load(specs.UI_COMPOSE)
    actual={service:inspect('azums-staging-'+service+'-1') for service in ['api','web','presentation']}
    prepared=specs.prepare(donor_api,donor_ui,api,closed,web,source,actual)
    assert schema()=='74|74|0' and sql("SELECT environment FROM azums_environment WHERE singleton;")=='staging'
    work=folder/('rollout-'+uuid.uuid4().hex[:12]);private(work)
    for name,value in prepared.items():save(work/(name+'.compose.json'),value)
    save(work/'original-api.compose.json',donor_api);save(work/'original-ui.compose.json',donor_ui)
    statement=atomic_upgrade(folder/'source');(work/'atomic76.sql').write_text(statement);(work/'atomic76.sql').chmod(0o600)
    request={'source_fingerprint':source,'schema':'74->76 atomic','api':api,'closed':closed,'ui':web,'provider_requests':0,'workers':'remain stopped','maximum_maintenance_seconds':900,'backup_limit_bytes':256*2**20,'backup_deadline_seconds':180}
    plan={'candidate':str(folder),'source_fingerprint':source,'request':request,'request_sha256':digest(request),'donor_api_sha256':candidate.sha(Path(specs.API_COMPOSE)),'donor_ui_sha256':candidate.sha(Path(specs.UI_COMPOSE)),'control_hashes':{name:candidate.sha(Path(__file__).parent/name) for name in ['deploy_remote.py','service_specs.py','migration_sql.py','grants.py','data_snapshot.py','remote_candidate.py','image_identity.py']},'specs_sha256':{p.name:candidate.sha(p) for p in work.iterdir() if p.is_file()},'preserved_containers':preserved(),'proofs':{str(path):candidate.sha(path) for path in [build_path,runtime_path,ui_path]}}
    save(work/'plan.json',plan);boundaries(plan)
    print(json.dumps({'status':'PASS_PREPARED_SCHEMA76_ROLLOUT','plan':str(work/'plan.json'),'request_sha256':plan['request_sha256'],'live_service_changes':0,'provider_requests':0}),flush=True)

def deadline(folder):return datetime.datetime.fromisoformat(load(folder/'maintenance.json')['deadline_utc'])
def remaining(folder,reserve=0):
    value=(deadline(folder)-NOW()).total_seconds()-reserve;assert value>0,'maintenance deadline reserve reached';return value
def compose(folder,filename,services,seconds=60):
    return call(['docker','compose','-p','azums-staging','-f',str(folder/filename),'up','-d','--no-deps','--pull','never',*services],seconds)

def ready(folder,plan,closed=False):
    api=inspect('azums-staging-api-1');assert api['State']['Running'] and api['Image']==plan['request']['closed' if closed else 'api']
    desired=load(folder/('closed.compose.json' if closed else 'api.compose.json'))['services']['api']
    assert {(m['Source'],m['Destination'],not m['RW']) for m in api['Mounts']}=={(m['source'],m['target'],m['read_only']) for m in desired['volumes']}
    assert len(api['Mounts'])==3 and api['Config']['User']=='10001:10001' and api['HostConfig']['ReadonlyRootfs']
    environment=dict(value.split('=',1) for value in api['Config']['Env'] if '=' in value)
    assert {k:v for k,v in environment.items() if k.startswith('AZUMS_')}==desired['environment']
    assert {k:v['IPAddress'] for k,v in api['NetworkSettings']['Networks'].items()}==specs.IPS['api']
    opener=build_opener(ProxyHandler({}));until=time.monotonic()+20
    while time.monotonic()<until:
        try:
            with opener.open('http://172.29.45.41:8080/health/ready',timeout=1) as response:
                assert response.status==200 and json.load(response)['environment']=='staging';break
        except OSError:time.sleep(.25)
    else:raise AssertionError('actual staging ready deadline exceeded')
    boundaries(plan)

def recovery_choice(journal):
    if journal=='74|74|0':return 'original-api.compose.json'
    if journal=='76|76|0':return 'closed.compose.json'
    raise AssertionError('unexpected journal: leave API stopped; never guess a rollback')

def recover(path,reason):
    plan=owned_plan(path);folder=path.parent
    if (folder/'completed.json').exists() or (folder/'recovered.json').exists():return
    # Stop admissions immediately, before waiting for an in-flight atomic DDL
    # transaction to end. Server transaction_timeout bounds it to120s. Sharing
    # the SQLx advisory key then makes the committed journal choice definitive.
    call(['docker','stop','--time','10','azums-staging-api-1'],20)
    lock=0x3d32ad9e*__import__('zlib').crc32(b'azums_staging')
    sql("BEGIN;SET LOCAL statement_timeout='135s';SELECT pg_advisory_xact_lock("+str(lock)+"::bigint);COMMIT;",seconds=145)
    selected=recovery_choice(schema());boundaries(plan)
    if (folder/'before.json').exists():
        before=load(folder/'before.json');assert snapshot(sql,before['columns'])==before['snapshot'],'old durable financial state changed; leave API stopped'
    compose(folder,selected,['api'],60)
    if selected=='closed.compose.json':ready(folder,plan,True)
    else:assert inspect('azums-staging-api-1')['Image']==specs.OLD_API
    # Old presentation remains compatible in a closed fallback. No backend74
    # binary can be launched against committed schema76.
    compose(folder,'original-ui.compose.json',['web','presentation'],60);boundaries(plan)
    save(folder/'recovered.json',{'status':'RECOVERED_CLOSED76' if selected=='closed.compose.json' else 'RECOVERED_ORIGINAL74','reason':reason,'schema':schema(),'provider_requests':0,'workers_paused':True})

def quiesce_export(path):
    plan=owned_plan(path);folder=path.parent;boundaries(plan);assert schema()=='74|74|0'
    assert not (folder/'maintenance.json').exists(),'one-use maintenance start; never retry export automatically'
    save(folder/'maintenance.json',{'started_utc':NOW().isoformat(),'deadline_utc':(NOW()+datetime.timedelta(seconds=900)).isoformat()})
    with (folder/'watchdog.private.log').open('xb') as log:
        process=subprocess.Popen([sys.executable,str(Path(__file__).resolve()),'--watchdog',str(path)],stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT,start_new_session=True,close_fds=True)
    save(folder/'watchdog.json',{'pid':process.pid,'deadline_utc':deadline(folder).isoformat(),'scope':'only exact three staging target services; no provider calls'})
    for _ in range(50):
        assert process.poll() is None,'owned deadline watchdog did not start'
        if (folder/'watchdog-started.json').exists():break
        time.sleep(.1)
    else:raise AssertionError('owned deadline watchdog startup was not acknowledged')
    assert load(folder/'watchdog-started.json')['pid']==process.pid
    call(['docker','stop','--time','20','azums-staging-api-1'],30);assert not inspect('azums-staging-api-1')['State']['Running']
    # Never terminate somebody else's transaction. Unexpected writers block.
    assert sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND backend_type='client backend' AND state IS DISTINCT FROM 'idle';")=='0','active database work remains; recover rather than kill'
    retained=columns(sql);before={'columns':retained,'snapshot':snapshot(sql,retained)};save(folder/'before.json',before)
    args=['docker','exec','--env','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=120000 -c lock_timeout=5000',PG,'pg_dump','-U','azums_staging','-d','azums_staging','--format=custom','--no-owner','--no-acl','--lock-wait-timeout=5s']
    n=0;h=hashlib.sha256();env={k:v for k,v in os.environ.items() if k.upper() in {'PATH','HOME','LANG','LC_ALL','TMPDIR'}};env.update(DOCKER_HOST='unix:///var/run/docker.sock',DOCKER_CONFIG=str(candidate.CLIENT_CONFIG))
    with (folder/'export.private.stderr').open('xb') as errors:
        dump=subprocess.Popen(args,env=env,stdout=subprocess.PIPE,stderr=errors)
        timer=__import__('threading').Timer(150,dump.kill);timer.start()
        try:
            for chunk in iter(lambda:dump.stdout.read(65536),b''):
                n+=len(chunk);assert n<=256*2**20,'encrypted backup size bound';remaining(folder,180);h.update(chunk);sys.stdout.buffer.write(chunk)
            sys.stdout.buffer.flush();assert dump.wait(timeout=10)==0
        finally:
            timer.cancel()
            if dump.poll() is None:dump.kill();dump.wait(timeout=10)
    assert n>5 and snapshot(sql,retained)==before['snapshot'];boundaries(plan)
    save(folder/'export-completed.json',{'plaintext_bytes':n,'plaintext_sha256':h.hexdigest(),'before_sha256':digest(before),'provider_requests':0})

def install(path,backup_receipt):
    plan=owned_plan(path);folder=path.parent;boundaries(plan);remaining(folder,240)
    assert not (folder/'completed.json').exists() and not (folder/'recovered.json').exists() and not (folder/'install-started.json').exists()
    receipt=load(backup_receipt);export=load(folder/'export-completed.json');before=load(folder/'before.json')
    assert receipt['status']=='PASS_SOURCE74_ENCRYPTED_BACKUP_AND_NATIVE_RESTORE' and receipt['expected_snapshot_sha256']==export['before_sha256']
    assert receipt['export']=={k:export[k] for k in ['plaintext_bytes','plaintext_sha256']}
    assert receipt['all_source74_row_projections_preserved'] and receipt['journal_and_sequences_preserved']
    assert schema()=='74|74|0' and snapshot(sql,before['columns'])==before['snapshot']
    assert not inspect('azums-staging-api-1')['State']['Running']
    save(folder/'install-started.json',{'at_utc':NOW().isoformat(),'backup_receipt_sha256':candidate.sha(backup_receipt)})
    statement=(folder/'atomic76.sql').read_bytes().decode('utf-8');assert statement==atomic_upgrade(Path(plan['candidate'])/'source')
    sql(statement,'azums_staging_migrator',seconds=135)
    assert schema()=='76|76|0' and snapshot(sql,before['columns'])==before['snapshot']
    save(folder/'data-preserved.json',{'status':'PASS_ALL_ORIGINAL74_PROJECTIONS_JOURNAL_AND_SEQUENCES'})
    remaining(folder,120);compose(folder,'api.compose.json',['api'],60);ready(folder,plan)
    remaining(folder,60);compose(folder,'ui.compose.json',['web','presentation'],60)
    for service in ['web','presentation']:
        actual=inspect('azums-staging-'+service+'-1');assert actual['Image']==plan['request']['ui'] and actual['State']['Running'] and not actual['Mounts']
        assert {k:v['IPAddress'] for k,v in actual['NetworkSettings']['Networks'].items()}==specs.IPS[service]
    ready(folder,plan);remaining(folder)
    save(folder/'completed.json',{'status':'PASS_STAGING76_BROWSER_REGISTRATION_ROLLOUT','source_fingerprint':plan['source_fingerprint'],'schema':76,'all_original_rows_preserved':True,'workers_paused':True,'provider_requests':0,'wallet_creation_performed':False,'financial_effects_enabled':False})
    print(json.dumps(load(folder/'completed.json')),flush=True)

def watchdog(path):
    plan=owned_plan(path);folder=path.parent
    save(folder/'watchdog-started.json',{'pid':os.getpid(),'started_utc':NOW().isoformat(),'deadline_utc':deadline(folder).isoformat()})
    while NOW()<deadline(folder):
        if (folder/'completed.json').exists() or (folder/'recovered.json').exists():return
        time.sleep(min(1,max(.1,(deadline(folder)-NOW()).total_seconds())))
    with (folder/'operation.lock').open('a') as lock:
        # Stop admissions even if a crashed/slow main process retains its lock.
        if not (folder/'completed.json').exists():call(['docker','stop','--time','10','azums-staging-api-1'],20)
        fcntl.flock(lock,fcntl.LOCK_EX);recover(path,'hard maintenance deadline')

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--execute',action='store_true');parser.add_argument('--watchdog',type=Path);parser.add_argument('--action',choices=['prepare','quiesce-export','install','recover']);parser.add_argument('--folder',type=Path);parser.add_argument('--plan',type=Path);parser.add_argument('--build-proof',type=Path);parser.add_argument('--runtime-proof',type=Path);parser.add_argument('--ui-proof',type=Path);parser.add_argument('--backup-receipt',type=Path);args=parser.parse_args()
    if args.watchdog:watchdog(args.watchdog.resolve());return
    if not args.execute:print(json.dumps({'status':'INERT_STAGING76_ROLLOUT_CONTROL','provider_requests':0,'service_changes':0}));return
    assert fcntl is not None and os.name=='posix','actual staging rollout is Linux-only'
    if args.action=='prepare':
        assert args.folder and args.build_proof and args.runtime_proof and args.ui_proof;prepare(args.folder,args.build_proof,args.runtime_proof,args.ui_proof);return
    assert args.plan;args.plan=args.plan.resolve();owned_plan(args.plan)
    with (args.plan.parent/'operation.lock').open('a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        try:
            if args.action=='quiesce-export':quiesce_export(args.plan)
            elif args.action=='install':assert args.backup_receipt;install(args.plan,args.backup_receipt)
            elif args.action=='recover':recover(args.plan,'explicit closed recovery')
            else:raise AssertionError('explicit reviewed action required')
        except BaseException:
            if (args.plan.parent/'maintenance.json').exists():
                try:recover(args.plan,'caught rollout failure')
                except BaseException:pass
            raise

if __name__=='__main__':main()
