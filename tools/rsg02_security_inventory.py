"""Approved read-only staging review; default mode prints scope without connecting."""
import argparse
import datetime
import hashlib
import http.client
import json
import os
from pathlib import Path
import ssl
import subprocess
import urllib.parse

ROOT = Path(__file__).resolve().parents[1]
REMOTE = r'''
import datetime,hashlib,json,os,pathlib,re,stat,subprocess
def run(args):
 try:
  p=subprocess.run(args,capture_output=True,text=True,timeout=12)
  if len(p.stdout)>120000:return {'exit_code':125,'status':'OUTPUT_BOUND_EXCEEDED'}
  return {'exit_code':p.returncode,'stdout':p.stdout}
 except FileNotFoundError:return {'exit_code':127,'status':'COMMAND_NOT_AVAILABLE'}
 except subprocess.TimeoutExpired:return {'exit_code':124,'status':'READ_TIMEOUT'}
def data(args):
 r=run(args)
 if r.get('exit_code')!=0:return None
 try:return json.loads(r['stdout'])
 except (ValueError,KeyError):return None
def safe(value,pattern=r'[A-Za-z0-9_.:/-]{1,128}'):
 return value if isinstance(value,str) and re.fullmatch(pattern,value) else None
def read(path,limit=65536):
 with open(path,'rb') as f:b=f.read(limit+1)
 if len(b)>limit:raise ValueError('BOUND')
 return b
def metadata(path):
 s=os.stat(path)
 return {'mode':oct(stat.S_IMODE(s.st_mode)),'uid':s.st_uid,'gid':s.st_gid,'bytes':s.st_size,'modified_epoch':s.st_mtime}
out={'operation':'RSG02-STAGING-SECURITY-READONLY-20261122','observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'provider_requests':0,'remote_mutations':False}
ssh=run(['/usr/sbin/sshd','-T'])
allow={'permitrootlogin','passwordauthentication','kbdinteractiveauthentication','pubkeyauthentication','authenticationmethods','permitemptypasswords','allowusers','allowgroups','denyusers','denygroups','maxauthtries','maxsessions','logingracetime'}
out['ssh']={'exit_code':ssh['exit_code'],'settings':{k:v for line in ssh.get('stdout','').splitlines() if ' ' in line for k,v in [line.split(' ',1)] if k in allow},'match_context_tested':False}
out['ufw']=run(['ufw','status','verbose'])
nft=data(['nft','-j','list','ruleset'])
def drop_comments(v):
 if isinstance(v,dict):return {k:drop_comments(x) for k,x in v.items() if k!='comment'}
 if isinstance(v,list):return [drop_comments(x) for x in v]
 return v
if nft is not None:out['packet_filter']={'backend':'nft','configuration':drop_comments(nft)}
else:
 fallback=run(['iptables-save'])
 out['packet_filter']={'backend':'iptables','exit_code':fallback['exit_code'],'rules':[re.sub(r'--comment\s+(?:"[^"]*"|\S+)','--comment REDACTED',s) for s in fallback.get('stdout','').splitlines() if not s.startswith('#')]}
names=run(['docker','ps','--filter','label=com.docker.compose.project=azums-staging','--format','{{.Names}}'])
containers=[];raws=[];settings={}
bindings={'AZUMS_ALCHEMY_SETTINGS_FILE':'alchemy','AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE':'turnkey_platform','AZUMS_ANCHAIN_SETTINGS_FILE':'anchain','AZUMS_PAYSTACK_TEST_SETTINGS_FILE':'paystack_test','AZUMS_PAYSTACK_SECRET_KEY_FILE':'paystack_api_key','AZUMS_PLAN_CATALOG_FILE':'paystack_catalog'}
for name in names.get('stdout','').splitlines():
 inspected=data(['docker','inspect',name])
 if not inspected:containers.append({'name':name,'status':'INSPECT_FAILED'});continue
 c=inspected[0];raws.append(c);h=c['HostConfig'];env=dict(x.split('=',1) for x in c['Config'].get('Env',[]) if '=' in x)
 item={'name':name,'image_id':c['Image'],'image_reference':c['Config']['Image'],'user':c['Config'].get('User'),'read_only':h.get('ReadonlyRootfs'),'cpu_nanos':h.get('NanoCpus'),'memory_limit':h.get('Memory'),'pids_limit':h.get('PidsLimit'),'privileged':h.get('Privileged'),'cap_add':h.get('CapAdd'),'cap_drop':h.get('CapDrop'),'security_options':h.get('SecurityOpt'),'network_mode':h.get('NetworkMode'),'networks':sorted(c['NetworkSettings'].get('Networks',{})),'ports':c['NetworkSettings']['Ports'],'restart':h.get('RestartPolicy'),'logging':h.get('LogConfig'),'mounts':[{'destination':m['Destination'],'writable':m['RW'],'type':m['Type']} for m in c['Mounts']]}
 flag_names={'AZUMS_ENV','AZUMS_FAULTS_ENABLED','AZUMS_LAB_ENABLED','AZUMS_SIGNER_FIXTURE_ENABLED','AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_PAYSTACK_ENABLED','AZUMS_PAYSTACK_TEST_TRANSPORT_ONLY','AZUMS_PAYSTACK_RECURRING_READY'}
 item['logging']={'driver':h.get('LogConfig',{}).get('Type'),'bounded_options':{k:v for k,v in h.get('LogConfig',{}).get('Config',{}).items() if k in ('max-size','max-file','mode','max-buffer-size')}}
 item['flags']={k:env[k] for k in flag_names if k in env and safe(env[k])}
 for variable,provider in bindings.items():
  dest=env.get(variable)
  mount=next((m for m in c['Mounts'] if m['Destination']==dest and m['Type']=='bind'),None)
  if not mount:continue
  identity=(provider,mount['Source'])
  if identity in settings:settings[identity]['consumers'].append(name);continue
  record={'provider_kind':provider,'consumers':[name],'mounted_read_only':not mount['RW'],'destination':dest}
  settings[identity]=record
  try:
   record['file_metadata']=metadata(mount['Source']);raw=read(mount['Source'],65536)
   if provider=='paystack_api_key':
    value=raw.decode().strip();record.update(key_present=bool(value),test_prefix=value.startswith('sk_test_'),live_prefix=value.startswith('sk_live_'));continue
   d=json.loads(raw)
   if not isinstance(d,dict):raise ValueError('OBJECT_REQUIRED')
   if provider=='alchemy':
    record.update(key_present=bool(d.get('api_key')),application_is_staging=d.get('application')=='Azums Staging',networks=[x for x in d.get('networks',[]) if x in ('solana_devnet','base_sepolia')],unrecognized_network_present=any(x not in ('solana_devnet','base_sepolia') for x in d.get('networks',[])),capture_timestamp_present=bool(d.get('captured_at')))
   elif provider=='turnkey_platform':
    record.update(role=safe(d.get('role')),organization_id=safe(d.get('organization_id'),r'[0-9a-fA-F-]{36}'),public_key_present=bool(d.get('public_key')),private_credential_present=bool(d.get('private_key_pkcs8')),provider_permission_verified=False)
   elif provider=='anchain':record.update(declared_provider=safe(d.get('provider')),environment=safe(d.get('environment')),key_present=bool(d.get('api_key')),screening_coverage_verified=False)
   elif provider=='paystack_test':
    value=d.get('secret_key','');record.update(mode=safe(d.get('mode')),key_present=bool(value),test_prefix=isinstance(value,str) and value.startswith('sk_test_'),live_prefix=isinstance(value,str) and value.startswith('sk_live_'),webhook_signing_secret_present=bool(d.get('webhook_signing_secret')))
   elif provider=='paystack_catalog':
    plans=d.get('plans',[]);record.update(version=safe(d.get('version')),approved=d.get('approved') if isinstance(d.get('approved'),bool) else None,plan_count=len(plans),currencies=sorted(set(safe(v.get('currency')) or 'UNRECOGNIZED' for v in plans)),intervals=sorted(set(safe(v.get('interval')) or 'UNRECOGNIZED' for v in plans)),renewal_modes=sorted(set(safe(v.get('renewal')) or 'UNRECOGNIZED' for v in plans)),provider_plan_bindings=sum(bool(v.get('provider_plan_code')) for v in plans),settlement_reference_present=isinstance(d.get('settlement_reference'),dict))
   record['status']='METADATA_READ'
  except Exception as e:record['status']='READ_FAILED_'+type(e).__name__
 containers.append(item)
 if c['Config'].get('Labels',{}).get('com.docker.compose.service')=='postgres':
  user=env.get('POSTGRES_USER','');db=env.get('POSTGRES_DB','')
  if safe(user,r'[A-Za-z0-9_]{1,63}') and safe(db,r'[A-Za-z0-9_]{1,63}'):
   sql="""BEGIN READ ONLY;
SELECT json_build_object('current_role',current_user,'database',current_database(),'database_owner',pg_get_userbyid(datdba),'connection_limit',datconnlimit) FROM pg_database WHERE datname=current_database();
SELECT json_agg(json_build_object('role',rolname,'superuser',rolsuper,'create_role',rolcreaterole,'create_database',rolcreatedb,'bypass_rls',rolbypassrls,'replication',rolreplication,'can_login',rolcanlogin,'connection_limit',rolconnlimit)) FROM pg_roles WHERE rolname=current_user OR rolname IN (SELECT usename FROM pg_stat_activity WHERE datid=(SELECT oid FROM pg_database WHERE datname=current_database()));
SELECT json_agg(x) FROM (SELECT usename,backend_type,count(*) FROM pg_stat_activity WHERE datid=(SELECT oid FROM pg_database WHERE datname=current_database()) GROUP BY usename,backend_type) x;
SELECT json_agg(x) FROM (SELECT nspname,pg_get_userbyid(nspowner) AS owner FROM pg_namespace WHERE nspname='public') x;
SELECT json_build_object('public_tables',count(*),'rls_enabled',count(*) FILTER (WHERE relrowsecurity),'rls_forced',count(*) FILTER (WHERE relforcerowsecurity)) FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='r';
SELECT json_agg(x) FROM (SELECT contype,count(*) FROM pg_constraint c JOIN pg_namespace n ON n.oid=c.connamespace WHERE n.nspname='public' GROUP BY contype) x;
SELECT json_build_object('noninternal_triggers',count(*),'disabled_noninternal_triggers',count(*) FILTER (WHERE tgenabled='D')) FROM pg_trigger t JOIN pg_class c ON c.oid=t.tgrelid JOIN pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND NOT t.tgisinternal;
COMMIT;"""
   out['database_metadata']=run(['docker','exec',name,'psql','-X','-At','-v','ON_ERROR_STOP=1','-U',user,'-d',db,'-c',sql])
out['staging_containers']=containers;out['provider_metadata']=list(settings.values())
ps=run(['docker','ps','--format','{{.Names}}|{{.Image}}'])
out['gateway']=[]
for line in ps.get('stdout','').splitlines():
 name,_,image=line.partition('|')
 if not (image.startswith('caddy:') or '/caddy:' in image):continue
 c=data(['docker','inspect',name]);c=c[0] if c else {}
 m=next((m for m in c.get('Mounts',[]) if m['Destination']=='/etc/caddy/Caddyfile' and m['Type']=='bind'),None)
 if not m:out['gateway'].append({'name':name,'status':'EXACT_CADDYFILE_BIND_NOT_FOUND'});continue
 try:
  raw=read(m['Source']);text=raw.decode();active='\n'.join(s.split('#',1)[0] for s in text.splitlines())
  paths=sorted(set(re.findall(r'(?<!\w)/(?:v1|internal|admin|operator|diagnostics|health|jobs|legacy)[A-Za-z0-9_/*.-]*',active)))
  out['gateway'].append({'name':name,'image':c.get('Config',{}).get('Image'),'mounted_config_sha256':hashlib.sha256(raw).hexdigest(),'mount_read_only':not m['RW'],'file_metadata':metadata(m['Source']),'staging_host_present':'staging.getazums.com' in active,'production_also_routed':'app.getazums.com' in active or 'getazums.com,' in active,'admin_api_off':bool(re.search(r'\badmin\s+off\b',active)),'trusted_proxies_configured':'trusted_proxies ' in active,'trusted_proxies_strict':'trusted_proxies_strict' in active,'client_ip_cloudflare':'client_ip_headers CF-Connecting-IP' in active,'authentication_directives_present':{word:bool(re.search(r'\b'+word+r'\b',active)) for word in ['basic_auth','basicauth','forward_auth','authenticate','authorize','tls_client_auth']},'internal_path_mentioned':any(p.startswith('/internal') or p.startswith('/v1/internal') for p in paths),'administrative_path_patterns':paths,'reverse_proxy_targets':sorted(set(re.findall(r'\breverse_proxy\s+([A-Za-z0-9_.{}:-]+)',active))),'runtime_config_equivalence_verified':False})
 except Exception as e:out['gateway'].append({'name':name,'status':'READ_FAILED_'+type(e).__name__})
# Inspect bounded known configuration directories; never read backup contents.
backup=[]
def backup_config(path):
 try:
  raw=read(path);text=raw.decode();lower=text.lower()
  if not ('azums' in lower and re.search(r'backup|pg_dump|snapshot',lower)):return
  backup.append({'path':str(path),'file_metadata':metadata(path),'sha256':hashlib.sha256(raw).hexdigest(),'encryption_tool_mentioned':bool(re.search(r'\b(age|gpg|openssl|restic|borg)\b',lower)),'postgres_dump_mentioned':'pg_dump' in lower,'offhost_tool_mentioned':bool(re.search(r'\b(rclone|rsync|scp|s3|restic|borg)\b',lower)),'command_values_returned':False})
 except (OSError,ValueError,UnicodeError):pass
for base in ['/etc/systemd/system','/etc/cron.d']:
 try:
  paths=list(pathlib.Path(base).iterdir())[:300]
  for path in paths:
   if path.is_file() and (base.endswith('cron.d') or re.search(r'azums.*(backup|snapshot)|(backup|snapshot).*azums',path.name,re.I)):backup_config(path)
 except OSError:pass
backup_config(pathlib.Path('/etc/crontab'))
out['backup_config_metadata']=backup
out['backup_timers']=run(['systemctl','list-timers','--all','--no-pager','--plain'])
out['named_backup_directories']=[]
for base in ['/opt/azums/backups','/opt/azums/real/backups','/opt/azums-staging/backups','/var/backups/azums']:
 path=pathlib.Path(base);item={'path':base,'exists':path.is_dir()}
 if path.is_dir():
  item['files']=[{'name':p.name,**metadata(p)} for p in list(path.iterdir())[:100] if p.is_file()]
 out['named_backup_directories'].append(item)
out['limitations']=['No provider permission, connectivity, quota or screening request performed.','SSH Match context and external Hostinger/Cloudflare settings not queried.','Gateway findings describe the mounted file, not in-memory configuration attestation.','No customer rows, database URL credentials, private customer keys or backup contents read.','Backup scan is restricted to documented directories, not an exhaustive filesystem search.','Static configuration alone does not prove enforcement.']
print(json.dumps(out))
'''


