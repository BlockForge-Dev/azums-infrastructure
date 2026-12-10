"""Scope-limited staging enrollment setup/closure; prepended pure spec defines IDs."""
import datetime,hashlib,json,os,pathlib,subprocess,sys,time
from urllib.request import build_opener,ProxyHandler
BASE=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
IMAGE='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
OLD='f1577464-b68b-43c1-abc2-da162d1b7f17';DISPOSITION='bdbcf0a1-c82d-41e8-a764-21cd4643a273'
phase='header';folder=None;private_operator=None;deadline=time.monotonic()+150
def run(args,seconds=30,**kwargs):
    p=subprocess.run(args,capture_output=True,timeout=min(seconds,max(1,deadline-time.monotonic())),**kwargs)
    if p.returncode:raise RuntimeError('Bounded enrollment command failed; no raw output emitted')
    return p.stdout
def inspect(name):return json.loads(run(['docker','inspect',name]))[0]
def sql(text):return run(['docker','exec','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',text]).decode().strip()
def save(name,value):
    with (folder/name).open('x') as output:json.dump(value,output,indent=2);output.flush();os.fsync(output.fileno())
def remove_operator():
    global private_operator
    if private_operator is None:return
    value=inspect(private_operator);assert value['Config']['Labels'].get('azums.test')=='rsg02-enrollment-review'
    if value['State']['Running']:run(['docker','stop','--time','3',private_operator],seconds=10)
    assert run(['docker','rm',private_operator]).decode().strip()==private_operator
    private_operator=None
def ready():
    value=inspect('azums-staging-api-1');assert value['Image']==IMAGE and value['State']['Running']
    address=value['NetworkSettings']['Networks']['azums_hosted_ingress']['IPAddress'];opener=build_opener(ProxyHandler({}))
    for _ in range(40):
        try:
            with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:
                if response.status==200 and json.load(response).get('environment')=='staging':return value
        except Exception:time.sleep(.25)
    raise RuntimeError('Scoped API readiness failed; do not repeat setup')
