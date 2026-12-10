"""One separately approved pinned read-only staging recheck; no provider use."""
import argparse,contextlib,datetime,hashlib,io,json,os,pathlib,subprocess,sys
ROOT=pathlib.Path.cwd().resolve();BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960'
REMOTE=ROOT/'docs/rsg02/proposals/staging-wallet-rollout/inspect-staging.py'
PIN='89828c766bf5249ed32d3f067b57cd81d6b6ee7356c5e8336f75fec98ed1813b'
def offline():
 from unittest.mock import patch
 from types import SimpleNamespace
 raw=REMOTE.read_bytes();assert hashlib.sha256(raw).hexdigest()==PIN
 calls=[]
 fixture={'Config':{'Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':'postgres'},'Image':'postgres:17@sha256:local-fixture','Env':['POSTGRES_USER=azums_staging','POSTGRES_DB=azums_staging','PGPASSWORD=PRIVATE_MARKER_DO_NOT_EMIT'],'Cmd':['PRIVATE_MARKER_DO_NOT_EMIT']},'State':{'Status':'running'},'Image':'sha256:fixture','HostConfig':{},'Mounts':[]}
 def mock(args,**kwargs):
  calls.append(args);assert args[0]=='docker' and kwargs['timeout']==12
  if args[1]=='ps':out='azums-staging-postgres-1\n'
  elif args[1]=='inspect':out=json.dumps([fixture])
  else:
   assert args[1]=='exec' and args[3]=='psql' and 'BEGIN READ ONLY;' in args[-1] and 'COMMIT;' in args[-1]
   import re
   assert not re.search(r'\b(INSERT|UPDATE|DELETE|ALTER|DROP|GRANT|REVOKE|TRUNCATE|COPY)\b',args[-1],re.I)
   out='{"database":"azums_staging","migrations":[]}\n'
  return SimpleNamespace(returncode=0,stdout=out)
 old=pathlib.Path.read_text
 def read(path,*args,**kwargs):
  if path.as_posix()=='/proc/meminfo':return 'MemTotal: 8000000 kB\nMemAvailable: 4000000 kB\n'
  return old(path,*args,**kwargs)
 for bad in [False,True]:
  fixture['Config']['Labels']['com.docker.compose.project']='other' if bad else 'azums-staging'
  output=io.StringIO()
  with patch('subprocess.run',mock),patch('pathlib.Path.read_text',read),patch('shutil.disk_usage',return_value=SimpleNamespace(free=12345)),contextlib.redirect_stdout(output):
   try:exec(compile(raw,str(REMOTE),'exec'),{})
   except RuntimeError:
    assert bad
   else:
    assert not bad and 'PRIVATE_MARKER_DO_NOT_EMIT' not in output.getvalue()
    assert json.loads(output.getvalue())['provider_requests']==0
 assert len(calls)==5
 print(json.dumps({'status':'PASS_OFFLINE_SCOPE_REDACTION_AND_TARGET_DENIAL','actual_ssh_sessions':0,'actual_provider_requests':0,'remote_program_sha256':PIN}))
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--offline-tests',action='store_true');p.add_argument('--execute',action='store_true');p.add_argument('--approval-reference');a=p.parse_args()
 raw=REMOTE.read_bytes();assert hashlib.sha256(raw).hexdigest()==PIN
 if a.offline_tests:offline();return
 scope={'operation':'one pinned SSH session; staging container/schema/role metadata and exact old guard state only','remote_program_sha256':PIN,'provider_requests':0,'remote_mutations':False,'expected_incremental_cost_usd':0,'max_ssh_seconds':180,'max_command_seconds':12,'max_output_bytes':160000}
 if not a.execute:print(json.dumps(scope,indent=2));return
 assert a.approval_reference
 receipt=BASE/'wallet-rollout-readonly-once.json'
 with receipt.open('x',encoding='utf-8') as f:json.dump({'state':'CONSUMED_BEFORE_CONNECT','approval_reference':a.approval_reference,'scope':scope},f)
 state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text());prior=json.loads((BASE/'host-inventory.json').read_text())
 assert state['host']==prior['scope']['destination'] and state['user']==prior['scope']['account']
 client=pathlib.Path(os.environ['SYSTEMROOT'])/'System32/OpenSSH/ssh.exe'
 command=[str(client),'-F','NUL','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','UserKnownHostsFile='+str(ROOT/'.local/deploy-keys/known_hosts'),'-o','GlobalKnownHostsFile=NUL','-o','UpdateHostKeys=no','-o','IdentitiesOnly=yes','-o','IdentityAgent=none','-o','ForwardAgent=no','-o','ClearAllForwardings=yes','-o','ConnectionAttempts=1','-o','ConnectTimeout=12','-o','ServerAliveInterval=15','-o','ServerAliveCountMax=2','-i',state['private_key'],state['user']+'@'+state['host'],'python3 -']
 output=BASE/('wallet-rollout-readonly-'+datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')+'.json');assert not output.exists()
 try:result=subprocess.run(command,input=raw,capture_output=True,timeout=180)
 except subprocess.TimeoutExpired:
  output.write_text(json.dumps({'status':'READONLY_TIMEOUT_NO_RETRY','approval_reference':a.approval_reference,'scope':scope})+'\n');raise SystemExit('Bounded read timed out; no retry')
 if result.returncode or len(result.stdout)>160000:
  output.write_text(json.dumps({'status':'READONLY_FAILED_NO_RETRY','exit_code':result.returncode,'approval_reference':a.approval_reference,'scope':scope})+'\n');raise SystemExit('Read failed; no stderr or secret values emitted; no retry')
 data=json.loads(result.stdout);assert data['mutations'] is False and data['provider_requests']==0
 data.update(scope=scope,approval_reference=a.approval_reference,operator_sha256=hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest())
 output.write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
 print(json.dumps({'status':'PASS_APPROVED_READONLY_STAGING_RECHECK','result':output.relative_to(ROOT).as_posix(),'ssh_sessions':1,'provider_requests':0,'remote_mutations':False}))
if __name__=='__main__':main()
