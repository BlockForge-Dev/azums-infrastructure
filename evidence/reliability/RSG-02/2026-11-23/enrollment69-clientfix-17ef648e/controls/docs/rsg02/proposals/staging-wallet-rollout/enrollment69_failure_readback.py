"""One bounded reconciliation inside the approved enrollment SSH allowance."""
import argparse,hashlib,json,shlex,subprocess
import enrollment69_run as runner
from recovery_install import LOADER

REMOTE=r'''
import json,os,pathlib,stat,subprocess
root=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
candidate='9402a069-8dda-4b91-991a-a3f910ab6ee0';folder=root/('enrollment_'+candidate)
image='sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337'
def run(args):
 p=subprocess.run(args,capture_output=True,timeout=30)
 if p.returncode:raise RuntimeError('bounded reconciliation read failed; raw output withheld')
 return p.stdout
def inspect(service):
 v=json.loads(run(['docker','inspect','azums-staging-'+service+'-1']))[0]
 assert v['Config']['Labels']['com.docker.compose.project']=='azums-staging'
 assert v['Config']['Labels']['com.docker.compose.service']==service
 return v
def sql(q):
 assert q.startswith('SELECT ')
 return json.loads(run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',q]))
api=inspect('api');pg=inspect('postgres');assert api['Image']==image and api['State']['Running']
assert len(api['Mounts'])==3
assert all(not inspect(s)['State']['Running'] for s in ('payment-worker','native-observer','mailer'))
assert json.loads((folder/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
markers=sorted(p.name for p in folder.glob('*.json'))
assert not any((folder/n).exists() for n in ('replacement_observation_dispatched_once.json','authorization.json','manual-scope.json','opened.json'))
metadata=sql("SELECT json_build_object('schema',(SELECT count(*) FROM _sqlx_migrations WHERE success),'prior_unused',(SELECT turnkey_unused_preparation(a) FROM turnkey_continuation_approvals a WHERE id='9b09c17c-2917-4a42-9f94-0e66b80e374a'),'replacement_rows',(SELECT count(*) FROM turnkey_preparation_abandonments),'candidate_approvals',(SELECT count(*) FROM turnkey_continuation_approvals WHERE candidate_id='9402a069-8dda-4b91-991a-a3f910ab6ee0'),'candidate_enrollments',(SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='9402a069-8dda-4b91-991a-a3f910ab6ee0'),'candidate_guards',(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='9402a069-8dda-4b91-991a-a3f910ab6ee0'),'founder_wallets',(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'));")
assert metadata=={'schema':69,'prior_unused':True,'replacement_rows':0,'candidate_approvals':0,'candidate_enrollments':0,'candidate_guards':0,'founder_wallets':0}
mount=next(m for m in api['Mounts'] if m['Destination']=='/run/secrets/database_url')
file=os.stat(mount['Source'])
q="SELECT json_build_object('current_user',current_user,'session_user',session_user,'schema',(SELECT count(*) FROM _sqlx_migrations WHERE success),'operator_writes',has_table_privilege(current_user,'turnkey_preparation_abandonments','INSERT'));"
script='export PGOPTIONS="-c default_transaction_read_only=on -c statement_timeout=5000"; exec psql "$(cat /run/secrets/database_url)" -XqAt -v ON_ERROR_STOP=1 -c "$1"'
runtime=json.loads(run(['docker','run','--pull=never','--rm','--label','azums.test=rsg02-enrollment69-readback','--network','azums-staging_backend','--user','10001:10001','--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true','--mount','type=bind,source='+mount['Source']+',target=/run/secrets/database_url,readonly',pg['Image'],'sh','-c',script,'runtime-read',q]))
assert runtime=={'current_user':'azums_staging_runtime','session_user':'azums_staging_runtime','schema':69,'operator_writes':False}
print(json.dumps({'status':'PASS_FAILED_PREFLIGHT_RECONCILED_NO_REPLACEMENT_DISPATCH','metadata':metadata,'runtime_client_uid10001':runtime,'credential_file_uid':file.st_uid,'credential_file_mode':oct(stat.S_IMODE(file.st_mode)),'scope_removed':True,'markers':markers,'provider_queries':0,'database_writes':0,'wallets_created':0,'workers_paused':True}),flush=True)
'''

def main(execute=False):
    if not execute:print(json.dumps({'status':'INERT','provider_queries':0}));return
    a,b=runner.verify();old=json.loads((runner.RUN/'open-result.json').read_text())
    assert old['remote_observation']['cleanup']['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    runner.reserve('failure-readback',a)
    result={'status':'FAIL_OR_UNCERTAIN_NO_RETRY','provider_queries':0}
    try:
        p=subprocess.run(runner.rollout.gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=REMOTE.encode().hex().encode()+b'\n',capture_output=True,timeout=180)
        result.update(exit_code=p.returncode,stderr_sha256=hashlib.sha256(p.stderr).hexdigest())
        if p.returncode==0:result['result']=json.loads(p.stdout);result['status']=result['result']['status']
    finally:runner.save(runner.RUN/'failure-readback-result.json',result);print(json.dumps(result),flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--execute',action='store_true');main(p.parse_args().execute)
