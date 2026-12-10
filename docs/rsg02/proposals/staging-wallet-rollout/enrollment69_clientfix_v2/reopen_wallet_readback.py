"""One read-only staging check for the user's explicit request to reopen setup."""
import argparse,datetime,hashlib,json,shlex,subprocess,uuid
import enrollment_clientfix_run as r
from recovery_install import LOADER

REMOTE=r'''
import json,subprocess
def run(args):
 p=subprocess.run(args,capture_output=True,timeout=20)
 if p.returncode:raise RuntimeError('bounded metadata read failed; raw output withheld')
 return p.stdout
api=json.loads(run(['docker','inspect','azums-staging-api-1']))[0]
assert api['Config']['Labels']['com.docker.compose.project']=='azums-staging'
query="""SELECT json_build_object(
 'schema',(SELECT count(*) FROM _sqlx_migrations WHERE success),
 'server_epoch',floor(extract(epoch FROM clock_timestamp()))::bigint,
 'enrollments',(SELECT coalesce(json_agg(json_build_object(
   'id',id,'state',state,'created_by',created_by,'organization_id',organization_id,
   'expires_at',expires_at,'unexpired',expires_at>clock_timestamp(),
   'credential_present',credential_id IS NOT NULL,'attestation_present',attestation_cipher IS NOT NULL,
   'dispatch_attempts',dispatch_attempts,'provider_child_present',provider_suborganization IS NOT NULL,
   'manual_attempt_id',manual_attempt_id,'manual_parent',manual_parent)),'[]'::json)
   FROM native_wallet_enrollments WHERE manual_attempt_id='17ef648e-f797-4556-b96f-25e988862b78'),
 'creation_guards',(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='17ef648e-f797-4556-b96f-25e988862b78'),
 'wallets',(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'),
 'continuation',(SELECT json_build_object('id',id,'candidate_id',candidate_id,'issued_epoch',issued_epoch,
   'expires_epoch',expires_epoch,'unexpired',expires_epoch>floor(extract(epoch FROM clock_timestamp())))
   FROM turnkey_continuation_approvals WHERE id='966e19b6-b420-4176-8bb7-eec2c8409635'));
"""
value=json.loads(run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000',
 'azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',query]))
print(json.dumps({'metadata':value,'api_running':api['State']['Running'],'api_image':api['Image'],
 'scope_mounted':any('manual-wallet-scope' in x['Destination'] for x in api['Mounts']),
 'provider_queries':0,'database_writes':0}),flush=True)
'''

def main(execute=False):
    if not execute:print(json.dumps({'status':'INERT'}));return
    compile(REMOTE,'read_only_wallet_resume_metadata','exec')
    r.verify();folder=r.BASE/('reopen-readback-'+uuid.uuid4().hex[:10]);folder.mkdir();r.rollout.gate.approved.f.backup.protect_private(folder)
    r.save(folder/'dispatch.json',{'request':'reopen it then','scope':'one pinned SSH / 90 seconds / SELECT metadata only','provider_queries':0,'database_writes':0})
    result={'status':'FAILED_OR_UNCERTAIN_READBACK','provider_queries':0}
    try:
        p=subprocess.run(r.rollout.gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=REMOTE.encode().hex().encode()+b'\n',capture_output=True,timeout=90)
        result.update(exit_code=p.returncode,stderr_sha256=hashlib.sha256(p.stderr).hexdigest())
        if p.returncode==0:result['result']=json.loads(p.stdout);result['status']='PASS_READONLY_REOPEN_BASELINE'
    finally:r.save(folder/'result.json',result);print(json.dumps({**result,'folder':str(folder)}),flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--execute',action='store_true');main(p.parse_args().execute)
