"""Prepared replacement executor. Pure spec/preflight are prepended when frozen.

No execution on import. Main is reachable only through the approved controller.
One provider observation command; no creation/arming/signing command exists here.
"""
import datetime,hashlib,json,os,pathlib,subprocess,sys,time
from urllib.request import build_opener,ProxyHandler
BASE=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
phase='header';folder=None;private_operator=None;watcher=None;runtime_base=None

def run(args,seconds=20,**kwargs):
    assert time.monotonic()<deadline
    p=subprocess.run(args,capture_output=True,timeout=min(seconds,deadline-time.monotonic()),**kwargs)
    if p.returncode:raise RuntimeError('bounded command failed in '+phase+'; raw output withheld')
    return p.stdout

def inspect(name):
    item=json.loads(run(['docker','inspect',name]))[0]
    if name.startswith('azums-staging-'):
        service=name.removeprefix('azums-staging-').removesuffix('-1')
        assert item['Config']['Labels'].get('com.docker.compose.project')=='azums-staging'
        assert item['Config']['Labels'].get('com.docker.compose.service')==service
    return item

def sql(query):
    return run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000 -c lock_timeout=2000','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',query]).decode().strip()

def save(name,value):
    with (folder/name).open('x') as out:json.dump(value,out,indent=2);out.flush();os.fsync(out.fileno())

def mark(name):
    global phase
    phase=name;save(name+'.json',{'phase':name,'observed_epoch':int(time.time()),'provider_requests':0})

def boundary(base,current,manual=False):
    service=base['services']['api'];assert current['Image']==IMAGE and current['State']['Running']
    mounts={(m['Source'],m['Destination'],not m['RW']) for m in current['Mounts']}
    expected={(m['source'],m['target'],m['read_only']) for m in service['volumes']}
    assert mounts==expected and len(mounts)==(4 if manual else 3)
    env=dict(x.split('=',1) for x in current['Config']['Env'] if '=' in x)
    assert {k:v for k,v in env.items() if k.startswith('AZUMS_')}==service['environment']

def paused():
    for name in ('payment-worker','native-observer','mailer'):
        assert not inspect('azums-staging-'+name+'-1')['State']['Running']
    for name in ('web','presentation'):
        item=inspect('azums-staging-'+name+'-1');assert item['Image']==UI and item['State']['Running']

def ready(base,manual=False):
    item=inspect('azums-staging-api-1');boundary(base,item,manual)
    address=item['NetworkSettings']['Networks']['azums_hosted_ingress']['IPAddress']
    opener=build_opener(ProxyHandler({}))
    for _ in range(40):
        try:
            with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:
                if response.status==200 and json.load(response).get('environment')=='staging':return item
        except Exception:time.sleep(.25)
    raise RuntimeError('API readiness did not pass')

def stop_owned(name,label):
    value=inspect(name);assert value['Image']==IMAGE and value['Config']['Labels'].get('azums.test')==label
    if value['State']['Running']:run(['docker','stop','--time','3',name],10)
    run(['docker','rm',name])

