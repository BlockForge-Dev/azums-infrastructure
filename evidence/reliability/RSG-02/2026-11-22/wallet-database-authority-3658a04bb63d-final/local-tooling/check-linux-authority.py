"""Run the SAME database/startup checks through the actual local Linux image."""
import argparse,hashlib,importlib.util,json,pathlib,shutil,subprocess,sys,uuid
from unittest.mock import patch
from urllib.parse import urlsplit
ROOT=pathlib.Path.cwd().resolve();BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960';sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import protect_private
from rsg02_release import sha,write

def main(candidate):
 candidate=candidate.resolve();assert candidate.is_relative_to(BASE)
 result=json.loads((candidate/'release-image.json').read_text());assert result['status']=='BUILT_PENDING_RUNTIME_AND_FINAL_ACCEPTANCE' and result['source_unchanged']
 image=result['image_id'];actual=json.loads(subprocess.check_output(['docker','image','inspect',image],text=True))[0];assert actual['Config']['User']=='10001:10001' and actual['Config']['Labels']['com.azums.accepted-source']==result['source_sha256']
 folder=BASE/('linux-authority-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
 shadow=folder/'shadow';(shadow/'target/debug').mkdir(parents=True);(shadow/'.local/rsg02').mkdir(parents=True)
 shutil.copytree(candidate/'checkpoint/migrations',shadow/'migrations');shutil.copytree(candidate/'checkpoint/infra/rsg02',shadow/'infra/rsg02')
 extract='azums-linux-extract-'+uuid.uuid4().hex[:10]
 subprocess.run(['docker','create','--name',extract,'--label','azums.test=linux-authority-extract',image],check=True,capture_output=True)
 binary=shadow/'target/debug/azums-api.exe'
 try:subprocess.run(['docker','cp',extract+':/usr/local/bin/azums-api',str(binary)],check=True,capture_output=True)
 finally:
  assert subprocess.check_output(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',extract]).strip()==b'linux-authority-extract'
  subprocess.run(['docker','rm',extract],check=True,capture_output=True)
 assert binary.read_bytes()[:4]==b'\x7fELF' and sha(binary)==result['linux_binary_sha256']
 network='azums-linux-authority-'+uuid.uuid4().hex[:10]
 subprocess.run(['docker','network','create','--internal','--label','azums.test=linux-authority',network],check=True,capture_output=True)
 spec=importlib.util.spec_from_file_location('tested_authority',ROOT/'tools/check_database_authority.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);module.ROOT=shadow
 original_run=subprocess.run;original_popen=subprocess.Popen;names=[];postgres_names=[];launched=[]
 node='node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'
 original_run(['docker','image','inspect',node],check=True,capture_output=True,timeout=10)
 def translated(env,command,serve=False):
  name='azums-linux-proof-api-'+uuid.uuid4().hex[:10];names.append(name)
  args=['docker','run','--rm','--name',name,'--label','azums.test=linux-authority-api','--network',network,'--read-only','--tmpfs','/tmp:rw,nosuid,size=16m','--memory','256m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true']
  for key,value in env.items():
   if not key.startswith('AZUMS_'):continue
   if key.endswith('_FILE'):
    path=pathlib.Path(value);assert path.is_relative_to(shadow)
    if key=='AZUMS_DATABASE_URL_FILE':
     url=urlsplit(path.read_text());data=f'{url.scheme}://{url.username}:{url.password}@database:5432{url.path}'
     rewritten=path.with_name(path.name+'.linux')
     if rewritten.exists():assert rewritten.read_text()==data
     else:rewritten.write_text(data)
     path=rewritten
    target='/run/secrets/'+key.lower()
    args+=['--mount',f'type=bind,source={path},target={target},readonly','-e',key+'='+target]
   elif key=='AZUMS_API_BIND':
    port=value.rsplit(':',1)[1]
    args+=['-e',key+'=0.0.0.0:8080']
   else:args+=['-e',key+'='+value]
  args += [image,'azums-api',*command[1:]]
  launched.append({'name':name,'image_id':image,'mode':'server' if serve else 'cli','arguments':command[1:],'secret_sources':'generated isolated DB/identity/sandbox only; individually mounted','provider_settings_mounted':False})
  return args,name
 def run(args,*a,**kwargs):
  if str(args[0])==str(binary):
   translated_args,_=translated(kwargs['env'],list(args));return original_run(translated_args,*a,**kwargs)
  if len(args)>2 and args[0]=='docker' and args[1]=='run':
   assert '--name' in args;postgres_names.append(args[args.index('--name')+1])
   args=[*args[:2],'--network',network,'--network-alias','database',*args[2:]]
  return original_run(args,*a,**kwargs)
 class ContainerProcess:
  def __init__(self,process,name):self.process=process;self.name=name
  def poll(self):return self.process.poll()
  def terminate(self):original_run(['docker','stop','--time','5',self.name],capture_output=True,timeout=15)
  def wait(self,timeout):return self.process.wait(timeout=timeout)
 def popen(args,*a,**kwargs):
  if str(args[0])==str(binary):
   replacement,name=translated(kwargs['env'],list(args),True);return ContainerProcess(original_popen(replacement,*a,**kwargs),name)
  return original_popen(args,*a,**kwargs)
 def local_readiness(url,timeout):
  # Probe actual HTTP in the API's internal network namespace. Host publishing
  # is unavailable for an internal-only bridge on this Docker Desktop host.
  parsed=urlsplit(url)
  assert parsed.scheme=='http' and parsed.hostname=='127.0.0.1' and parsed.path=='/health/ready'
  assert launched and launched[-1]['mode']=='server'
  script="try{const r=await fetch('http://127.0.0.1:8080/health/ready',{signal:AbortSignal.timeout(1000)});console.log(r.status)}catch{process.exit(2)}"
  answer=original_run(['docker','run','--pull=never','--rm','--network','container:'+launched[-1]['name'],'--user','10001:10001','--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',node,'node','--input-type=module','-e',script],capture_output=True,timeout=10)
  if answer.returncode:raise OSError('isolated image HTTP readiness unavailable')
  status=int(answer.stdout.strip())
  class Response:
   def __enter__(self):self.status=status;return self
   def __exit__(self,*args):return False
  return Response()
 status='FAIL';underlying=None
 try:
  with patch('subprocess.run',run),patch('subprocess.Popen',popen),patch.object(module,'urlopen',local_readiness):module.main(shadow/'.local/rsg02')
  runs=list((shadow/'.local/rsg02').glob('database-authority-*/validation.json'));assert len(runs)==1
  underlying=json.loads(runs[0].read_text());assert underlying['status']=='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP' and underlying['binary_sha256']==sha(binary)
  assert all(x['image_id']==image and not x['provider_settings_mounted'] for x in launched)
  status='PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP'
 finally:
  for name in names:
   inspected=original_run(['docker','inspect',name],capture_output=True,text=True,timeout=10)
   if inspected.returncode:continue
   obj=json.loads(inspected.stdout)[0];assert obj['Config']['Labels']['azums.test']=='linux-authority-api' and obj['Image']==image
   original_run(['docker','stop','--time','3',name],capture_output=True,timeout=10)
  for name in postgres_names:
   inspected=original_run(['docker','inspect',name],capture_output=True,text=True,timeout=10)
   if inspected.returncode:continue
   obj=json.loads(inspected.stdout)[0];assert obj['Config']['Labels']['azums.test']=='database-authority'
   original_run(['docker','stop','--time','3',name],capture_output=True,timeout=10);original_run(['docker','rm','-v',name],capture_output=True,check=True,timeout=10)
  assert subprocess.check_output(['docker','network','inspect','--format','{{index .Labels "azums.test"}}',network]).strip()==b'linux-authority'
  original_run(['docker','network','rm',network],capture_output=True,check=True,timeout=20)
  write(folder/'validation.json',{'status':status,'source_sha256':result['source_sha256'],'image_id':image,'linux_binary_sha256':sha(binary),'runtime_user':actual['Config']['User'],'underlying_check':underlying,'actual_container_invocations':launched,'same_checked_harness_sha256':sha(ROOT/'tools/check_database_authority.py'),'adapter_sha256':sha(pathlib.Path(__file__)),'network_internal':True,'provider_requests':0,'vps_used':False,'uploaded':False,'deployed':False})
  print(json.dumps({'status':status,'result':(folder/'validation.json').relative_to(ROOT).as_posix()}),flush=True)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('candidate',type=pathlib.Path);main(p.parse_args().candidate)