try:
    raw=sys.stdin.buffer.readline(65537);assert len(raw)<=65536;header=json.loads(raw)
    assert header['candidate_id']==CANDIDATE and header['continuation_id']==CONTINUATION
    assert header['action'] in ['open','close','freeze']
    assert header['foundation_operation'].startswith('foundation_') and '/' not in header['foundation_operation']
    foundation=BASE/header['foundation_operation'];assert json.loads((foundation/'completed.json').read_text())['status']=='PASS_APPROVED_STAGING_FOUNDATION'
    base=json.loads((foundation/'api.compose.json').read_text());common=base['services']['api']
    current=inspect('azums-staging-api-1');assert current['Image']==IMAGE and current['State']['Running']
    assert current['Config']['Labels'].get('com.docker.compose.project')=='azums-staging'
    for name in ['payment-worker','native-observer','mailer']:assert not inspect('azums-staging-'+name+'-1')['State']['Running']
    folder=BASE/('enrollment_'+CANDIDATE)
    watcher='azums-enrollment-watchdog-'+CANDIDATE
    if header['action']=='close':
        assert folder.is_dir();assert not (folder/'closed.json').exists()
        check=subprocess.run(['docker','inspect',watcher],capture_output=True,timeout=10)
        if check.returncode==0:
            value=json.loads(check.stdout)[0];assert value['Config']['Labels'].get('azums.test')=='rsg02-enrollment-watchdog'
            if value['State']['Running']:run(['docker','stop','--time','3',watcher],seconds=10)
            run(['docker','rm',watcher])
        phase='close_scope_dispatch_once';save('close-dispatch.json',{'phase':phase,'provider_requests':0})
        run(['docker','compose','-p','azums-staging','-f',str(foundation/'api.compose.json'),'up','-d','--no-deps','--pull','never','api'],seconds=60)
        value=ready();assert not any(m['Destination']=='/run/secrets/manual-wallet-scope.json' for m in value['Mounts'])
        result={'status':'PASS_ENROLLMENT_SCOPE_REMOVED','candidate_id':CANDIDATE,'provider_requests':0,'new_creation_authorized':False,'workers_paused':True}
        save('closed.json',result);print(json.dumps(result),flush=True);sys.exit(0)
    if header['action']=='freeze':
        assert folder.is_dir() and not (folder/'freeze-dispatch.json').exists()
        enrollments=json.loads(sql("SELECT coalesce(json_agg(id),'[]'::json) FROM native_wallet_enrollments WHERE manual_attempt_id='"+CANDIDATE+"' AND organization_id='"+ORG+"' AND created_by='"+OWNER+"' AND state='awaiting_manual_approval' AND dispatch_attempts=0 AND expires_at>clock_timestamp();"))
        assert len(enrollments)==1,'One current customer passkey registration required'
        output=folder/'frozen-public-intent';output.mkdir(mode=0o700);os.chown(output,10001,10001)
        environment=common['environment'].copy();environment.update(AZUMS_DATABASE_URL_FILE='/run/secrets/operator_database_url',AZUMS_MANUAL_WALLET_ENROLLMENT_FILE='/run/secrets/manual-wallet-scope.json',RUST_LOG='error')
        private_operator='azums-enrollment-freeze-'+CANDIDATE
        args=['docker','run','--pull=never','--name',private_operator,'--label','azums.test=rsg02-enrollment-review','--network','container:azums-staging-api-1','--read-only','--memory','384m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
        mounts=[m for m in common['volumes'] if m['target']!='/run/secrets/database_url']+[{'source':str(foundation/'private/operator_database_url'),'target':'/run/secrets/operator_database_url'},{'source':str(folder/'manual-scope.json'),'target':'/run/secrets/manual-wallet-scope.json'}]
        for m in mounts:args+=['--mount','type=bind,source='+m['source']+',target='+m['target']+',readonly']
        args+=['--mount','type=bind,source='+str(output)+',target=/out']
        for key,value in environment.items():args+=['-e',key+'='+value]
        phase='freeze_original_public_intent_once';save('freeze-dispatch.json',{'phase':phase,'provider_requests':0,'candidate_id':CANDIDATE})
        p=subprocess.run(args+[IMAGE,'azums-api','provider-oneoff','export-intent',enrollments[0],'/out/frozen-plan.json'],capture_output=True,timeout=30)
        remove_operator();assert p.returncode==0
        plan=json.loads((output/'frozen-plan.json').read_text());assert plan['id']==CANDIDATE and plan['owner_id']==OWNER and plan['organization_id']==ORG and plan['provider_parent']==PARENT
        metadata=json.loads(p.stdout);digest=hashlib.sha256(json.dumps(plan['parameters'],sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest();assert metadata['intent_sha256']==digest
        result={'status':'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED','candidate_id':CANDIDATE,'enrollment_id':enrollments[0],'intent_sha256':digest,'plan':plan,'provider_requests':0,'new_creation_authorized':False,'provider_creation_submitted':False,'private_operator_removed':True}
        save('frozen.json',result);print(json.dumps(result),flush=True);sys.exit(0)
    assert sql("SELECT count(*) FROM turnkey_original_case_dispositions WHERE id='"+DISPOSITION+"' AND attempt_id='"+OLD+"' AND disposition='bounded_original_request_not_accepted';")=='1'
    assert sql("SELECT count(*) FROM turnkey_continuation_approvals WHERE candidate_id='"+CANDIDATE+"' OR predecessor_id='"+OLD+"';")=='0'
    assert sql("SELECT count(*) FROM native_wallet_accounts WHERE organization_id='"+ORG+"';")=='0'
    assert not any('operator' in m['Destination'] or 'migrator' in m['Destination'] or 'turnkey' in m['Destination'] for m in current['Mounts'])
    assert len(current['Mounts'])==3 and len(header['founder_approval_sha256'])==64
    history="SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='"+OLD+"';"
    old_hash=sql(history);os.umask(0o077);folder.mkdir(mode=0o700)
    now=int(time.time());manual=scope(now)
    authorization={'id':CONTINUATION,'predecessor_id':OLD,'candidate_id':CANDIDATE,'organization_id':ORG,'owner_id':OWNER,'provider_parent':PARENT,'issued_epoch':now,'expires_epoch':manual['expires_epoch'],'founder_approval_sha256':header['founder_approval_sha256']}
    save('authorization.json',authorization);save('manual-scope.json',manual)
    for name in ['authorization.json','manual-scope.json']:os.chown(folder/name,10001,10001);os.chmod(folder/name,0o400)
    old=json.loads((foundation/'containers-before.private.json').read_text())['api'];oldenv=dict(v.split('=',1) for v in old['Config']['Env'] if '=' in v)
    provider=[m for m in old['Mounts'] if m['Destination']==oldenv['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE'] and not m['RW']];assert len(provider)==1
    environment=common['environment'].copy();environment.update(AZUMS_DATABASE_URL_FILE='/run/secrets/operator_database_url',AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE='/run/secrets/turnkey_platform',AZUMS_ONEOFF_CONTINUATION_RECONCILIATION_ENABLED='true',RUST_LOG='error')
    private_operator='azums-enrollment-review-'+CANDIDATE
    args=['docker','run','--pull=never','--name',private_operator,'--label','azums.test=rsg02-enrollment-review','--network','container:azums-staging-api-1','--read-only','--memory','384m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
    mounts=[m for m in common['volumes'] if m['target']!='/run/secrets/database_url']+[{'source':str(foundation/'private/operator_database_url'),'target':'/run/secrets/operator_database_url'},{'source':provider[0]['Source'],'target':'/run/secrets/turnkey_platform'},{'source':str(folder/'authorization.json'),'target':'/run/secrets/authorization.json'}]
    for m in mounts:args+=['--mount','type=bind,source='+m['source']+',target='+m['target']+',readonly']
    for key,value in environment.items():args+=['-e',key+'='+value]
    phase='continuation_observation_once';save('dispatch.json',{'phase':phase,'maximum_provider_queries':8,'provider_deadline_seconds':20,'new_creation_authorized':False})
    p=subprocess.run(args+[IMAGE,'azums-api','provider-oneoff','continuation-authorize','/run/secrets/authorization.json'],capture_output=True,timeout=45)
    saved=json.loads(sql("SELECT coalesce((SELECT json_build_object('id',id,'candidate_id',candidate_id,'founder_approval_sha256',founder_approval_sha256,'expires_epoch',expires_epoch) FROM turnkey_continuation_approvals WHERE id='"+CONTINUATION+"'),'null'::json);"))
    remove_operator();assert saved and saved['candidate_id']==CANDIDATE and saved['founder_approval_sha256']==header['founder_approval_sha256']
    assert saved['expires_epoch']==manual['expires_epoch'] and manual['expires_epoch']-int(time.time())>600
    assert sql(history)==old_hash
    reviewed=prepare(base,str(folder/'manual-scope.json'));save('api.manual.compose.json',reviewed)
    # Independent finite watchdog: runtime principal only, no provider settings.
    backend=[n for n in common['networks'] if n.startswith('azums-staging_')];assert len(backend)==1
    args=['docker','run','--pull=never','-d','--name',watcher,'--label','azums.test=rsg02-enrollment-watchdog','--network',backend[0],'--read-only','--memory','256m','--cpus','0.25','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
    for m in common['volumes']:args+=['--mount','type=bind,source='+m['source']+',target='+m['target']+',readonly']
    for key,value in common['environment'].items():args+=['-e',key+'='+value]
    script='end='+str(manual['expires_epoch'])+'; while [ "$(date +%s)" -lt "$end" ]; do azums-api provider-oneoff watchdog || exit 1; sleep 10; done; azums-api provider-oneoff watchdog'
    run(args+[IMAGE,'sh','-c',script]);phase='manual_api_replacement_once';save('api-dispatch.json',{'phase':phase,'provider_requests':0})
    run(['docker','compose','-p','azums-staging','-f',str(folder/'api.manual.compose.json'),'up','-d','--no-deps','--pull','never','api'],seconds=60)
    current=ready();assert len(current['Mounts'])==4
    assert not any(any(s in m['Destination'] for s in ['turnkey','operator','migrator','alchemy','paystack']) for m in current['Mounts'])
    assert inspect(watcher)['State']['Running'] and sql(history)==old_hash
    result={'status':'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN','candidate_id':CANDIDATE,'continuation_id':CONTINUATION,'organization_id':ORG,'owner_id':OWNER,'expires_epoch':manual['expires_epoch'],'expires_utc':datetime.datetime.fromtimestamp(manual['expires_epoch'],datetime.timezone.utc).isoformat(),'maximum_provider_queries':8,'provider_query_count':'not separately instrumented; bounded Rust call graph','private_operator_removed':True,'ordinary_api_has_provider_credentials':False,'new_creation_authorized':False,'wallet_created':False,'old_guard_unchanged':True,'signing_or_funds_authority':False,'financial_workers_paused':True,'watchdog_runtime_only':True,'readiness_http_status':200}
    save('opened.json',result);print(json.dumps(result),flush=True)
except SystemExit:raise
except BaseException as error:
    result={'status':'HELD_ENROLLMENT_SETUP_FAILED_NO_RETRY','phase':phase,'failure_type':type(error).__name__,'new_creation_authorized':False,'maximum_provider_queries':8}
    if folder and folder.is_dir():
        try:save('failure.json',result)
        except Exception:pass
    print(json.dumps(result),flush=True);sys.exit(1)
finally:
    if private_operator:
        try:remove_operator()
        except Exception:pass
