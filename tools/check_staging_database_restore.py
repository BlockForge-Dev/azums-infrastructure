"""Run on the staging VPS: restore a small backup into a task-owned, networkless
PostgreSQL container; compare retained records and remove only that container.
No application workers or provider requests run. This is not full service DR.
"""
from pathlib import Path
from datetime import datetime,timezone
import subprocess,json,hashlib,uuid,time,secrets
home=Path('/opt/azums/staging');record=json.loads((home/'application-release.json').read_text());release=Path(record['path'])
backup=home/'backups'/(record['release']+'-before-full-workflow.dump')
assert str(record['scope']).startswith('STAGING_')
assert backup.resolve().is_relative_to((home/'backups').resolve())
assert backup.stat().st_size<64*1024*1024,'This bounded drill requires a small staging backup'
assert backup.is_file() and not backup.is_symlink() and hashlib.sha256(backup.read_bytes()).hexdigest()==record['backup_sha256']
source=json.loads(subprocess.check_output(['docker','inspect','azums-staging-postgres-1'],text=True))[0]
image=source['Config']['Image'];assert image.startswith('postgres:17@sha256:')
name='azums-wallet-restore-qa-'+uuid.uuid4().hex[:10]
folder=home/'provider-probes'/name;folder.mkdir(mode=0o700);password=folder/'password';password.write_text(secrets.token_hex(32));password.chmod(0o600)
container=None;stage='start'
def sql(container,user,database,q):return subprocess.check_output(['docker','exec',container,'psql','-U',user,'-d',database,'-At','-v','ON_ERROR_STOP=1','-c',q],text=True).strip()
tables=['commercial_checkouts','commercial_payment_receipts','commercial_access_grants','commercial_subscriptions','commercial_subscription_dispatches','commercial_unaccepted_subscription_closures','commercial_subscription_invoices','customer_wallets','payouts','payment_orders','native_wallet_accounts','native_wallet_enrollments','turnkey_oneoff_creations','turnkey_oneoff_resolutions','iam_staff_access']
def snapshot(target,user,database):
 result={}
 for table in tables:
  expression="to_jsonb(t)-'next_verify_at'-'updated_at'" if table=='commercial_checkouts' else 'to_jsonb(t)'
  result[table]=sql(target,user,database,"SELECT md5(coalesce(jsonb_agg("+expression+" ORDER BY "+expression+"::text)::text,'[]')) FROM "+table+' t')
 return result
try:
 before=snapshot('azums-staging-postgres-1','azums_staging','azums_staging')
 container=subprocess.check_output(['docker','run','--detach','--pull','never','--name',name,'--label','azums.wallet_restore_qa=true','--network','none','--memory','384m','--cpus','0.5','--pids-limit','128','--tmpfs','/var/lib/postgresql/data:size=268435456,mode=0700','--mount','type=bind,source='+str(password)+',target=/run/secrets/password,readonly','-e','POSTGRES_USER=azums_restore_qa','-e','POSTGRES_DB=azums_restore_qa','-e','POSTGRES_PASSWORD_FILE=/run/secrets/password',image],text=True).strip()
 assert len(container)==64
 inspection=json.loads(subprocess.check_output(['docker','inspect',container],text=True))[0]
 assert inspection['Id']==container and inspection['Config']['Labels']['azums.wallet_restore_qa']=='true' and inspection['HostConfig']['NetworkMode']=='none'
 for _ in range(80):
  if subprocess.run(['docker','exec',container,'pg_isready','-h','127.0.0.1','-U','azums_restore_qa','-d','azums_restore_qa'],capture_output=True).returncode==0:break
  time.sleep(.25)
 else:raise RuntimeError('isolated restore database unavailable')
 stage='restore'
 with backup.open('rb') as f:
  r=subprocess.run(['docker','exec','-i',container,'pg_restore','--exit-on-error','--single-transaction','--no-owner','--no-acl','-U','azums_restore_qa','-d','azums_restore_qa'],stdin=f,capture_output=True)
 if r.returncode:
  err=folder/'restore-error-private.txt';err.write_bytes(r.stderr);err.chmod(0o600)
  message=r.stderr.decode('utf-8',errors='replace')
  known={'existing_public_schema':'schema \"public\" already exists' in message,'missing_database_role':'role ' in message and 'does not exist' in message,'memory_or_disk':'No space left' in message or 'out of memory' in message,'permission_denied':'permission denied' in message,'unsupported_version':'unsupported version' in message}
  print(json.dumps({'restore_failed':True,'error_categories':known,'private_diagnostic_retained':True}))
 assert r.returncode==0,'database restore failed'
 stage='verify'
 restored=snapshot(container,'azums_restore_qa','azums_restore_qa')
 assert restored==before and snapshot('azums-staging-postgres-1','azums_staging','azums_staging')==before
 assert sql(container,'azums_restore_qa','azums_restore_qa','SELECT environment FROM azums_environment')=='staging'
 live_migrations=sql('azums-staging-postgres-1','azums_staging','azums_staging',"SELECT jsonb_object_agg(version,encode(checksum,'hex')) FROM _sqlx_migrations")
 restored_migrations=sql(container,'azums_restore_qa','azums_restore_qa',"SELECT jsonb_object_agg(version,encode(checksum,'hex')) FROM _sqlx_migrations")
 assert json.loads(live_migrations)==json.loads(restored_migrations) and len(json.loads(live_migrations))==40
 report={'status':'PASS','scope':'ISOLATED_STAGING_DATABASE_BACKUP_RESTORE','source_release':record['release'],'source_commit':record['source_commit'],'backup_sha256':record['backup_sha256'],'actual_pg_restore_completed':True,'permanent_server_tcp_readiness_checked':True,'financial_and_staff_data_fingerprints_match':True,'verification_scheduler_timestamps_excluded':True,'restored_migration_checksums_match':True,'restored_migration_count':40,'network':'none','published_ports':0,'application_workers_started':False,'provider_requests':0,'live_data_changed':False,'database_server_roles_and_acl_restored':False,'full_service_disaster_recovery_proven':False,'customer_private_keys_recovered':False,'recorded_at':datetime.now(timezone.utc).isoformat()}
finally:
 if container:
  check=json.loads(subprocess.check_output(['docker','inspect',container],text=True))[0]
  assert check['Id']==container and check['Name']=='/'+name and check['Config']['Labels']['azums.wallet_restore_qa']=='true'
  subprocess.run(['docker','rm','--force',container],stdout=subprocess.DEVNULL,check=True)
 assert password.resolve().parent==folder.resolve() and not password.is_symlink();password.unlink()
if stage=='verify':
 report['temporary_restore_container_removed']=True;(folder/'sanitized-result.json').write_text(json.dumps(report,indent=2));print(json.dumps(report,indent=2))
