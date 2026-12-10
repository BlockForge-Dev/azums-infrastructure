"""Approved staging-only quiescence prefix. Emits no stdout before pg_dump.

OPERATION and OPERATION_DEADLINE are injected as frozen string constants by
the local approved controller, not read from a public endpoint or shell input.
"""
import datetime,hashlib,json,os,pathlib,re,shutil,subprocess,sys,time
assert re.fullmatch(r'foundation_[A-Za-z0-9_]{1,70}',OPERATION)
BASE=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
FOLDER=BASE/OPERATION
assert FOLDER.resolve()==FOLDER
OLD='sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b'
FRONT='sha256:dcb9cbd2c6427cd48840670051839d5d1666986a7dd43cdf94f6fd88fb6be1b0'
PG='sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
deadline=datetime.datetime.fromisoformat(OPERATION_DEADLINE)
def run(args,**kwargs):
    assert datetime.datetime.now(datetime.timezone.utc)<deadline
    p=subprocess.run(args,capture_output=True,timeout=kwargs.pop('timeout',30),**kwargs)
    if p.returncode:raise RuntimeError('Bounded staging quiescence failed; no raw configuration emitted')
    return p.stdout
def inspect(name):
    value=json.loads(run(['docker','inspect',name],timeout=12))[0]
    assert value['Config']['Labels'].get('com.docker.compose.project')=='azums-staging'
    return value
def sql(statement):
    return run(['docker','exec','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',statement],timeout=45).decode().strip()
services=['api','payment-worker','native-observer','mailer','postgres','web','presentation']
names=run(['docker','ps','-a','--filter','label=com.docker.compose.project=azums-staging','--format','{{.Names}}']).decode().splitlines()
assert set(names)=={'azums-staging-'+s+'-1' for s in services}
containers={s:inspect('azums-staging-'+s+'-1') for s in services}
for service,item in containers.items():
    assert item['Config']['Labels'].get('com.docker.compose.service')==service and item['State']['Running']
    assert item['Image']==(PG if service=='postgres' else FRONT if service in ['web','presentation'] else OLD)
    assert item['HostConfig'].get('RestartPolicy',{}).get('Name')=='unless-stopped'
assert not containers['postgres']['HostConfig'].get('PortBindings')
api=containers['api'];env=dict(v.split('=',1) for v in api['Config'].get('Env',[]) if '=' in v)
assert env.get('AZUMS_ENV')=='staging' and env.get('AZUMS_BROWSER_ORIGIN')=='https://staging.getazums.com'
assert not env.get('AZUMS_DATABASE_URL')
assert api['Config'].get('User') in ['10001','10001:10001'] and not api['HostConfig'].get('Privileged') and not api['HostConfig'].get('PortBindings')
for name in ['AZUMS_DATABASE_URL_FILE','AZUMS_IDENTITY_KEY_FILE','AZUMS_SANDBOX_TOKEN_FILE']:
    matches=[m for m in api['Mounts'] if m['Destination']==env[name]]
    assert len(matches)==1 and matches[0]['Type']=='bind' and not matches[0]['RW'] and pathlib.Path(matches[0]['Source']).is_file()
assert not any(n!='azums_hosted_ingress' and not n.startswith('azums-staging_') for n in api['NetworkSettings']['Networks'])
assert 'pgaudit' not in sql('SHOW shared_preload_libraries;').lower(),'Credential provisioning needs a separately reviewed audit-safe path'
assert sql("SELECT count(*) FROM pg_roles WHERE rolname IN('azums_staging_owner','azums_staging_migrator','azums_staging_runtime','azums_staging_wallet_operator');")=='0'
assert sql("SELECT count(*)=45 AND bool_and(success) FROM _sqlx_migrations;")=='t'
assert sql("SELECT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging') AND EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17' AND state='unknown' AND dispatch_attempts=1 AND closed_at IS NOT NULL AND intent_sha256='72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7');")=='t'
inflight="""SELECT json_build_object(
 'native_transfers',(SELECT count(*) FROM native_transfers WHERE state IN('signing','signing_unknown','dispatching','unknown_outcome')),
 'wallet_dispatch',(SELECT count(*) FROM native_wallet_enrollments WHERE state='dispatching'),
 'live_oneoff',(SELECT count(*) FROM turnkey_oneoff_creations WHERE closed_at IS NULL AND state IN('reserved','dispatching')),
 'commercial_initialization',(SELECT count(*) FROM commercial_checkouts WHERE state IN('initializing','initialization_unknown')),
 'subscription_dispatch',(SELECT count(*) FROM commercial_subscription_dispatches WHERE state IN('dispatching','unknown')));"""