def operator(common,foundation,mounts,environment,command):
    global private_operator
    private_operator='azums-enrollment69-operator-'+CANDIDATE
    args=['docker','run','--pull=never','--name',private_operator,'--label','azums.test=rsg02-enrollment69-review','--network','container:azums-staging-api-1','--read-only','--memory','384m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
    for m in mounts:args+=['--mount','type=bind,source='+m['source']+',target='+m['target']+('' if m.get('write') else ',readonly')]
    for k,v in environment.items():args+=['-e',k+'='+v]
    result=run(args+[IMAGE,'azums-api','provider-oneoff']+command,45)
    stop_owned(private_operator,'rsg02-enrollment69-review');private_operator=None
    return json.loads(result)

def verify_unused():
    failed=BASE/'enrollment_9402a069-8dda-4b91-991a-a3f910ab6ee0'
    assert json.loads((failed/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert not any((failed/n).exists() for n in ('replacement_observation_dispatched_once.json','authorization.json','manual-scope.json','opened.json'))
    assert sql("SELECT (SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='9402a069-8dda-4b91-991a-a3f910ab6ee0')+(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='9402a069-8dda-4b91-991a-a3f910ab6ee0')+(SELECT count(*) FROM turnkey_continuation_approvals WHERE candidate_id='9402a069-8dda-4b91-991a-a3f910ab6ee0');")=='0'
    assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='69'
    assert sql("SELECT turnkey_unused_preparation(a) FROM turnkey_continuation_approvals a WHERE id='"+PRIOR+"';")=='t'
    assert sql('SELECT count(*) FROM turnkey_preparation_abandonments;')=='0'
    assert sql("SELECT (SELECT count(*) FROM native_wallet_accounts WHERE organization_id='"+ORG+"')+(SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id IN ('"+CANDIDATE+"','"+UNUSED+"'))+(SELECT count(*) FROM turnkey_oneoff_creations WHERE id IN ('"+CANDIDATE+"','"+UNUSED+"'))+(SELECT count(*) FROM turnkey_continuation_approvals WHERE id='"+CONTINUATION+"' OR candidate_id='"+CANDIDATE+"');")=='0'
    assert sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='"+OLD+"';")=='unknown|1|true'

def start_watchdog(common,network):
    global watcher
    watcher='azums-enrollment69-watchdog-'+CANDIDATE;end=int(time.time())+900
    before=sql('SELECT coalesce(max(observed_at)::text,\'\') FROM turnkey_oneoff_watchdog_ticks;')
    args=['docker','run','--pull=never','-d','--name',watcher,'--label','azums.test=rsg02-enrollment69-watchdog','--network',network,'--read-only','--memory','256m','--cpus','0.25','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m']
    for m in common['volumes']:args+=['--mount','type=bind,source='+m['source']+',target='+m['target']+',readonly']
    for k,v in common['environment'].items():args+=['-e',k+'='+v]
    script='end='+str(end)+'; while [ "$(date +%s)" -lt "$end" ]; do azums-api provider-oneoff watchdog || exit 1; sleep 2; done; azums-api provider-oneoff watchdog'
    run(args+[IMAGE,'sh','-c',script]);mark('watchdog_started_before_scope')
    for _ in range(30):
        assert inspect(watcher)['State']['Running']
        after=sql('SELECT coalesce(max(observed_at)::text,\'\') FROM turnkey_oneoff_watchdog_ticks;')
        if after and after!=before:return end
        time.sleep(.2)
    raise RuntimeError('no fresh watchdog tick')

def runtime_metadata(common,network):
    pg=inspect('azums-staging-postgres-1')
    query="SELECT json_build_object('current_user',current_user,'session_user',session_user,'schema_version',(SELECT count(*) FROM _sqlx_migrations WHERE success),'superuser',(SELECT rolsuper FROM pg_roles WHERE rolname=current_user),'operator_writes',has_table_privilege(current_user,'turnkey_preparation_abandonments','INSERT'),'observed_epoch',floor(extract(epoch FROM clock_timestamp()))::bigint);"
    mount=next(m for m in common['volumes'] if m['target']=='/run/secrets/database_url')
    script='export PGOPTIONS="-c default_transaction_read_only=on -c statement_timeout=5000"; exec psql "$(cat /run/secrets/database_url)" -XqAt -v ON_ERROR_STOP=1 -c "$1"'
    raw=run(['docker','run','--pull=never','--rm','--label','azums.test=rsg02-enrollment69-runtime-read','--user','10001:10001','--network',network,'--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true','--mount','type=bind,source='+mount['source']+',target=/run/secrets/database_url,readonly',pg['Image'],'sh','-c',script,'runtime-read',query],20)
    return json.loads(raw)

def fresh_browser_handoff():
    print(json.dumps({'status':'NEED_FRESH_BROWSER_PROOF','candidate_id':CANDIDATE}),flush=True)
    raw=sys.stdin.buffer.readline(65537);assert 0<len(raw)<=65536
    proof=json.loads(raw);assert set(proof)=={'browser','foreground'}
    return proof

def close(base):
    global watcher
    assert folder.is_dir() and not (folder/'closed.json').exists()
    watcher='azums-enrollment69-watchdog-'+CANDIDATE
    check=subprocess.run(['docker','inspect',watcher],capture_output=True,timeout=10)
    if check.returncode==0:stop_owned(watcher,'rsg02-enrollment69-watchdog')
    watcher=None;mark('scope_removal_dispatched_once')
    run(['docker','compose','-p','azums-staging','-f',str(BASE/ROLLOUT/'api69.compose.json'),'up','-d','--no-deps','--pull','never','api'],60)
    ready(base);paused()
    result={'status':'PASS_ENROLLMENT_SCOPE_REMOVED','candidate_id':CANDIDATE,'scope_removed':True,'workers_paused':True,'provider_requests':0,'new_creation_authorized':False}
    save('closed.json',result);return result

def freeze(base,foundation):
    assert not (folder/'frozen.json').exists()
    selected=json.loads(sql("SELECT coalesce(json_agg(id),'[]'::json) FROM native_wallet_enrollments WHERE manual_attempt_id='"+CANDIDATE+"' AND organization_id='"+ORG+"' AND created_by='"+OWNER+"' AND state='awaiting_manual_approval' AND dispatch_attempts=0 AND expires_at>clock_timestamp();"));assert len(selected)==1
    output=folder/'public-intent';output.mkdir(mode=0o700);os.chown(output,10001,10001)
    common=base['services']['api'];env=common['environment'].copy()
    env.update(AZUMS_DATABASE_URL_FILE='/run/secrets/operator_database_url',AZUMS_MANUAL_WALLET_ENROLLMENT_FILE='/run/secrets/manual-wallet-scope.json',RUST_LOG='error')
    mounts=[m for m in common['volumes'] if m['target']!='/run/secrets/database_url']+[{'source':str(foundation/'private/operator_database_url'),'target':'/run/secrets/operator_database_url'},{'source':str(folder/'manual-scope.json'),'target':'/run/secrets/manual-wallet-scope.json'},{'source':str(output),'target':'/out','write':True}]
    mark('freeze_public_intent_once')
    metadata=operator(common,foundation,mounts,env,['export-intent',selected[0],'/out/frozen-plan.json'])
    plan=json.loads((output/'frozen-plan.json').read_text());assert all(plan[k]==v for k,v in {'id':CANDIDATE,'organization_id':ORG,'owner_id':OWNER,'provider_parent':PARENT}.items())
    digest=hashlib.sha256(json.dumps(plan['parameters'],sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest();assert metadata['intent_sha256']==digest
    result={'status':'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED','candidate_id':CANDIDATE,'enrollment_id':selected[0],'intent_sha256':digest,'plan':plan,'provider_requests':0,'new_creation_authorized':False}
    save('frozen.json',result);return result

def main():
    global deadline,folder,private_operator,watcher,runtime_base
    deadline=time.monotonic()+150
    h=json.loads(sys.stdin.buffer.readline(65537))
    assert h['candidate_id']==CANDIDATE and h['action'] in ('open','freeze','close')
    assert h['rollout_operation']==ROLLOUT and h['foundation_operation']=='foundation_continuation_9d4e66ebd0cd'
    foundation=BASE/h['foundation_operation'];release=BASE/ROLLOUT
    assert json.loads((release/'completed.json').read_text())['status']=='PASS_APPROVED_SCHEMA69_API_UPGRADE'
    base=json.loads((release/'api69.compose.json').read_text());common=base['services']['api']
    prepare(base,str(BASE/('enrollment_'+CANDIDATE)/'manual-scope.json'))
    runtime_base=base
    folder=BASE/('enrollment_'+CANDIDATE);paused()
    if h['action']=='close':return close(base)
    if h['action']=='freeze':return freeze(base,foundation)
    assert not folder.exists();os.umask(0o077);folder.mkdir(mode=0o700)
    mark('baseline_preflight');current=ready(base);verify_unused()
    postgres=inspect('azums-staging-postgres-1');network=json.loads(run(['docker','network','inspect','azums-staging_backend']))[0]
    backend=before_provider_dispatch(current,postgres,network,base)['watchdog_network']
    old_hash=sql("SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='"+OLD+"';")
    mark('watchdog_preflight');watchdog_end=start_watchdog(common,backend)
    mark('runtime_readonly_client_preflight')
    runtime=runtime_metadata(common,backend)
    # Pinned running UI image is the previously accepted frontend handoff artifact.
    frontend={'source_sha256':FRONTEND,'origin':'https://staging.getazums.com','handoff_checked':True,'observed_epoch':int(time.time())}
    tick=inspect(watcher);assert tick['State']['Running'] and len(tick['Mounts'])==3
    assert sql("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds');")=='t'
    watchdog={'ready':True,'network':backend,'runtime_only':True,'provider_settings_mounted':False,'observed_epoch':int(time.time())}
    mark('browser_preflight');proof=fresh_browser_handoff()
    checked=replacement_preflight(now=int(time.time()),api=current,postgres=postgres,network=network,prepared_config=base,runtime=runtime,frontend=frontend,watchdog=watchdog,browser=proof['browser'],foreground=proof['foreground'],workers_paused=True)
    save('preflight.json',checked);verify_unused()
    # The short customer scope is minted only after every preflight has passed.
    mark('fresh_unused_closure');closure={'status':'PASS_ENROLLMENT_SCOPE_REMOVED','candidate_id':UNUSED,'scope_removed':True,'workers_paused':True,'provider_requests':0,'new_creation_authorized':False,'observed_epoch':int(time.time())}
    save('unused-closure.json',closure);closure['receipt_sha256']=hashlib.sha256((folder/'unused-closure.json').read_bytes()).hexdigest()
    manual=scope(int(time.time()),watchdog_end);authorization=replacement(manual,closure,h['founder_approval_sha256'])
    save('manual-scope.json',manual);save('authorization.json',authorization)
    for name in ('manual-scope.json','authorization.json'):os.chown(folder/name,10001,10001);os.chmod(folder/name,0o400)
    old=json.loads((foundation/'containers-before.private.json').read_text())['api'];oldenv=dict(v.split('=',1) for v in old['Config']['Env'] if '=' in v)
    provider=[m for m in old['Mounts'] if m['Destination']==oldenv['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE'] and not m['RW']];assert len(provider)==1
    env=common['environment'].copy();env.update(AZUMS_DATABASE_URL_FILE='/run/secrets/operator_database_url',AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE='/run/secrets/turnkey_platform',AZUMS_ONEOFF_CONTINUATION_RECONCILIATION_ENABLED='true',AZUMS_UNUSED_PREPARATION_REPLACEMENT_ENABLED='true',RUST_LOG='error')
    mounts=[m for m in common['volumes'] if m['target']!='/run/secrets/database_url']+[{'source':str(foundation/'private/operator_database_url'),'target':'/run/secrets/operator_database_url'},{'source':provider[0]['Source'],'target':'/run/secrets/turnkey_platform'},{'source':str(folder/'authorization.json'),'target':'/run/secrets/authorization.json'}]
    mark('replacement_observation_dispatched_once')
    receipt=operator(common,foundation,mounts,env,['continuation-replace-preparation','/run/secrets/authorization.json'])
    assert receipt['status']=='unused_preparation_replaced_not_armed' and receipt['candidate_id']==CANDIDATE
    assert sql("SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='"+OLD+"';")==old_hash
    assert manual['expires_epoch']-int(time.time())>600
    reviewed=prepare(base,str(folder/'manual-scope.json'));save('api.manual.compose.json',reviewed)
    mark('manual_api_replacement_once')
    run(['docker','compose','-p','azums-staging','-f',str(folder/'api.manual.compose.json'),'up','-d','--no-deps','--pull','never','api'],60)
    ready(reviewed,True);paused()
    result={'status':'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN','candidate_id':CANDIDATE,'continuation_id':CONTINUATION,'organization_id':ORG,'owner_id':OWNER,'expires_epoch':manual['expires_epoch'],'expires_utc':datetime.datetime.fromtimestamp(manual['expires_epoch'],datetime.timezone.utc).isoformat(),'maximum_provider_queries':8,'provider_query_count':'bounded Rust observer; actual per-query count not separately instrumented','private_operator_removed':True,'ordinary_api_has_provider_credentials':False,'new_creation_authorized':False,'wallet_created':False,'watchdog_runtime_only':True,'workers_paused':True}
    save('opened.json',result);return result

if __name__=='__main__':
    try:print(json.dumps(main()),flush=True)
    except BaseException as error:
        result={'status':'HELD_NO_RETRY','phase':phase,'failure_type':type(error).__name__,'provider_creation_submitted':False}
        if private_operator:
            try:stop_owned(private_operator,'rsg02-enrollment69-review');private_operator=None
            except Exception:result['private_operator_cleanup']='HELD_REQUIRES_RECONCILIATION'
        if watcher and runtime_base and folder and folder.is_dir():
            try:result['cleanup']=close(runtime_base)
            except Exception:result['cleanup']='HELD_SCOPE_EXPIRY_REMAINS_ENFORCED'
        if folder and folder.is_dir():
            try:save('failure.json',result)
            except Exception:pass
        print(json.dumps(result),flush=True);sys.exit(1)
    finally:
        if private_operator:
            try:stop_owned(private_operator,'rsg02-enrollment69-review')
            except Exception:pass
