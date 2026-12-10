"""Private original-case review only, one approved SSH and bounded Rust reads."""
import datetime,hashlib,json,os,pathlib,re,subprocess,sys,time
from urllib.request import build_opener,ProxyHandler
BASE=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
IMAGE='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
CASE='f1577464-b68b-43c1-abc2-da162d1b7f17'
phase='header';folder=None;container=None;deadline=time.monotonic()+150
def run(args,**kw):
    p=subprocess.run(args,capture_output=True,timeout=min(kw.pop('timeout',30),max(1,deadline-time.monotonic())),**kw)
    if p.returncode:raise RuntimeError('Bounded original review command failed; raw output withheld')
    return p.stdout
def inspect(name):return json.loads(run(['docker','inspect',name]))[0]
def sql(text):return run(['docker','exec','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',text]).decode().strip()
def save(name,value):
    with (folder/name).open('x') as out:json.dump(value,out,indent=2);out.flush();os.fsync(out.fileno())
def cleanup():
    global container
    if container is None:return True
    value=inspect(container)
    assert value['Config']['Labels'].get('azums.test')=='rsg02-original-review'
    if value['State']['Running']:run(['docker','stop','--time','3',container],timeout=10)
    removed=run(['docker','rm',container],timeout=10).decode().strip()
    assert removed==container
    container=None
    return True
def cleanup():
    global container
    if not container:return True
    value=inspect(container)
    assert value['Config']['Labels'].get('azums.test')=='rsg02-original-review'
    if value['State']['Running']:run(['docker','stop','--time','3',container],timeout=10)
    assert run(['docker','rm',container],timeout=10).decode().strip()==container
    container=None;return True
