"""Run M09-M29 workflow/failure checks in two task-owned local fixture stacks.

Requires an already-built current-source azums-local image. No provider credentials,
hosted database, real wallet or real-money operation is used. Volumes are retained.
"""
from pathlib import Path
import json,os,sys,subprocess,time,socket,secrets,importlib,contextlib,argparse,re,traceback,hashlib
from datetime import datetime,timezone
root=Path(__file__).resolve().parents[1];sys.path.insert(0,str(root/'tools'))
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--image',required=True);parser.add_argument('--run-id',required=True);parser.add_argument('--first',type=int,default=9);parser.add_argument('--last',type=int,default=29);parser.add_argument('--port-offset',type=int,default=0);args=parser.parse_args()
assert 9<=args.first<=args.last<=29 and 0<=args.port_offset<=5000
assert re.fullmatch(r'azums-local:[a-zA-Z0-9_.-]{1,64}',args.image)
assert re.fullmatch(r'[a-z0-9][a-z0-9-]{0,35}',args.run_id)
image=args.image;tag=image.split(':',1)[1];source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
import dev_stack
run=args.run_id;folder=root/'.local/reliability'/run;state=folder/'runtime';assert not (state/'started.json').exists()
state.mkdir(parents=True,exist_ok=True)
if os.name=='nt':
 owner=subprocess.check_output(['whoami'],text=True).strip();subprocess.run(['icacls',str(state),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,stdout=subprocess.DEVNULL)
original=dev_stack.environment
def environment(name,image=None):
 env=original(name,tag)
 for key in ['AZUMS_API_PORT','AZUMS_LAB_PORT','AZUMS_SIGNER_PORT','AZUMS_DATABASE_PORT']:env[key]=str(int(env[key])+args.port_offset)
 env['AZUMS_BROWSER_ORIGIN']='http://127.0.0.1:'+env['AZUMS_API_PORT']
 env['AZUMS_PROJECT_NAME']='azums-reliability-'+run+'-'+name;env['AZUMS_SECRET_DIRECTORY']=(state.relative_to(root)/name/'secrets').as_posix();env['AZUMS_SIGNER_KEY_DIRECTORY']=(state.relative_to(root)/name/'signer').as_posix();return env
dev_stack.environment=environment
LOCAL=environment('local');SANDBOX=environment('sandbox')
for env in [LOCAL,SANDBOX]:
 assert not subprocess.check_output(['docker','ps','--all','--quiet','--filter','label=com.docker.compose.project='+env['AZUMS_PROJECT_NAME']],text=True).strip(),'Test namespace already has containers'
 assert not subprocess.check_output(['docker','volume','ls','--quiet','--filter','label=com.docker.compose.project='+env['AZUMS_PROJECT_NAME']],text=True).strip(),'Test namespace already has retained volumes'
 for variable in ['AZUMS_API_PORT','AZUMS_LAB_PORT','AZUMS_SIGNER_PORT','AZUMS_DATABASE_PORT']:
  with socket.socket() as sock:sock.bind(('127.0.0.1',int(env[variable])))
assert subprocess.run(['docker','image','inspect',image],capture_output=True).returncode==0
with (state/'started.json').open('x',encoding='utf-8') as guard:json.dump({'started_at':datetime.now(timezone.utc).isoformat(),'projects':[LOCAL['AZUMS_PROJECT_NAME'],SANDBOX['AZUMS_PROJECT_NAME']],'fixture_only':True},guard)
report={'scope':'ISOLATED_LOCAL_FIXTURE_PRODUCT_FAILURE_WORKFLOWS','source_commit':source,'image_id':subprocess.check_output(['docker','image','inspect',image,'--format','{{.Id}}'],text=True).strip(),'test_files_sha256':{p:hashlib.sha256((root/p).read_bytes()).hexdigest() for p in ['tools/check_product_workflows.py','tools/check_v2_m11.py','tools/check_v2_m21.py','tools/check_v2_m22.py']},'provider_requests':0,'hosted_databases_touched':False,'real_money':False,'checks':[],'started_at':datetime.now(timezone.utc).isoformat()}
try:
 with (folder/'local-stack.log').open('w',encoding='utf-8') as log:
  for env in [LOCAL,SANDBOX]:
   secret=root/env['AZUMS_SECRET_DIRECTORY'];secret.mkdir(parents=True,exist_ok=True)
   password=secrets.token_hex(32)
   values={name:secrets.token_hex(32) for name in ['sandbox_token','identity_key','lab_token','billing_psp_key','signer_transport_token']}
   values.update(postgres_password=password,database_url=f'postgres://azums_local:{password}@postgres:5432/azums_local',database_url_host=f'postgres://azums_local:{password}@127.0.0.1:'+env['AZUMS_DATABASE_PORT']+'/azums_local')
   for name,value in values.items():
    with (secret/name).open('x',encoding='utf-8') as file:file.write(value)
   key=root/env['AZUMS_SIGNER_KEY_DIRECTORY'];key.mkdir(parents=True,exist_ok=True)
   for operation in ['init-provider','init-sponsor','init-base-sponsor','init-receipt']:
    subprocess.run(['docker','run','--rm','--network','none','--user','0','--mount',f'type=bind,source={key},target=/setup',image,'azums-signer-fixture',operation,'/setup'],check=True,stdout=log,stderr=log)
   subprocess.run(['docker','compose','up','-d','--no-build','--pull','never','--scale','worker=2'],cwd=root,env=env,check=True,stdout=log,stderr=log)
   dev_stack.wait_ready(env)
 os.environ.update(LOCAL)
 import check_m07
 check_m07.BASE='http://127.0.0.1:'+LOCAL['AZUMS_API_PORT']
 print(json.dumps({'local_isolated_stack_ready':True,'projects':[LOCAL['AZUMS_PROJECT_NAME'],SANDBOX['AZUMS_PROJECT_NAME']]}),flush=True)
 for number in range(args.first,args.last+1):
  name=f'check_v2_m{number:02d}';os.environ['AZUMS_EVIDENCE_DIRECTORY']=str(folder.relative_to(root)/('m'+str(number)))
  item={'milestone':number,'module':name};started=time.monotonic()
  with (folder/(name+'.log')).open('w',encoding='utf-8') as log,contextlib.redirect_stdout(log),contextlib.redirect_stderr(log):
   try:
    module=importlib.import_module(name);module.main();item.update(status='PASS',checks=list(getattr(module,'CHECKS',[])))
   except Exception as error:
    traceback.print_exc(file=log);item.update(status='FAIL',error_type=type(error).__name__,details_omitted=True)
  item['elapsed_seconds']=round(time.monotonic()-started,2);report['checks'].append(item)
  (folder/'local-products.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
  print(json.dumps({k:v for k,v in item.items() if k!='checks'}),flush=True)
  # Fault scenarios may stop workers; resume only this task's isolated workers.
  if item['status']=='FAIL':
   for env in [LOCAL,SANDBOX]:subprocess.run(['docker','compose','start','worker'],cwd=root,env=env,capture_output=True)
 report['status']='PASS' if all(x['status']=='PASS' for x in report['checks']) else 'FAIL_OR_PARTIAL'
finally:
 report['finished_at']=datetime.now(timezone.utc).isoformat()
 for env in [LOCAL,SANDBOX]:
  assert env['AZUMS_PROJECT_NAME']=='azums-reliability-'+run+'-'+env['AZUMS_ENVIRONMENT']
  r=subprocess.run(['docker','compose','down'],cwd=root,env=env,capture_output=True)
  report.setdefault('cleanup',[]).append({'project':env['AZUMS_PROJECT_NAME'],'containers_stopped':r.returncode==0,'volumes_retained':True})
 (folder/'local-products.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'status':report.get('status','INCOMPLETE'),'modules':len(report['checks'])}));sys.exit(0 if report.get('status')=='PASS' else 1)
