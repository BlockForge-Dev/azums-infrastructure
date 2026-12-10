"""Exact approved staging-only forward migration/install, one SSH invocation.

Binary input: one bounded JSON header line, then the exact OCI archive bytes.
No provider request, worker restart, production target or financial retry exists.
"""
import datetime,hashlib,importlib.util,ipaddress,json,os,pathlib,re,secrets,subprocess,sys,time
from urllib.parse import urlsplit,urlunsplit
from urllib.request import build_opener,ProxyHandler
ROOT=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
SOURCE='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
IMAGE_MANIFEST='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
IMAGE_CONFIG='sha256:791b026bc1329e6c936aee0fb94779aa64d85217873c9fde6040bf8c014724ca'
ARCHIVE_SHA='3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02'
BINARY_SHA='9aab32cc94d775586e561b47283a6671de3683d2dc26a71f4b33be8e1601c137'
INPUTS={'bootstrap.sql':'acbebbb0f62ecacbd6ec84160ccdc6c50396e5aba666f8031d33f0ff99c7e284','grants.sql':'13d0093bb9d60c33ce0fd2f6fe8bfc59401588b5a5d8d51f3aecdcad6402843e','runtime-tables.sql':'2130b11a970deac591ced1a88a44dcc595239e4bcf885ec5786102cebf9420c7','service_spec.py':'fca9e0ffdc51c3bb962c45a075f53109708ff075dbc022a3561adcf2c967cecf'}
phase='header';folder=None
def write(name,value):
    with (folder/name).open('x') as f:json.dump(value,f,indent=2);f.flush();os.fsync(f.fileno())
