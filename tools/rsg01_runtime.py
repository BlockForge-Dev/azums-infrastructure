"""Normal local API HTTP load, historical data, bounded soak and restart probes.

Only accepts an existing validated disposable commercial QA run. No provider
settings are inherited or mounted. HTTP stays on the same host WSL virtual interface; database publication is loopback-only.
"""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from collections import Counter
import argparse,ctypes,hashlib,http.client,ipaddress,json,os,re,secrets,shutil,socket,subprocess,threading,time,uuid
import psycopg2
from rsg01_baseline import protect_private
ROOT=Path(__file__).resolve().parents[1]

def _execute(qa,soak_seconds=120):
    assert re.fullmatch('[a-f0-9]{12}',qa)
    private=ROOT/'.local/commercial-qa'/qa
    accepted=json.loads((private/'validation.json').read_text());assert accepted['status']=='PASS' and accepted['real_provider_requests']==0
    container='azums-commercial-qa-'+qa
    assert subprocess.check_output(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',container],text=True).strip()=='commercial'
    folder=ROOT/'.local/rsg01'/('runtime-'+uuid.uuid4().hex[:12]);folder.mkdir(parents=True)
    protect_private(folder)
    subprocess.run(['docker','start',container],check=True,stdout=subprocess.DEVNULL)
    subprocess.run(['docker','update','--cpus','2','--memory','1024m','--memory-swap','2048m','--pids-limit','256',container],check=True,stdout=subprocess.DEVNULL)
    dbport=int(subprocess.check_output(['docker','inspect','--format','{{(index (index .NetworkSettings.Ports "5432/tcp") 0).HostPort}}',container],text=True).strip())
    password=(private/'password').read_text().strip()
    def sql(q,args=()):
        c=psycopg2.connect(host='127.0.0.1',port=dbport,user='azums_commercial_qa',password=password,dbname='azums_commercial_qa',connect_timeout=5)
        try:
            c.autocommit=True
            with c.cursor() as cur:
                cur.execute(q,args);return cur.fetchall() if cur.description else []
        finally:c.close()
    for _ in range(100):
        try:sql('SELECT 1');break
        except psycopg2.Error:time.sleep(.2)
    else:raise RuntimeError('QA database did not start')
    interface_json=subprocess.check_output(['powershell','-NoProfile','-Command',"Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.InterfaceAlias -like '*WSL*' } | Select-Object -ExpandProperty IPAddress | ConvertTo-Json -Compress"],text=True)
    decoded=json.loads(interface_json);interfaces=[decoded] if isinstance(decoded,str) else decoded
    interfaces=[a for a in interfaces if ipaddress.ip_address(a).is_private and not ipaddress.ip_address(a).is_loopback]
    assert interfaces,'No private local interface for the existing trusted-hop rule'
    proxy=interfaces[0]
    with socket.socket() as s:s.bind((proxy,0));port=s.getsockname()[1]
    env={k:v for k,v in os.environ.items() if not k.upper().startswith('AZUMS_')}
    for name,value in {'AZUMS_DATABASE_URL':f'postgres://azums_commercial_qa:{password}@127.0.0.1:{dbport}/azums_commercial_qa','AZUMS_IDENTITY_KEY':'07'*32,'AZUMS_SANDBOX_TOKEN':secrets.token_hex(32)}.items():
        p=folder/(name.lower()+'.private');p.write_text(value);env[name+'_FILE']=str(p)
    env.update(AZUMS_ENV='staging',AZUMS_API_BIND=f'{proxy}:{port}',AZUMS_BROWSER_ORIGIN='https://staging.getazums.com',AZUMS_HOSTED_ORIGIN='https://staging.getazums.com',AZUMS_TRUSTED_PROXY_IP=proxy,AZUMS_MAIL_DELIVERY='smtp',AZUMS_MAIL_RECIPIENTS='rsg01@example.test',AZUMS_NATIVE_WALLETS_ENABLED='true',AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED='false',RUST_LOG='warn')
    binary=ROOT/'target/debug/azums-api.exe';assert binary.is_file()
    orgs=[];cookies=[];staff_cookie=None;started=time.perf_counter();wal=sql('SELECT pg_current_wal_lsn()::text')[0][0]
    for i in range(4):
        org=str(uuid.uuid4());user=str(uuid.uuid4());token=secrets.token_hex(32)
        sql("INSERT INTO organizations(id,name) VALUES(%s,%s)",(org,f'RSG01_SYNTHETIC_HISTORY_{i}'))
        sql("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES(%s,%s,'RSG01 QA only','unusable-rsg01-hash',true,%s)",(user,f'rsg01-{user}@example.test',b'\x01'))
        sql("INSERT INTO iam_memberships(organization_id,user_id,role) VALUES(%s,%s,'owner')",(org,user))
        sql("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES(%s,%s,%s,true)",(str(uuid.uuid4()),user,hashlib.sha256(token.encode()).hexdigest()))
        orgs.append(org);cookies.append('__Host-azums_staging_session='+token)
        sql("""WITH rows AS(SELECT gen_random_uuid() id,g FROM generate_series(1,1000)g), inserted AS(
          INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher)
          SELECT id,%s,%s,'staging','rsg01_history_'||g,encode(sha256(id::text::bytea),'hex'),encode(sha256(id::text::bytea),'hex'),'synthetic-not-a-passkey','https://staging.getazums.com','quarantined',id::text,encode(sha256(id::text::bytea),'hex'),decode('01','hex') FROM rows RETURNING id)
          INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address)
          SELECT gen_random_uuid(),%s,id,'staging','base_sepolia',gen_random_uuid(),'0x'||substr(encode(sha256(id::text::bytea),'hex'),1,40) FROM inserted""",(org,user,org))
        sql("""INSERT INTO native_financial_events(id,organization_id,source_kind,source_id,event_type,document,document_sha256)
          SELECT gen_random_uuid(),%s,'transfer',gen_random_uuid(),'rsg01.synthetic_history','{"scope":"synthetic_history_not_settlement"}',encode(sha256('{"scope":"synthetic_history_not_settlement"}'::bytea),'hex') FROM generate_series(1,2500)""",(org,))
        if i==0:
            staff=secrets.token_hex(32);staff_cookie='__Host-azums_staging_staff='+staff
            sql("INSERT INTO iam_staff_access(user_id,role,active,platform_read) VALUES(%s,'read_only_admin',true,true)",(user,))
            sql("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified,audience,expires_at) VALUES(%s,%s,%s,true,'staff',now()+interval '2 hours')",(str(uuid.uuid4()),user,hashlib.sha256(staff.encode()).hexdigest()))
    seed_seconds=time.perf_counter()-started
    for table in ['native_wallet_accounts','native_wallet_enrollments','native_financial_events']:sql('ANALYZE '+table)
    plan=sql('EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT id FROM native_financial_events WHERE organization_id=%s ORDER BY created_at DESC,id DESC LIMIT 100',(orgs[0],))[0][0]
    (folder/'history-query-plan.json').write_text(json.dumps(plan,indent=2)+'\n')
    count_sql="SELECT (SELECT count(*) FROM native_transfers WHERE state='finalized'),(SELECT count(*) FROM native_deposits),(SELECT count(*) FROM native_usage_events),(SELECT count(*) FROM commercial_payment_receipts)"
    before=sql(count_sql)[0];log=(folder/'runtime.log').open('w');api=None;worker=None
    def launch(args=()):return subprocess.Popen([str(binary),*args],cwd=ROOT,env=env,stdout=log,stderr=log)
    connections_by_thread=threading.local()
    def request(path,cookie=None,method='GET'):
        start=time.perf_counter();c=getattr(connections_by_thread,'connection',None)
        if c is None:
            c=http.client.HTTPConnection(proxy,port,timeout=10,source_address=(proxy,0))
            connections_by_thread.connection=c
        try:
            h={'X-Azums-Client-IP':'198.51.100.20'}
            if cookie:h['Cookie']=cookie
            if method!='GET':h.update({'Origin':'https://staging.getazums.com','X-Azums-CSRF':'1','Content-Type':'application/json'})
            c.request(method,path,body='{}' if method!='GET' else None,headers=h);r=c.getresponse();body=r.read(2_097_153)
            if r.will_close:c.close();connections_by_thread.connection=None
            return r.status,(time.perf_counter()-start)*1000,len(body)
        except (OSError,http.client.HTTPException):
            c.close();connections_by_thread.connection=None
            return 0,(time.perf_counter()-start)*1000,0
    def ready():
        for _ in range(150):
            if api.poll() is not None:raise RuntimeError('local API exited; inspect private runtime.log')
            if request('/health/ready')[0]==200:return
            time.sleep(.1)
        raise RuntimeError('local API did not become ready')
    def sample():
        if os.name!='nt':return {'unsupported':True}
        result=subprocess.check_output(['powershell','-NoProfile','-Command',f'Get-Process -Id {api.pid} | Select-Object CPU,WorkingSet64,PeakWorkingSet64,Threads | ForEach-Object {{ [pscustomobject]@{{cpu_seconds=$_.CPU;rss_bytes=$_.WorkingSet64;peak_rss_bytes=$_.PeakWorkingSet64;threads=$_.Threads.Count}} }} | ConvertTo-Json -Compress'],text=True)
        return json.loads(result)
    def pct(v,p):return sorted(v)[int((len(v)-1)*p)] if v else None
    def host_budget():
        class Memory(ctypes.Structure):
            _fields_=[('length',ctypes.c_ulong),('load',ctypes.c_ulong)]+[(k,ctypes.c_ulonglong) for k in ('total','available','page_total','page_available','virtual_total','virtual_available','extended_available')]
        m=Memory();m.length=ctypes.sizeof(m)
        assert ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
        return {'available_host_ram_bytes':m.available,'free_workspace_disk_bytes':shutil.disk_usage(ROOT).free}
    print(json.dumps({'status':'RUNNING','folder':str(folder.relative_to(ROOT)),'requested_soak_seconds':soak_seconds}),flush=True)
    profiles=[]
    try:
        api=launch();ready()
        route_methods=0
        spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text())
        for path,methods in spec['paths'].items():
            if '/native/' not in path:continue
            rendered=re.sub(r'\{[^}]+\}','00000000-0000-4000-8000-000000000001',path).replace('/organizations/00000000-0000-4000-8000-000000000001/','/organizations/'+orgs[0]+'/')
            for method in methods:
                status,_,_=request(rendered,method=method.upper())
                assert status in (401,403),(path,method,status)
                route_methods+=1
        paths=['/v1/auth/me','/v1/organizations/{org}/wallets','/v1/organizations/{org}/native/collections','/v1/organizations/{org}/native/payouts','/v1/organizations/{org}/native/billing','/v1/organizations/{org}/native/compliance','/v1/organizations/{org}/native/records','/v1/internal/sections/organizations']
        staff_path='/v1/internal/organizations/'+orgs[0]+'/restrictions'
        assert request(staff_path,staff_cookie)[0]==200
        assert request(staff_path,staff_cookie,method='POST')[0]==403
        assert request(staff_path,cookies[0])[0] in (401,403)
        for path in paths:
            status,_,_=request(path.format(org=orgs[0]),staff_cookie if path.startswith('/v1/internal') else cookies[0]);assert status==200,(path,status)
        def one(i):
            tenant=i%4;path=paths[(i//4)%len(paths)].format(org=orgs[tenant]);status,ms,size=request(path,staff_cookie if path.startswith('/v1/internal') else cookies[tenant]);return tenant,status,ms,size
        for name,n,total in [('A_startup',10,100),('B_growth',50,500),('C_stress_100',100,1000),('C_stress_500',500,1000)]:
            initial=sample();start=time.perf_counter()
            with ThreadPoolExecutor(max_workers=n) as pool:rows=list(pool.map(one,range(total)))
            seconds=time.perf_counter()-start;final=sample();counts=Counter(s for _,s,_,_ in rows);unexpected=sum(v for k,v in counts.items() if k not in (200,429,503));success=[ms for _,s,ms,_ in rows if s==200]
            tenants={str(t):sum(tenant==t and s==200 for tenant,s,_,_ in rows) for t in range(4)}
            assert unexpected==0,(name,dict(counts));assert all(v>0 for v in tenants.values()),tenants
            connections,locks,size=sql("SELECT count(*),count(*) FILTER(WHERE wait_event_type='Lock'),pg_database_size(current_database()) FROM pg_stat_activity WHERE datname=current_database()")[0]
            profiles.append({'profile':name,'boundary':'normal_api_http','concurrency':n,'requests':total,'elapsed_seconds':seconds,'http_status_counts':dict(counts),'unexpected_errors':unexpected,'successes_per_second':len(success)/seconds,'success_latency_ms':{'p50':pct(success,.5),'p95':pct(success,.95),'p99':pct(success,.99)},'tenant_successes':tenants,'process_before':initial,'process_after':final,'cpu_single_core_percent':100*(final['cpu_seconds']-initial['cpu_seconds'])/seconds,'db_connections':connections,'db_lock_waiters_after':locks,'database_bytes':size})
            (folder/'profiles.json').write_text(json.dumps(profiles,indent=2)+'\n');print(json.dumps(profiles[-1]),flush=True)
        samples=[];resource_samples=[];history_growth=[];start=time.perf_counter();next_resource_sample=0;next_history_growth=30
        with ThreadPoolExecutor(max_workers=10) as pool:
            while time.perf_counter()-start<soak_seconds:
                rows=list(pool.map(one,range(40)));assert all(s in (200,429,503) for _,s,_,_ in rows)
                samples.append({'elapsed_seconds':time.perf_counter()-start,'successes':sum(s==200 for _,s,_,_ in rows),'success_p95_ms':pct([ms for _,s,ms,_ in rows if s==200],.95)})
                if time.perf_counter()-start>=next_resource_sample:
                    measurement_started=time.perf_counter()
                    connections,waiting=sql("SELECT count(*),count(*) FILTER(WHERE wait_event_type='Lock') FROM pg_stat_activity WHERE datname=current_database()")[0]
                    database_size,wal_bytes,pending_lookups,pending_hooks,indexing_delay=sql("SELECT pg_database_size(current_database()),pg_wal_lsn_diff(pg_current_wal_lsn(),%s)::text,(SELECT count(*) FROM native_deposit_lookups WHERE state='pending'),(SELECT count(*) FROM native_webhook_deliveries WHERE state IN ('pending','retry')),(SELECT coalesce(max(extract(epoch FROM clock_timestamp()-last_success_at)),0)::float8 FROM native_receiving_polling)",(wal,))[0]
                    vacuum=sql("SELECT sum(n_live_tup)::bigint,sum(n_dead_tup)::bigint,sum(autovacuum_count)::bigint,sum(autoanalyze_count)::bigint FROM pg_stat_user_tables")[0]
                    budget=host_budget()
                    row={'elapsed_seconds':time.perf_counter()-start,**sample(),**budget,'db_connections':connections,'db_lock_waiters':waiting,'database_bytes':database_size,'wal_growth_bytes':int(wal_bytes),'pending_deposit_lookups':pending_lookups,'pending_webhooks':pending_hooks,'oldest_successful_indexer_observation_age_seconds':indexing_delay,'pg_live_dead_autovacuum_autoanalyze':vacuum,'sample_query_ms':1000*(time.perf_counter()-measurement_started)}
                    resource_samples.append(row)
                    with (folder/'soak-progress.jsonl').open('a',encoding='utf-8') as stream:stream.write(json.dumps(row)+'\n')
                    if budget['available_host_ram_bytes']<2*1024**3 or budget['free_workspace_disk_bytes']<4*1024**3:
                        (folder/'resource-constraint.json').write_text(json.dumps({'status':'NOT_TESTED_REMAINING_DURATION','requested_seconds':soak_seconds,'actual_seconds':time.perf_counter()-start,'reason':'host safety floor reached',**row},indent=2)+'\n')
                        raise RuntimeError('host RAM/disk safety floor reached; unexecuted soak scope is NOT TESTED')
                    next_resource_sample=time.perf_counter()-start+10
                if time.perf_counter()-start>=next_history_growth:
                    for org in orgs:
                        sql("""INSERT INTO native_financial_events(id,organization_id,source_kind,source_id,event_type,document,document_sha256)
                          SELECT gen_random_uuid(),%s,'transfer',gen_random_uuid(),'rsg01.synthetic_growth','{"scope":"synthetic_growth_not_settlement"}',encode(sha256('{"scope":"synthetic_growth_not_settlement"}'::bytea),'hex') FROM generate_series(1,1000)""",(org,))
                    rows,size=sql("SELECT count(*),pg_database_size(current_database()) FROM native_financial_events WHERE event_type IN ('rsg01.synthetic_history','rsg01.synthetic_growth')")[0]
                    history_growth.append({'elapsed_seconds':time.perf_counter()-start,'synthetic_events':rows,'database_bytes':size})
                    next_history_growth+=60
                time.sleep(.2)
        end_sample=sample();api.kill();api.wait(timeout=15);api=launch();ready();assert request('/v1/organizations/'+orgs[0]+'/native/records',cookies[0])[0] in (200,429)
        worker=launch(['native-observer']);time.sleep(2);assert worker.poll() is None;worker.kill();worker.wait(timeout=15);worker=launch(['native-observer']);time.sleep(2);assert worker.poll() is None
        assert sql("SELECT count(*) FROM service_heartbeats WHERE service='native-observer'")[0][0]>0
        assert before==sql(count_sql)[0]
        growth=sql('SELECT pg_wal_lsn_diff(pg_current_wal_lsn(),%s)::text',(wal,))[0][0];vacuum=sql("SELECT n_live_tup,n_dead_tup FROM pg_stat_user_tables WHERE relname='native_financial_events'")[0];sql('VACUUM (ANALYZE) native_financial_events')
        result={'status':'PASS','scope':'LOCAL_NORMAL_API_CAPACITY_SOAK_AND_PROCESS_DRILLS','qa_run':qa,'unauthenticated_native_route_methods_checked':route_methods,'api_binary_sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'historical_dataset':{'synthetic_quarantined_wallets':4000,'synthetic_events':10000,'provider_wallet_creations':0,'seed_seconds':seed_seconds},'database_limits':{'cpus':2,'memory_mib':1024},'profiles':profiles,'soak':{'requested_seconds':soak_seconds,'samples':samples,'final_process':end_sample,'long_run_leak_freedom_certified':False},'api_kill_restart':True,'worker_kill_restart':True,'financial_completion_counts_preserved':True,'wal_growth_bytes':growth,'history_stats_before_vacuum':vacuum,'real_provider_requests':0,'provider_settings_mounted':False,'pushed':False,'vps_used':False,'production_capacity_certified':False}
        result['soak']['resource_samples']=resource_samples
        result['soak'].update(actual_seconds=time.perf_counter()-start,scope='read_only_normal_API_and_synthetic_history_growth_not_hour_long_funded_execution',qa_staff_session_lifetime_hours=2,resource_guard={'minimum_host_ram_bytes':2*1024**3,'minimum_free_disk_bytes':4*1024**3},indexer_age_metric='age of existing QA observations; independent active stream delay measured by worker-pressure gate')
        result['http_connection_policy']='per_thread_keepalive; transport failures recorded without automatic retry'
        result['historical_dataset']['growth_samples']=history_growth
        result['historical_dataset']['final_synthetic_events']=10000+4000*len(history_growth)
        (folder/'history-query-plan-after-growth.json').write_text(json.dumps(sql('EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) SELECT id FROM native_financial_events WHERE organization_id=%s ORDER BY created_at DESC,id DESC LIMIT 100',(orgs[0],))[0][0],indent=2)+'\n')
        result['approved_staff_route_http_audience_and_read_only_rejection_verified']=True
        (folder/'validation.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':'PASS','folder':str(folder.relative_to(ROOT))}),flush=True);return folder
    finally:
        for child in [worker,api]:
            if child and child.poll() is None:child.kill();child.wait(timeout=15)
        log.close();subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL)

def run(qa,soak_seconds=120):
    assert re.fullmatch('[a-f0-9]{12}',qa)
    container='azums-commercial-qa-'+qa
    assert subprocess.check_output(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',container],text=True).strip()=='commercial'
    try:return _execute(qa,soak_seconds)
    finally:subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL)

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('run');p.add_argument('--soak-seconds',type=int,default=120);a=p.parse_args();assert 60<=a.soak_seconds<=3600;run(a.run,a.soak_seconds)