def head(path):
    connection = http.client.HTTPSConnection('staging.getazums.com', timeout=10, context=ssl.create_default_context())
    try:
        connection.request('HEAD', path, headers={'User-Agent': 'Azums-RSG02-readonly-security-review/1', 'Connection': 'close'})
        response = connection.getresponse()
        location = response.getheader('Location')
        redirect = urllib.parse.urlsplit(location) if location else None
        return {'method': 'HEAD', 'host': 'staging.getazums.com', 'path': path, 'status': response.status, 'redirect_scheme': redirect.scheme if redirect else None, 'redirect_host': redirect.hostname if redirect else None, 'redirect_followed': False, 'credentials_sent': False, 'cookie_values_retained': False, 'tls_verified': True}
    except Exception as error:
        return {'method': 'HEAD', 'host': 'staging.getazums.com', 'path': path, 'status': 'FAILED_' + type(error).__name__, 'retried': False}
    finally:
        connection.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--execute', action='store_true')
    parser.add_argument('--approval-reference')
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    scope = {'operation': 'one pinned read-only SSH configuration review plus exactly two anonymous HEAD requests', 'remote_script_sha256': hashlib.sha256(REMOTE.encode()).hexdigest(), 'provider_requests': 0, 'expected_incremental_cost': '0 beyond existing hosting', 'remote_mutations': False}
    if not args.execute:
        print(json.dumps(scope, indent=2))
        return
    assert args.approval_reference and args.output
    output = args.output.resolve()
    assert output.is_relative_to(ROOT / '.local/rsg02') and not output.exists()
    state = json.loads((ROOT / '.local/launch/ssh-state.json').read_text())
    # Identity is bound to the preceding approved inventory, not a freely chosen target.
    prior = json.loads((output.parent / 'host-inventory.json').read_text())
    assert state['host'] == prior['scope']['destination'] and state['user'] == prior['scope']['account']
    client = Path(os.environ['SYSTEMROOT']) / 'System32/OpenSSH/ssh.exe'
    command = [str(client), '-F', 'NUL', '-T', '-o', 'BatchMode=yes', '-o', 'StrictHostKeyChecking=yes', '-o', 'UserKnownHostsFile=' + str(ROOT / '.local/deploy-keys/known_hosts'), '-o', 'GlobalKnownHostsFile=NUL', '-o', 'UpdateHostKeys=no', '-o', 'IdentitiesOnly=yes', '-o', 'IdentityAgent=none', '-o', 'ForwardAgent=no', '-o', 'ClearAllForwardings=yes', '-o', 'ConnectionAttempts=1', '-o', 'ConnectTimeout=12', '-o', 'ServerAliveInterval=15', '-o', 'ServerAliveCountMax=2', '-i', state['private_key'], state['user'] + '@' + state['host'], 'python3 -']
    started = datetime.datetime.now(datetime.timezone.utc).isoformat()
    try:
        process = subprocess.run(command, input=REMOTE.encode(), capture_output=True, timeout=180)
    except subprocess.TimeoutExpired:
        output.with_suffix('.failure.json').write_text(json.dumps({'status': 'SSH_TIMEOUT_NO_RETRY', 'scope': scope, 'approval_reference': args.approval_reference}) + '\n')
        raise SystemExit('SSH timed out; do not automatically retry the session')
    assert process.returncode == 0, 'Read-only SSH failed; do not retry without review; no stderr emitted'
    assert len(process.stdout) <= 500000, 'Read-only output exceeded bound'
    observed = json.loads(process.stdout)
    observed.update(scope=scope, approval_reference=args.approval_reference, started_utc=started, ssh_sessions=1, operator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
    # Persist SSH evidence before the two approved requests, without retrying any request.
    output.write_text(json.dumps(observed, indent=2) + '\n', encoding='utf-8')
    observed['anonymous_https'] = [head('/internal'), head('/v1/internal/overview')]
    observed['completed_utc'] = datetime.datetime.now(datetime.timezone.utc).isoformat()
    output.write_text(json.dumps(observed, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({'status': 'READ_ONLY_REVIEW_CAPTURED', 'output': str(output.relative_to(ROOT)), 'ssh_sessions': 1, 'https_requests': len(observed['anonymous_https']), 'provider_requests': 0, 'host_changes': False}))


if __name__ == '__main__':
    main()
