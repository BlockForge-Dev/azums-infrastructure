import json,subprocess,re,pathlib,hashlib,os,shutil
out={'operation':'STAGING-WALLET-ROLLOUT-READONLY','provider_requests':0,'mutations':False}
def run(args):
 p=subprocess.run(args,capture_output=True,text=True,timeout=12)
 if p.returncode or len(p.stdout)>150000:raise RuntimeError('bounded metadata read failed')
 return p.stdout
def inspect(name):
 v=json.loads(run(['docker','inspect',name]))[0]
 if v['Config'].get('Labels',{}).get('com.docker.compose.project')!='azums-staging':raise RuntimeError('staging label mismatch')
 return v
names=run(['docker','ps','-a','--filter','label=com.docker.compose.project=azums-staging','--format','{{.Names}}']).splitlines()
if not 1<=len(names)<=20:raise RuntimeError('bounded staging container set required')
items=[]
for name in names:
 if not re.fullmatch(r'[A-Za-z0-9_.-]{1,100}',name):raise RuntimeError('invalid container name')
 c=inspect(name);env=dict(x.split('=',1) for x in c['Config'].get('Env',[]) if '=' in x);labels=c['Config'].get('Labels',{});h=c['HostConfig']
 command=c['Config'].get('Cmd',[])
 known={'native-observer','payment-worker','mail-worker','provider-oneoff','watchdog'}
 items.append({'name':name,'service':labels.get('com.docker.compose.service'),'state':c['State']['Status'],'image':c['Image'],'image_reference':c['Config']['Image'],'compose_directory':labels.get('com.docker.compose.project.working_dir'),'compose_files':labels.get('com.docker.compose.project.config_files'),'recognized_commands':[x for x in command if x in known],'environment':env.get('AZUMS_ENV'),'cpu_limit':h.get('NanoCpus'),'memory_limit':h.get('Memory'),'pids_limit':h.get('PidsLimit'),'mounts':[{'destination':m['Destination'],'type':m['Type'],'writable':m['RW']} for m in c['Mounts']],'review_flags':{k:env[k] for k in ['AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED','AZUMS_ONEOFF_CONTINUATION_RECONCILIATION_ENABLED','AZUMS_ORIGINAL_CASE_REVIEW_ENABLED'] if env.get(k) in ('true','false')}})
 if name=='azums-staging-postgres-1':
  user=env.get('POSTGRES_USER');db=env.get('POSTGRES_DB')
  if db!='azums_staging' or not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]{0,62}',user or ''):raise RuntimeError('exact staging database target required')
  sql="""BEGIN READ ONLY; SET LOCAL statement_timeout='5s';
SELECT json_build_object('database',current_database(),'binding',(SELECT environment FROM public.azums_environment WHERE singleton),'migrations',(SELECT json_agg(json_build_object('version',version,'success',success,'checksum',encode(checksum,'hex')) ORDER BY version) FROM public._sqlx_migrations));
SELECT coalesce(json_agg(json_build_object('role',rolname,'superuser',rolsuper,'create_role',rolcreaterole,'create_database',rolcreatedb,'bypass_rls',rolbypassrls,'replication',rolreplication,'inherit',rolinherit,'login',rolcanlogin)), '[]') FROM pg_roles WHERE rolname=current_user OR rolname LIKE 'azums_staging_%' OR rolname IN(SELECT usename FROM pg_stat_activity WHERE datname=current_database());
SELECT coalesce(json_agg(x),'[]') FROM(SELECT usename,backend_type,count(*) FROM pg_stat_activity WHERE datname=current_database() GROUP BY usename,backend_type)x;
SELECT json_build_object('state',state,'reservations',dispatch_attempts,'closed',closed_at IS NOT NULL,'intent_sha256',intent_sha256,'activity_present',provider_activity IS NOT NULL,'child_present',provider_child IS NOT NULL,'expires_at',expires_at) FROM public.turnkey_oneoff_creations WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17';
SELECT json_build_object('public_tables',count(*),'owner_count',count(DISTINCT relowner)) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind IN('r','p','v','S');
COMMIT;"""
  out['database_metadata']=[json.loads(x) for x in run(['docker','exec',name,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',user,'-d',db,'-c',sql]).splitlines() if x.strip().startswith(('{','['))]
out['staging_containers']=items
if 'database_metadata' not in out:raise RuntimeError('expected staging PostgreSQL not found')
out['host_resources']={'logical_cpus':os.cpu_count(),'disk_free_bytes':shutil.disk_usage('/').free,'memory':{k:int(v.split()[0])*1024 for k,v in (line.split(':',1) for line in pathlib.Path('/proc/meminfo').read_text().splitlines()) if k in ('MemTotal','MemAvailable')}}
print(json.dumps(out))