def mark(name):
    global phase
    phase=name;write(name+'.json',{'phase':name,'at_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'provider_requests':0})
def bounded(args,timeout=60,**kwargs):
    assert datetime.datetime.now(datetime.timezone.utc)<deadline,'Approved operation/maintenance deadline reached'
    remaining=(deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()
    p=subprocess.run(args,capture_output=True,timeout=max(1,min(timeout,remaining)),**kwargs)
    if p.returncode:raise RuntimeError('Staging operation failed in '+phase+'; raw data and secrets withheld')
    return p.stdout
def inspect(name):return json.loads(bounded(['docker','inspect',name],12))[0]
def sql(text):return bounded(['docker','exec','-i','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging'],40,input=text.encode()).decode().strip()
try:
    line=sys.stdin.buffer.readline(2*1024**2+1);assert len(line)<=2*1024**2
    header=json.loads(line);assert re.fullmatch(r'foundation_[A-Za-z0-9_]{1,70}',header['operation'])
    folder=ROOT/header['operation'];assert folder.resolve()==folder and folder.is_dir()
    maintenance=json.loads((folder/'maintenance-start.json').read_text())
    deadline=min(datetime.datetime.fromisoformat(maintenance['deadline_utc']),datetime.datetime.fromisoformat(header['deadline_utc']))
    assert (deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()>180
    assert header['source_sha256']==SOURCE and header['archive_sha256']==ARCHIVE_SHA and header['archive_bytes']==40828928
    assert header['clone_acceptance']['status']=='PASS_EXECUTED_FRESH_STAGING_BACKUP_RESTORE_AND_CLONE_ACCEPTANCE'
    assert header['clone_acceptance']['source_sha256']==SOURCE and header['clone_acceptance']['image_manifest']==IMAGE_MANIFEST
    before=json.loads((folder/'source-records.private.json').read_text());old=json.loads((folder/'containers-before.private.json').read_text())
    assert header['clone_acceptance']['tables']==before['tables']
    assert header['clone_acceptance']['sequences_sha256']==before['sequences_sha256']
    assert set(header['controls'])==set(INPUTS)
    import base64
    for name,digest in INPUTS.items():
        raw=base64.b64decode(header['controls'][name],validate=True);assert hashlib.sha256(raw).hexdigest()==digest
        with (folder/name).open('xb') as f:f.write(raw)
    archive=folder/'backend-verified-oci.tar';hashing=hashlib.sha256();remaining=header['archive_bytes']
    with archive.open('xb') as f:
        while remaining:
            chunk=sys.stdin.buffer.read(min(65536,remaining));assert chunk;f.write(chunk);hashing.update(chunk);remaining-=len(chunk)
        f.flush();os.fsync(f.fileno())
    assert hashing.hexdigest()==ARCHIVE_SHA and not sys.stdin.buffer.read(1)
    mark('upload_verified')
    for service in ['api','payment-worker','native-observer','mailer']:
        item=inspect('azums-staging-'+service+'-1');assert item['Id']==old[service]['Id'] and not item['State']['Running']
    for service in ['presentation','web','postgres']:
        item=inspect('azums-staging-'+service+'-1');assert item['Id']==old[service]['Id'] and item['State']['Running']
    assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='45'
    assert sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND backend_type='client backend' AND pid<>pg_backend_pid();")=='0'
    assert sql("SELECT count(*) FROM pg_roles WHERE rolname IN('azums_staging_owner','azums_staging_migrator','azums_staging_runtime','azums_staging_wallet_operator');")=='0'
    assert b'--pull' in bounded(['docker','compose','up','--help'],15)
    # Stop if another project references this candidate tag before image load.
    tag='azums-wallet-candidate:3658a04bb63d'
    names=bounded(['docker','ps','-a','--format','{{.Names}}']).decode().splitlines()
    for name in names:
        obj=inspect(name)
        if obj['Config'].get('Image')==tag:assert obj['Config'].get('Labels',{}).get('com.docker.compose.project')=='azums-staging'
    bounded(['docker','load','--input',str(archive)],120)
    image=json.loads(bounded(['docker','image','inspect',tag]))[0];image_id=image['Id']
    assert image_id in [IMAGE_MANIFEST,IMAGE_CONFIG]
    assert image['Os']=='linux' and image['Architecture']=='amd64' and image['Config']['User']=='10001:10001'
    assert image['Config']['Labels']['com.azums.accepted-source']==SOURCE
    binary=bounded(['docker','run','--rm','--pull=never','--network','none','--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',image_id,'sha256sum','/usr/local/bin/azums-api'])
    assert binary.decode().split()[0]==BINARY_SHA
    mark('before_role_bootstrap')
    sql((folder/'bootstrap.sql').read_text())
    private=folder/'private';private.mkdir(mode=0o700)
    url_file=next(m['Source'] for m in old['api']['Mounts'] if m['Destination']==dict(v.split('=',1) for v in old['api']['Config']['Env'] if '=' in v)['AZUMS_DATABASE_URL_FILE'])
    old_url=urlsplit(pathlib.Path(url_file).read_text().strip())
    assert old_url.scheme in ['postgres','postgresql'] and old_url.path=='/azums_staging'
    network_names=set(old['api']['NetworkSettings']['Networks'])&set(old['postgres']['NetworkSettings']['Networks']);assert len(network_names)==1
    backend=network_names.pop();assert backend.startswith('azums-staging_')
    assert json.loads(bounded(['docker','network','inspect',backend]))[0]['Internal']
    aliases=old['postgres']['NetworkSettings']['Networks'][backend].get('Aliases',[])
    assert old_url.hostname in aliases+['azums-staging-postgres-1','postgres']
    files={}
    for role,filename in [('azums_staging_migrator','migrator_database_url'),('azums_staging_runtime','runtime_database_url'),('azums_staging_wallet_operator','operator_database_url')]:
        password=secrets.token_hex(32)
        # Maintained libpq/psql computes SCRAM; plaintext is stdin only.
        answer=bounded(['docker','exec','-i','-e','PGOPTIONS=-c password_encryption=scram-sha-256 -c log_statement=none -c log_min_error_statement=panic -c log_min_duration_statement=-1 -c log_duration=off','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c','\\password '+role],20,input=(password+'\n'+password+'\n').encode())
        assert password.encode() not in answer
        url=urlunsplit((old_url.scheme,role+':'+password+'@'+old_url.hostname+':'+str(old_url.port or 5432),old_url.path,old_url.query,''))
        path=private/filename
        with path.open('x') as f:f.write(url)
        os.chown(path,10001,10001);os.chmod(path,0o400);files[role]=path
    mark('restricted_credentials_created')
    spec=importlib.util.spec_from_file_location('reviewed_service_spec',folder/'service_spec.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    compose=module.prepare(old['api'],image_id,str(files['azums_staging_runtime']),SOURCE)
    common=compose['services']['api'];environment=common['environment'].copy();environment['AZUMS_DATABASE_URL_FILE']='/run/secrets/migrator_database_url'
    migration=['docker','run','--rm','--pull=never','--network',backend,'--read-only','--memory','512m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=32m','--mount',f'type=bind,source={files["azums_staging_migrator"]},target=/run/secrets/migrator_database_url,readonly']
    for mount in common['volumes']:
        if mount['target']!='/run/secrets/database_url':migration+=['--mount',f'type=bind,source={mount["source"]},target={mount["target"]},readonly']
    for k,v in environment.items():migration+=['-e',k+'='+str(v)]
    mark('migration_dispatch_once')
    bounded(migration+[image_id,'azums-api','database-migrate'],120)
    assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='68'
    sql((folder/'grants.sql').read_text()+(folder/'runtime-tables.sql').read_text()+'\nCOMMIT;')
    quote=lambda s:'"'+s.replace('"','""')+'"'
    statements=['CREATE TEMP TABLE foundation_verify(name text,n bigint,h text);']
    for table,cols in sorted(before['columns'].items()):
        fields=','.join(quote(v) for v in cols);where=' WHERE version<=45' if table=='_sqlx_migrations' else ''
        statements.append("INSERT INTO foundation_verify SELECT '"+table.replace("'","''")+"',count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(t)::text,E'\\n' ORDER BY to_jsonb(t)::text COLLATE \"C\"),''),'UTF8')),'hex') FROM (SELECT "+fields+' FROM public.'+quote(table)+where+')t;')
    statements.append("SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM foundation_verify;")
    assert json.loads(sql('\n'.join(statements)))==before['tables'],'Original record projection changed; keep maintenance closed'
    role_check="SELECT count(*) FROM pg_roles WHERE rolname IN('azums_staging_runtime','azums_staging_wallet_operator','azums_staging_migrator') AND NOT(rolsuper OR rolcreatedb OR rolcreaterole OR rolreplication OR rolbypassrls OR rolinherit);"
    assert sql(role_check)=='3'
    for table in ['turnkey_original_case_dispositions','turnkey_continuation_approvals','turnkey_continuation_intents','_sqlx_migrations']:
        assert sql(f"SELECT has_table_privilege('azums_staging_runtime','public.{table}','INSERT,UPDATE,DELETE,TRUNCATE');")=='f'
    mark('migration_grants_and_original_records_verified')
    path=folder/'api.compose.json'
    with path.open('x') as f:json.dump(compose,f,indent=2)
    mark('api_replacement_dispatch_once')
    bounded(['docker','compose','-p','azums-staging','-f',str(path),'up','-d','--no-deps','--pull','never','api'],120)
    current=inspect('azums-staging-api-1');assert current['Image']==image_id and current['State']['Running']
    assert current['Config']['User']=='10001:10001'
    assert {m['Destination'] for m in current['Mounts']}=={m['target'] for m in common['volumes']}
    for name,info in old['api']['NetworkSettings']['Networks'].items():assert current['NetworkSettings']['Networks'][name]['IPAddress']==info['IPAddress']
    address=current['NetworkSettings']['Networks']['azums_hosted_ingress']['IPAddress'];assert ipaddress.ip_address(address).is_private
    ready=False;opener=build_opener(ProxyHandler({}))
    for _ in range(60):
        try:
            with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:
                value=json.load(response)
                if response.status==200 and value.get('environment')=='staging':ready=True;break
        except Exception:time.sleep(.25)
    assert ready,'New API not ready; retain closed financial configuration'
    assert int(sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='azums_staging_runtime';"))>=1
    guard=json.loads(sql("SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17';"))
    assert all(guard[k]==v for k,v in before['guard'].items())
    for service in ['presentation','web','postgres']:
        value=inspect('azums-staging-'+service+'-1');assert value['Id']==old[service]['Id'] and value['State']['Running']
    for service in ['payment-worker','native-observer','mailer']:assert not inspect('azums-staging-'+service+'-1')['State']['Running']
    result={'status':'PASS_APPROVED_STAGING_FOUNDATION','image_manifest':IMAGE_MANIFEST,'host_image_id':image_id,'source_sha256':SOURCE,'migrations':68,'runtime_role':'azums_staging_runtime','original_tables_preserved_before_api_open':len(before['tables']),'old_guard_unchanged':True,'old_guard_state':guard['state'],'old_reservation_count':guard['dispatch_attempts'],'runtime_review_and_journal_writes_denied':True,'frontend_and_postgres_containers_preserved':True,'gateway_ips_preserved':True,'financial_observer_mail_workers_paused':True,'provider_credentials_mounted':False,'provider_requests':0,'real_wallets_created':0,'financial_execution_enabled':False,'ready_http_status':200,'completed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
    write('completed.json',result);print(json.dumps(result),flush=True)
except BaseException as error:
    result={'status':'FAIL_OR_UNCERTAIN_KEEP_FINANCIAL_WORK_CLOSED','phase':phase,'failure_type':type(error).__name__,'provider_requests':0,'automatic_retry':False}
    if folder and folder.is_dir():
        try:write('install-failed.json',result)
        except Exception:pass
    print(json.dumps(result),flush=True);sys.exit(1)
