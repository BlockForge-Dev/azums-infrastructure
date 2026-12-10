"""One read-only failure reconciliation within the existing three-SSH cap."""
import argparse,datetime,hashlib,json,shlex,subprocess
import enrollment_clientfix_run as runner
from recovery_install import LOADER

REMOTE=r'''
import datetime,json,pathlib,subprocess,time
folder=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation/enrollment_17ef648e-f797-4556-b96f-25e988862b78')
assert json.loads((folder/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
assert not any((folder/n).exists() for n in ('authorization.json','manual-scope.json','replacement_observation_dispatched_once.json','opened.json'))
def run(args):
 p=subprocess.run(args,capture_output=True,timeout=15)
 assert p.returncode==0,'bounded metadata read failed'
 return p.stdout
api=json.loads(run(['docker','inspect','azums-staging-api-1']))[0]
assert api['Image']=='sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337' and api['State']['Running'] and len(api['Mounts'])==3
query="SELECT json_build_object('database_epoch',floor(extract(epoch FROM clock_timestamp()))::bigint,'schema',(SELECT count(*) FROM _sqlx_migrations WHERE success),'prior_unused',(SELECT turnkey_unused_preparation(a) FROM turnkey_continuation_approvals a WHERE id='9b09c17c-2917-4a42-9f94-0e66b80e374a'),'replacement_rows',(SELECT count(*) FROM turnkey_preparation_abandonments),'candidate_approvals',(SELECT count(*) FROM turnkey_continuation_approvals WHERE candidate_id='17ef648e-f797-4556-b96f-25e988862b78'),'candidate_enrollments',(SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='17ef648e-f797-4556-b96f-25e988862b78'),'candidate_guards',(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='17ef648e-f797-4556-b96f-25e988862b78'),'founder_wallets',(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'));"
data=json.loads(run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',query]))
assert data['schema']==69 and data['prior_unused'] and all(data[n]==0 for n in ('replacement_rows','candidate_approvals','candidate_enrollments','candidate_guards','founder_wallets'))
markers={p.name:json.loads(p.read_text()) for p in folder.glob('*.json') if p.name in ('baseline_preflight.json','watchdog_preflight.json','watchdog_started_before_scope.json','runtime_readonly_client_preflight.json','browser_preflight.json','closed.json','failure.json')}
print(json.dumps({'status':'PASS_NO_PROVIDER_DISPATCH_OR_ELIGIBILITY_CONSUMPTION','server_epoch':int(time.time()),'metadata':data,'markers':markers,'scope_removed':True,'provider_queries':0,'database_writes':0}),flush=True)
'''

def main(execute=False):
    if not execute:print(json.dumps({'status':'INERT'}));return
    a,b=runner.verify();assert json.loads((runner.RUN/'open-result.json').read_text())['remote_observation']['cleanup']['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    runner.reserve('clock-readback',a)
    started=datetime.datetime.now(datetime.timezone.utc);result={'status':'FAIL_OR_UNCERTAIN_NO_RETRY','provider_queries':0}
    try:
        p=subprocess.run(runner.rollout.gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=REMOTE.encode().hex().encode()+b'\n',capture_output=True,timeout=90)
        result.update(exit_code=p.returncode,local_before_utc=started.isoformat(),local_after_utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),stderr_sha256=hashlib.sha256(p.stderr).hexdigest())
        assert p.returncode==0 and len(p.stdout)<15000
        result['result']=json.loads(p.stdout);result['status']=result['result']['status']
    finally:runner.save(runner.RUN/'clock-readback-result.json',result);print(json.dumps(result),flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--execute',action='store_true');main(p.parse_args().execute)
