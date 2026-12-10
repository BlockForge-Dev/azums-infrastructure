"""Prepared read-only Hostinger inventory. Default prints scope; execution needs approval reference."""
from pathlib import Path
import argparse,hashlib,json,re,subprocess
ROOT=Path(__file__).resolve().parents[1]
REMOTE=r'''
import json,subprocess,os,re
def run(args):
 try:
  r=subprocess.run(args,capture_output=True,text=True,timeout=12)
  return {'exit_code':r.returncode,'stdout':r.stdout[:24000]}
 except FileNotFoundError:return {'exit_code':127,'stdout':'','status':'COMMAND_NOT_AVAILABLE'}
 except subprocess.TimeoutExpired:return {'exit_code':124,'stdout':'','status':'READ_TIMEOUT'}
out={'scope':'READ_ONLY_RSG02_HOST_INVENTORY','host':{}}
for name,args in {
 'os':['cat','/etc/os-release'],'kernel':['uname','-srmo'],
 'memory':['free','-m'],'storage':['df','-BM','/','/opt','/var/lib/docker'],
 'cpu':['getconf','_NPROCESSORS_ONLN'],'uptime':['uptime'],
 'containers':['docker','ps','--format','{{.Names}}|{{.Image}}|{{.Status}}|{{.Ports}}'],
 'listeners':['ss','-lnt'],'firewall':['ufw','status'],
 'timer_names':['systemctl','list-timers','--all','--no-pager','--plain']}.items():
 out['host'][name]=run(args)
names=run(['docker','ps','--filter','label=com.docker.compose.project=azums-staging','--format','{{.Names}}'])['stdout'].splitlines()
out['staging_containers']=[]
for name in names:
 raw=json.loads(subprocess.check_output(['docker','inspect',name],text=True,timeout=12))[0]
 allowed={'AZUMS_ENV','AZUMS_FAULTS_ENABLED','AZUMS_LAB_ENABLED','AZUMS_SIGNER_FIXTURE_ENABLED','AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_PAYSTACK_ENABLED','AZUMS_PAYSTACK_TEST_TRANSPORT_ONLY','POSTGRES_USER','POSTGRES_DB'}
 env=dict(x.split('=',1) for x in raw['Config'].get('Env',[]) if '=' in x)
 item={'name':name,'image_id':raw['Image'],'image_reference':raw['Config']['Image'],'user':raw['Config'].get('User'),'read_only':raw['HostConfig']['ReadonlyRootfs'],'memory_limit':raw['HostConfig']['Memory'],'cpu_limit':raw['HostConfig'].get('NanoCpus'),'ports':raw['NetworkSettings']['Ports'],'mounts':[{'type':m['Type'],'destination':m['Destination'],'writable':m['RW']} for m in raw['Mounts']],'configuration_flags':{k:env[k] for k in allowed if k in env},'private_setting_paths_present':sorted(k for k in env if k.startswith('AZUMS_') and k.endswith('_FILE'))}
 if raw['Config']['Labels'].get('com.docker.compose.service')=='postgres':
  user=env.get('POSTGRES_USER','');db=env.get('POSTGRES_DB','')
  if re.fullmatch(r'[A-Za-z0-9_]{1,63}',user) and re.fullmatch(r'[A-Za-z0-9_]{1,63}',db):
   query="BEGIN READ ONLY; SELECT 'migration_count='||count(*)||', max='||max(version) FROM _sqlx_migrations WHERE success; SELECT json_agg(json_build_object('version',version,'checksum',encode(checksum,'hex'),'success',success) ORDER BY version) FROM _sqlx_migrations; SELECT 'public_tables='||count(*) FROM pg_tables WHERE schemaname='public'; SELECT 'connections='||count(*) FROM pg_stat_activity; SELECT 'database_bytes='||pg_database_size(current_database()); COMMIT;"
   item['database_metadata']=run(['docker','exec',name,'psql','-X','-At','-v','ON_ERROR_STOP=1','-U',user,'-d',db,'-c',query])
 out['staging_containers'].append(item)
out.update(deployed=False,credentials_emitted=False,provider_requests=0)
print(json.dumps(out))
'''
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--execute',action='store_true');p.add_argument('--approval-reference');p.add_argument('--output',type=Path);a=p.parse_args()
 state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text())
 scope={'operation':'one pinned-host SSH session; read-only operating-system, container, firewall and staging schema metadata','destination':state['host'],'account':state['user'],'expected_incremental_cost':'0; existing VPS only','provider_requests':0,'remote_mutations':False,'script_sha256':hashlib.sha256(REMOTE.encode()).hexdigest(),'approval_required':True}
 if not a.execute:print(json.dumps(scope,indent=2));return
 assert a.approval_reference and a.output,'explicit reviewed approval reference and private output required'
 output=a.output.resolve();assert output.is_relative_to(ROOT/'.local/rsg02') and not output.exists()
 # Importing the SSH client cannot contact the host. No auto-accept of host keys.
 import paramiko
 client=paramiko.SSHClient();client.load_host_keys(str(ROOT/'.local/deploy-keys/known_hosts'));client.set_missing_host_key_policy(paramiko.RejectPolicy())
 try:
  client.connect(state['host'],username=state['user'],key_filename=state['private_key'],look_for_keys=False,allow_agent=False,timeout=12,auth_timeout=12,banner_timeout=12)
  stdin,stdout,stderr=client.exec_command("python3 - <<'RSG02_INVENTORY'\n"+REMOTE+"\nRSG02_INVENTORY",timeout=180)
  body=stdout.read(500000);code=stdout.channel.recv_exit_status();assert code==0,'remote inventory failed; no state changed'
  result=json.loads(body);result.update(approval_reference=a.approval_reference,scope=scope)
  output.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
  print(json.dumps({'status':'PASS_READ_ONLY_INVENTORY','output':str(output.relative_to(ROOT)),'provider_requests':0,'deployed':False}))
 finally:client.close()
if __name__=='__main__':main()
