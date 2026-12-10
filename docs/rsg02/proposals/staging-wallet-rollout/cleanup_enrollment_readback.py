"""Approved failure cleanup plus same-candidate authoritative readback; no retry."""
import datetime,hashlib,json,pathlib,shlex,subprocess,sys
import fit_customer_browser as fit
from recovery_install import LOADER
f=fit.approved.f;ROOT=fit.ROOT;BASE=fit.BASE;HERE=fit.HERE
def main():
    fit.verify();run=fit.approved.FOLDER
    original=json.loads((run/'open-result.json').read_text());assert original['status']=='FAILED_OR_UNCERTAIN_NO_RETRY'
    execution=json.loads((run/'execution.json').read_text());assert datetime.datetime.now(datetime.timezone.utc)<datetime.datetime.fromisoformat(execution['deadline_utc'])
    remote=(HERE/'enrollment_spec.py').read_text()+'\n'+(HERE/'enrollment_remote.py').read_text();compile(remote,'frozen_approved_cleanup','exec')
    foundation=json.loads((BASE/'foundation-continuation-current.json').read_text())
    header={'action':'close','candidate_id':fit.approved.spec.CANDIDATE,'continuation_id':fit.approved.spec.CONTINUATION,'founder_approval_sha256':json.loads(fit.approved.AUTH.read_text())['request_sha256'],'foundation_operation':foundation['operation']}
    # Run the exact approved closure and preserve its result. The extra queries
    # inspect only the same failed candidate and role metadata. Log filtering
    # returns fixed error classes and SQL identifiers, never statements/values.
    wrapper='''import contextlib,io,json,subprocess,sys,re
captured=io.StringIO();code=0
with contextlib.redirect_stdout(captured):
 try:exec(compile(bytes.fromhex(REMOTE_HEX),'frozen_approved_cleanup','exec'),{})
 except SystemExit as result:code=result.code or 0
close=json.loads(captured.getvalue());assert code==0 and close['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
def read(q):
 p=subprocess.run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000 -c lock_timeout=2000','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',q],capture_output=True,timeout=15)
 assert p.returncode==0
 return json.loads(p.stdout)
state=read("SELECT json_build_object('continuation',(SELECT json_build_object('id',id,'candidate_id',candidate_id,'expires_epoch',expires_epoch,'proof_kind',proof_kind) FROM turnkey_continuation_approvals WHERE id='9b09c17c-2917-4a42-9f94-0e66b80e374a'),'new_candidate_guard_count',(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'),'new_candidate_enrollment_count',(SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'),'original',(SELECT json_build_object('state',state,'reservations',dispatch_attempts,'closed',closed_at IS NOT NULL) FROM turnkey_oneoff_creations WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17'),'role_insert_allowed',has_table_privilege('azums_staging_wallet_operator','public.turnkey_continuation_approvals','INSERT')); ")
logs=subprocess.run(['docker','logs','--since','2026-11-23T01:08:00Z','--tail','1000','azums-staging-postgres-1'],capture_output=True,timeout=15)
raw=(logs.stdout+logs.stderr)[:1048576].decode(errors='replace')
classes=sorted(set(re.findall(r'permission denied for (?:table|function|relation) [a-z_][a-z0-9_]*',raw)))
for message in ['fresh conclusive original reconciliation and exact reviewed continuation required','original disposition review is not continuation consent','violates check constraint','duplicate key value violates unique constraint']:
 if message in raw:classes.append(message)
print(json.dumps({'status':'PASS_APPROVED_FAILURE_CLEANUP_AND_SAME_CANDIDATE_READBACK','cleanup':close,'readback':state,'postgres_error_classes':classes,'raw_logs_returned':False,'provider_requests':0,'new_creation_authorized':False}))
'''.replace('REMOTE_HEX',repr(remote.encode().hex()))
    compile(wrapper,'approved_cleanup_and_safe_readback','exec')
    f.controller.save(run/'close-dispatch.json',{'status':'APPROVED_CLEANUP_ONCE_WITH_SAME_CANDIDATE_READBACK','parent_approval_reference':execution['approval_reference'],'ssh_session_number':2,'provider_requests':0,'remote_sha256':hashlib.sha256(wrapper.encode()).hexdigest(),'no_retry_of_open_or_provider_reads':True})
    report={'status':'CLEANUP_OR_READBACK_UNCERTAIN_NO_RETRY','provider_requests':0}
    try:
        payload=wrapper.encode().hex().encode()+b'\n'+json.dumps(header).encode()+b'\n'
        p=subprocess.run(f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=payload,capture_output=True,timeout=180)
        report.update(exit_code=p.returncode,stderr_sha256=hashlib.sha256(p.stderr).hexdigest(),stdout_sha256=hashlib.sha256(p.stdout).hexdigest());assert len(p.stdout)<100000
        report['result']=json.loads(p.stdout)
        if p.returncode==0:report['status']=report['result']['status']
        print(json.dumps(report),flush=True)
    finally:f.controller.save(run/'close-result.json',report)
if __name__=='__main__':main()