try:
    raw=sys.stdin.buffer.readline(65537);assert len(raw)<=65536;header=json.loads(raw)
    assert re.fullmatch(r'foundation_[A-Za-z0-9_]{1,70}',header['foundation_operation'])
    assert re.fullmatch(r'[0-9a-f-]{36}',header['review_id']) and len(header['founder_approval_sha256'])==64
    foundation=BASE/header['foundation_operation'];completed=json.loads((foundation/'completed.json').read_text())
    assert completed['status']=='PASS_APPROVED_STAGING_FOUNDATION' and completed['migrations']==68
    current=inspect('azums-staging-api-1');assert current['Image']==IMAGE and current['State']['Running']
    assert current['Config']['Labels']['com.docker.compose.project']=='azums-staging'
    assert not any('operator' in m['Destination'] or 'migrator' in m['Destination'] or 'turnkey' in m['Destination'] for m in current['Mounts'])
    for service in ['payment-worker','native-observer','mailer']:assert not inspect('azums-staging-'+service+'-1')['State']['Running']
    assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='68'
    assert sql("SELECT count(*) FROM turnkey_original_case_dispositions WHERE attempt_id='"+CASE+"';")=='0'
    original_sql="SELECT encode(sha256(convert_to(jsonb_build_object('guard',(SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='"+CASE+"'),'events',(SELECT jsonb_agg(to_jsonb(e) ORDER BY id) FROM turnkey_oneoff_events e WHERE attempt_id='"+CASE+"'),'enrollment',(SELECT jsonb_agg(to_jsonb(e) ORDER BY id) FROM native_wallet_enrollments e WHERE manual_attempt_id='"+CASE+"'))::text,'UTF8')),'hex');"
    original_hash=sql(original_sql)
    assert sql("SELECT state='unknown' AND dispatch_attempts=1 AND closed_at IS NOT NULL FROM turnkey_oneoff_creations WHERE id='"+CASE+"';")=='t'
    old=json.loads((foundation/'containers-before.private.json').read_text())['api']
    oldenv=dict(v.split('=',1) for v in old['Config']['Env'] if '=' in v)
    provider_target=oldenv['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE']
    providers=[m for m in old['Mounts'] if m['Destination']==provider_target and not m['RW'] and m['Type']=='bind'];assert len(providers)==1
    provider_source=pathlib.Path(providers[0]['Source']);assert provider_source.is_file()
    operator=foundation/'private/operator_database_url';assert operator.is_file() and operator.stat().st_uid==10001
    audit=bytes.fromhex(header['audit_hex']);assert hashlib.sha256(audit).hexdigest()=='319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf'
    os.umask(0o077);folder=BASE/('original_review_'+header['review_id']);folder.mkdir(mode=0o700)
    now=int(time.time());review={'id':header['review_id'],'attempt_id':CASE,'organization_id':'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8','owner_id':'163af4f1-ed18-4aad-ba8f-a791e2464c2e','provider_parent':'60d45888-5f74-48f4-bfcf-104c6ff09050','original_intent_sha256':'72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7','dispatcher_audit_sha256':hashlib.sha256(audit).hexdigest(),'founder_approval_sha256':header['founder_approval_sha256'],'acknowledges_provider_and_dispatcher_contract':True,'issued_epoch':now,'expires_epoch':now+900}
    save('review.json',review)
    (folder/'dispatcher-audit.json').write_bytes(audit)
    for name in ['review.json','dispatcher-audit.json']:os.chown(folder/name,10001,10001);os.chmod(folder/name,0o400)
    mounts=[{'source':str(operator),'target':'/run/secrets/operator_database_url'}, {'source':str(provider_source),'target':'/run/secrets/turnkey_platform'}, {'source':str(folder/'review.json'),'target':'/run/secrets/review.json'}, {'source':str(folder/'dispatcher-audit.json'),'target':'/run/secrets/dispatcher-audit.json'}]
    environment=dict(v.split('=',1) for v in current['Config']['Env'] if '=' in v)
    for name in ['AZUMS_IDENTITY_KEY_FILE','AZUMS_SANDBOX_TOKEN_FILE']:
        selected=[m for m in current['Mounts'] if m['Destination']==environment[name] and not m['RW']];assert len(selected)==1
        mounts.append({'source':selected[0]['Source'],'target':environment[name]})
    environment.update(AZUMS_DATABASE_URL_FILE='/run/secrets/operator_database_url',AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE='/run/secrets/turnkey_platform',AZUMS_ORIGINAL_DISPATCHER_AUDIT_FILE='/run/secrets/dispatcher-audit.json',AZUMS_ONEOFF_CONTINUATION_RECONCILIATION_ENABLED='true',AZUMS_ORIGINAL_CASE_REVIEW_ENABLED='true',RUST_LOG='error')
    assert environment['AZUMS_NATIVE_WALLETS_ENABLED']=='false' and environment['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']=='false' and environment['AZUMS_PAYSTACK_ENABLED']=='false'
    container='azums-original-review-'+header['review_id']
    args=['docker','run','--pull=never','--name',container,'--label','azums.test=rsg02-original-review','--network','container:azums-staging-api-1','--read-only','--memory','384m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
    for mount in mounts:args+=['--mount','type=bind,source='+mount['source']+',target='+mount['target']+',readonly']
    for key,value in environment.items():args+=['-e',key+'='+value]
    phase='review_dispatch_once';save('dispatch.json',{'phase':phase,'review_id':header['review_id'],'maximum_provider_queries':8,'provider_deadline_seconds':20,'no_new_creation':True})
    p=subprocess.run(args+[IMAGE,'azums-api','provider-oneoff','review-original','/run/secrets/review.json'],capture_output=True,timeout=min(60,max(1,deadline-time.monotonic())))
    # Reconcile this ID exactly once even after a failed/uncertain CLI reply.
    row=json.loads(sql("SELECT coalesce((SELECT json_build_object('id',id,'attempt_id',attempt_id,'disposition',disposition,'evidence_sha256',evidence_sha256,'founder_approval_sha256',founder_approval_sha256,'evidence',evidence_document::jsonb) FROM turnkey_original_case_dispositions WHERE id='"+header['review_id']+"'),'null'::json);"))
    if row:
        assert row['id']==header['review_id'] and row['attempt_id']==CASE
        assert row['founder_approval_sha256']==header['founder_approval_sha256'] and row['disposition']=='bounded_original_request_not_accepted'
    unchanged=sql(original_sql)==original_hash;assert unchanged,'Original history changed; retain hold'
    current_again=inspect('azums-staging-api-1');assert current_again['Id']==current['Id']
    result={'status':'PASS_ORIGINAL_CASE_DISPOSITION_PERSISTED' if row else 'HELD_NO_DISPOSITION_PERSISTED','review_id':header['review_id'],'disposition':row,'cli_exit_code':p.returncode,'cli_stdout_sha256':hashlib.sha256(p.stdout).hexdigest(),'cli_stderr_sha256':hashlib.sha256(p.stderr).hexdigest(),'original_history_unchanged':unchanged,'maximum_provider_queries':8,'provider_query_count':'not separately instrumented; bounded by reviewed Rust call graph','new_wallet_created':False,'new_creation_authorized':False,'persistent_provider_permission_added':False,'ordinary_api_unchanged':True,'worker_restart':False,'phase':phase}
    result['private_operator_container_removed']=cleanup()
    result['private_review_container_removed']=cleanup()
    save('result.json',result);print(json.dumps(result),flush=True)
except BaseException as error:
    result={'status':'HELD_FAILED_OR_UNCERTAIN_NO_RETRY','phase':phase,'failure_type':type(error).__name__,'maximum_provider_queries':8,'new_creation_authorized':False,'new_wallet_created':False}
    try:result['private_review_container_removed']=cleanup()
    except Exception:result['private_review_container_removed']=False
    try:result['private_operator_container_removed']=cleanup()
    except Exception:result['private_operator_container_removed']=False
    if folder and folder.is_dir():
        try:save('failure.json',result)
        except Exception:pass
    print(json.dumps(result),flush=True);sys.exit(1)
finally:
    if container:
        try:cleanup()
        except Exception:pass
