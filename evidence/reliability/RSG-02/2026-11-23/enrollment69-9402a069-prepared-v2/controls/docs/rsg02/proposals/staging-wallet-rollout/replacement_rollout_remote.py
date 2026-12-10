"""Prepared staging-only quiesce/export and one guarded schema69 API upgrade.

Execution requires a separately approved, source-bound controller. APPROVED is
prepended by that controller from its frozen manifest, never a browser request.
This file itself has no SSH client, provider adapter or wallet activation path.
"""
import datetime,hashlib,json,os,pathlib,re,subprocess,sys,time
from urllib.request import build_opener,ProxyHandler
BASE=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
OLD_IMAGE='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
UI='sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0'
phase='header';folder=None

def call(args,seconds=30,**kwargs):
    remaining=(deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()
    assert remaining>0,'bounded maintenance allowance exhausted'
    result=subprocess.run(args,capture_output=True,timeout=min(seconds,remaining),**kwargs)
    if result.returncode:raise RuntimeError('staging rollout failed in '+phase+'; raw output withheld')
    return result.stdout
def inspect(name):
    value=json.loads(call(['docker','inspect',name],15))[0]
    if name.startswith('azums-staging-') and name.endswith('-1'):
        labels=value['Config']['Labels'];service=name.removeprefix('azums-staging-').removesuffix('-1')
        assert labels.get('com.docker.compose.project')=='azums-staging' and labels.get('com.docker.compose.service')==service
    return value
def sql(statement):
    return call(['docker','exec','-i','-e','PGOPTIONS=-c statement_timeout=30000 -c lock_timeout=5000',
      'azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging'],input=statement.encode()).decode().strip()
def save(name,value):
    with (folder/name).open('x') as out:json.dump(value,out,indent=2);out.flush();os.fsync(out.fileno())
def mark(name):
    global phase
    phase=name;save(name+'.json',{'phase':name,'at_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'provider_requests':0})
def unchanged_services():
    for service in ('web','presentation'):
        item=inspect('azums-staging-'+service+'-1')
        assert item['Image']==UI and item['State']['Running']
    for service in ('payment-worker','native-observer','mailer'):
        item=inspect('azums-staging-'+service+'-1');assert not item['State']['Running']
def snapshot():
    query="CREATE TEMP TABLE prep69_snapshot(name text,n bigint,h text); DO $$ DECLARE t text; BEGIN FOR t IN SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename LOOP EXECUTE format($q$INSERT INTO prep69_snapshot SELECT %L,count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(x)::text,E'\\n' ORDER BY to_jsonb(x)::text COLLATE \"C\"),''),'UTF8')),'hex') FROM public.%I x$q$,t,t); END LOOP; END $$; SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM prep69_snapshot;"
    tables=json.loads(sql(query))
    sequences=sql("SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public')s;")
    return {'tables':tables,'sequences_sha256':hashlib.sha256(sequences.encode()).hexdigest()}
def canonical_before():
    assert sql("SELECT count(*) FROM _sqlx_migrations WHERE success;")=='68'
    assert sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17';")=='unknown|1|true'
    assert sql("SELECT (SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670')+(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670')+(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8');")=='0'
def same_identity_boundary(base,current):
    common=base['services']['api']
    actual={(m['Source'],m['Destination'],not m['RW']) for m in current['Mounts']}
    desired={(m['source'],m['target'],m['read_only']) for m in common['volumes']}
    assert actual==desired and len(actual)==3,'existing identity/database source mounts must be retained'
    env=dict(x.split('=',1) for x in current['Config']['Env'] if '=' in x)
    assert {key:value for key,value in env.items() if key.startswith('AZUMS_')}==common['environment']
def ready(allowed=None):
    current=inspect('azums-staging-api-1');assert current['Image'] in (allowed or APPROVED['image_ids']) and current['State']['Running']
    address=current['NetworkSettings']['Networks']['azums_hosted_ingress']['IPAddress']
    opener=build_opener(ProxyHandler({}))
    for _ in range(60):
        try:
            with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:
                if response.status==200 and json.load(response).get('environment')=='staging':break
        except Exception:time.sleep(.25)
    else:raise RuntimeError('new API readiness not accepted')
    assert len(current['Mounts'])==3 and not any(any(x in m['Destination'] for x in ['operator','migrator','turnkey','alchemy','paystack','manual-wallet']) for m in current['Mounts'])
    env=dict(x.split('=',1) for x in current['Config']['Env'] if '=' in x)
    assert all(env.get(name)=='false' for name in ('AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED'))
    unchanged_services();return current

def verify_projection(before):
    current=snapshot()
    query=r'''SELECT json_build_object('rows',count(*),'sha256',encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(x)::text,E'\n' ORDER BY to_jsonb(x)::text COLLATE "C"),''),'UTF8')),'hex')) FROM (SELECT * FROM _sqlx_migrations WHERE version<=68)x;'''
    journal=json.loads(sql(query))
    assert all(current['tables'].get(name)==value for name,value in before['tables'].items() if name!='_sqlx_migrations')
    assert journal==before['tables']['_sqlx_migrations'] and current['sequences_sha256']==before['sequences_sha256']

def recover(base,foundation,namespace,header):
    assert not (folder/'recovery_started.json').exists();mark('recovery_started')
    migration_name='azums-preparation69-migrator-'+header['operation'].removeprefix('preparation69_')
    check=subprocess.run(['docker','inspect',migration_name],capture_output=True,timeout=15)
    if check.returncode==0:
        item=json.loads(check.stdout)[0]
        assert item['Image'] in APPROVED['image_ids'] and item['Config']['Labels'].get('azums.test')=='preparation69-migrator'
        if item['State']['Running']:call(['docker','stop','--time','10',migration_name],30)
    revision=sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')
    if revision=='68':
        if (folder/'before.private.json').exists():assert snapshot()==json.loads((folder/'before.private.json').read_text())
        else:assert not (folder/'install_started.json').exists()
        call(['docker','compose','-p','azums-staging','-f',str(foundation/'api.compose.json'),'up','-d','--no-deps','--pull','never','api'],90)
        ready([OLD_IMAGE]);result={'status':'RECOVERED_ORIGINAL_SCHEMA68_API_UPGRADE_NOT_ACCEPTED','provider_requests':0,'workers_paused':True}
    elif revision=='69':
        assert (folder/'image_verified.json').exists()
        if not (folder/'data_preserved.json').exists():
            assert not inspect('azums-staging-api-1')['State']['Running']
            verify_projection(json.loads((folder/'before.private.json').read_text()));mark('data_preserved')
        import base64
        delta=base64.b64decode(APPROVED['grant_delta_base64']);assert hashlib.sha256(delta).hexdigest()==APPROVED['grant_delta_sha256'];sql(delta.decode())
        image=json.loads(call(['docker','image','inspect',APPROVED['tag']]))[0];assert image['Id'] in APPROVED['image_ids']
        spec=namespace['prepare'](base,image['Id'],APPROVED['source_sha256'])
        if (folder/'api69.compose.json').exists():assert json.loads((folder/'api69.compose.json').read_text())==spec
        else:save('api69.compose.json',spec)
        call(['docker','compose','-p','azums-staging','-f',str(folder/'api69.compose.json'),'up','-d','--no-deps','--pull','never','api'],90)
        ready();result={'status':'RECOVERED_REVIEWED_SCHEMA69_API','provider_requests':0,'workers_paused':True,'original_projection_verified_before_api_start':True}
    else:raise RuntimeError('unexpected schema; no rollback or migration retry authorized')
    save('recovery_completed.json',result);print(json.dumps(result),flush=True)

def main():
    global deadline,folder,phase
    header=json.loads(sys.stdin.buffer.readline(131073));assert header['action'] in ('backup','install','inspect','recover')
    assert re.fullmatch(r'preparation69_[a-f0-9]{32}',header['operation'])
    assert header['foundation_operation']=='foundation_continuation_9d4e66ebd0cd'
    deadline=datetime.datetime.fromisoformat(header['deadline_utc'])
    assert 0<(deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()<=2700
    folder=BASE/header['operation'];foundation=BASE/header['foundation_operation']
    assert json.loads((foundation/'completed.json').read_text())['status']=='PASS_APPROVED_STAGING_FOUNDATION'
    base=json.loads((foundation/'api.compose.json').read_text());common=base['services']['api']
    assert common['image']==OLD_IMAGE and len(common['volumes'])==3
    namespace={};spec=bytes.fromhex(APPROVED['service_spec_hex'])
    assert hashlib.sha256(spec).hexdigest()==APPROVED['service_spec_sha256']
    exec(compile(spec,'reviewed_api_only_spec','exec'),namespace)
    namespace['prepare'](base,APPROVED['image_ids'][0],APPROVED['source_sha256'])
    unchanged_services()
    if header['action']=='backup':
        assert not folder.exists();os.umask(0o077);folder.mkdir(mode=0o700)
        canonical_before();current=inspect('azums-staging-api-1')
        assert current['Image']==OLD_IMAGE and current['State']['Running'] and len(current['Mounts'])==3
        same_identity_boundary(base,current)
        assert not any('manual-wallet' in m['Destination'] for m in current['Mounts'])
        save('api-before.private.json',current);save('execution.json',{'deadline_utc':header['deadline_utc'],'source_sha256':APPROVED['source_sha256']})
        mark('maintenance_started')
        call(['docker','stop','--time','10','azums-staging-api-1'],30)
        assert not inspect('azums-staging-api-1')['State']['Running']
        assert sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND backend_type='client backend' AND pid<>pg_backend_pid();")=='0'
        save('before.private.json',snapshot());mark('quiesced_for_single_export')
        # Exact reviewed backup primitive emits only pg_dump bytes to stdout.
        exec(compile(bytes.fromhex(APPROVED['dump_program_hex']),'reviewed_readonly_dump','exec'),{})
        raise RuntimeError('dump primitive must terminate')
    assert folder.is_dir()
    if (folder/'api-before.private.json').exists():same_identity_boundary(base,json.loads((folder/'api-before.private.json').read_text()))
    journal=json.loads((folder/'execution.json').read_text());assert journal['deadline_utc']==header['deadline_utc']
    if header['action']=='recover':recover(base,foundation,namespace,header);return
    if header['action']=='inspect':
        print(json.dumps({'status':'READONLY_ROLLOUT_RECONCILIATION','schema':sql('SELECT count(*) FROM _sqlx_migrations WHERE success;'),
            'api_running':inspect('azums-staging-api-1')['State']['Running'],
            'markers':sorted(p.name for p in folder.glob('*.json') if not p.name.endswith('.private.json')),'provider_requests':0}),flush=True);return
    assert not (folder/'install_started.json').exists()
    assert not inspect('azums-staging-api-1')['State']['Running'];canonical_before()
    before=json.loads((folder/'before.private.json').read_text());assert before==header['clone_before_snapshot']
    assert snapshot()==before
    mark('install_started')
    archive=folder/'backend-verified-oci.tar';digest=hashlib.sha256();remaining=APPROVED['archive_bytes']
    with archive.open('xb') as output:
        while remaining:
            data=sys.stdin.buffer.read(min(65536,remaining));assert data;output.write(data);digest.update(data);remaining-=len(data)
        output.flush();os.fsync(output.fileno())
    assert digest.hexdigest()==APPROVED['archive_sha256'] and not sys.stdin.buffer.read(1)
    mark('archive_verified');call(['docker','load','--input',str(archive)],120)
    image=json.loads(call(['docker','image','inspect',APPROVED['tag']]))[0]
    assert image['Id'] in APPROVED['image_ids'] and image['Config']['User']=='10001:10001'
    assert image['Config']['Labels']['com.azums.accepted-source']==APPROVED['source_sha256']
    observed=call(['docker','run','--pull=never','--rm','--network','none','--read-only','--entrypoint','sha256sum',image['Id'],'/usr/local/bin/azums-api'])
    assert observed.decode().split()[0]==APPROVED['binary_sha256'];mark('image_verified')
    environment={**common['environment'],'AZUMS_DATABASE_URL_FILE':'/run/secrets/migrator_database_url'}
    migration_name='azums-preparation69-migrator-'+header['operation'].removeprefix('preparation69_')
    args=['docker','run','--pull=never','--rm','--name',migration_name,'--label','azums.test=preparation69-migrator','--network','container:azums-staging-postgres-1','--read-only','--memory','512m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
    for mount in [m for m in common['volumes'] if m['target']!='/run/secrets/database_url']+[{'source':str(foundation/'private/migrator_database_url'),'target':'/run/secrets/migrator_database_url'}]:
        args+=['--mount','type=bind,source='+mount['source']+',target='+mount['target']+',readonly']
    for key,value in environment.items():args+=['-e',key+'='+value]
    mark('migration_dispatched_once');call(args+[image['Id'],'azums-api','database-migrate'],180)
    assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='69';mark('schema69_complete')
    import base64
    delta=base64.b64decode(APPROVED['grant_delta_base64']);assert hashlib.sha256(delta).hexdigest()==APPROVED['grant_delta_sha256']
    sql(delta.decode());mark('narrow_grants_complete')
    # Journal is the only original table changed: compare its original prefix.
    now=snapshot();old_journal=json.loads(sql("SELECT json_build_object('rows',count(*),'sha256',encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(x)::text,E'\\n' ORDER BY to_jsonb(x)::text COLLATE \"C\"),''),'UTF8')),'hex')) FROM (SELECT * FROM _sqlx_migrations WHERE version<=68)x;"))
    assert all(now['tables'][name]==value for name,value in before['tables'].items() if name!='_sqlx_migrations')
    assert old_journal==before['tables']['_sqlx_migrations'] and now['sequences_sha256']==before['sequences_sha256']
    mark('data_preserved')
    namespace={};code=bytes.fromhex(APPROVED['service_spec_hex']);assert hashlib.sha256(code).hexdigest()==APPROVED['service_spec_sha256']
    exec(compile(code,'reviewed_api_only_spec','exec'),namespace)
    replacement=namespace['prepare'](base,image['Id'],APPROVED['source_sha256']);save('api69.compose.json',replacement)
    mark('api_start_dispatched_once')
    call(['docker','compose','-p','azums-staging','-f',str(folder/'api69.compose.json'),'up','-d','--no-deps','--pull','never','api'],90)
    current=ready();same_identity_boundary(base,current);result={'status':'PASS_APPROVED_SCHEMA69_API_UPGRADE','image_id':current['Image'],'source_sha256':APPROVED['source_sha256'],
        'schema':69,'original_rows_and_sequences_unchanged':True,'ui_preserved':True,'workers_paused':True,'provider_requests':0,'wallets_created':0}
    save('completed.json',result);print(json.dumps(result),flush=True)

if __name__=='__main__':
    try:main()
    except SystemExit:raise
    except BaseException as error:
        value={'status':'FAIL_OR_UNCERTAIN_KEEP_FINANCIAL_WORK_CLOSED','phase':phase,'error_type':type(error).__name__,'provider_requests':0}
        if folder and folder.is_dir():
            try:save('failure.json',value)
            except Exception:pass
        print(json.dumps(value),flush=True);sys.exit(1)