counts=json.loads(sql(inflight));assert all(v==0 for v in counts.values()),'Unresolved financial dispatch blocks mutation'
assert shutil.disk_usage('/').free>=1024**3
memory={k:int(v.split()[0])*1024 for k,v in (line.split(':',1) for line in pathlib.Path('/proc/meminfo').read_text().splitlines()) if k=='MemAvailable'}
assert memory['MemAvailable']>=1536*1024**2
os.umask(0o077);BASE.mkdir(parents=True,exist_ok=True);FOLDER.mkdir(mode=0o700)
def save(name,value):
    with (FOLDER/name).open('x') as f:json.dump(value,f,indent=2);f.flush();os.fsync(f.fileno())
save('containers-before.private.json',containers)
start=datetime.datetime.now(datetime.timezone.utc)
save('maintenance-start.json',{'started_utc':start.isoformat(),'deadline_utc':min(deadline,start+datetime.timedelta(seconds=1800)).isoformat(),'inflight_before':counts,'provider_requests':0})
print(json.dumps({'stage':'maintenance_started','started_utc':start.isoformat(),'provider_requests':0}),file=sys.stderr,flush=True)
for service in ['api','payment-worker','native-observer','mailer']:
    run(['docker','stop','--time','20','azums-staging-'+service+'-1'],timeout=30)
for _ in range(30):
    if sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND backend_type='client backend' AND pid<>pg_backend_pid();")=='0':break
    time.sleep(.2)
else:raise RuntimeError('Unknown application sessions remain; no session is killed')
assert all(v==0 for v in json.loads(sql(inflight)).values()),'Dispatch changed during quiescence; retain hold'
for service in ['api','payment-worker','native-observer','mailer']:assert not inspect('azums-staging-'+service+'-1')['State']['Running']
snapshot=json.loads(sql(r'''
BEGIN ISOLATION LEVEL REPEATABLE READ;
CREATE TEMP TABLE foundation_snapshot(name text,n bigint,h text,cols json);
DO $body$ DECLARE item record; fields json; BEGIN
 FOR item IN SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename LOOP
  SELECT json_agg(column_name ORDER BY ordinal_position) INTO fields FROM information_schema.columns WHERE table_schema='public' AND table_name=item.tablename;
  EXECUTE format($q$ INSERT INTO foundation_snapshot SELECT %L,count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(t)::text,E'\n' ORDER BY to_jsonb(t)::text COLLATE "C"),''),'UTF8')),'hex'),%L::json FROM public.%I t $q$,item.tablename,fields::text,item.tablename);
 END LOOP;
END $body$;
SELECT json_build_object('tables',(SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM foundation_snapshot),'columns',(SELECT json_object_agg(name,cols) FROM foundation_snapshot),'sequences',(SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public')s),'guard',(SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17'));
COMMIT;'''))
sequence_text=sql("SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public') s")
snapshot['sequences_sha256']=hashlib.sha256(sequence_text.encode()).hexdigest()
save('source-records.private.json',snapshot)
save('quiesced.json',{'status':'QUIESCED_SOURCE_SNAPSHOT_RETAINED','services_stopped':['api','payment-worker','native-observer','mailer'],'provider_requests':0})
