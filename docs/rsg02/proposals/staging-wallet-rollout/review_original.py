"""Single approved original-case observation and conditional append; inert default."""
import argparse,datetime,hashlib,json,pathlib,shlex,subprocess,sys
import foundation_execute as f
from recovery_install import LOADER
ROOT=f.ROOT;BASE=f.BASE;HERE=f.HERE
AUTH=ROOT/'docs/rsg02/original-case-live-review-authorization.json'
REQUEST=ROOT/'docs/rsg02/ORIGINAL-CASE-LIVE-REVIEW-APPROVAL.md'
INPUTS=ROOT/'docs/rsg02/original-case-live-review-inputs.json'
def verify():
    assert AUTH.is_file(),'Separate provider/read-and-append approval required'
    a=json.loads(AUTH.read_text());assert a['status']=='APPROVED_EXACT_ORIGINAL_CASE_READ_AND_CONDITIONAL_APPEND'
    assert a['request_sha256']==f.sha(REQUEST) and a['inputs_manifest_sha256']==f.sha(INPUTS)
    inputs=json.loads(INPUTS.read_text());assert f.sha(INPUTS) in REQUEST.read_text()
    assert all(f.sha(ROOT/n)==h for n,h in inputs['controls'].items())
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    r=json.loads((BASE/'foundation-continuation-current.json').read_text());folder=ROOT/r['folder']
    assert json.loads((folder/'recovery-result.json').read_text())['status']=='PASS_APPROVED_ONE_SESSION_FOUNDATION_RECOVERY'
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22/staging-foundation-3658a04bb63d-completed'
    assert all(f.sha(packet/n)==h for n,h in json.loads((packet/'index.json').read_text()).items())
    return a,inputs,r
def main(execute=False):
    if not execute:print(json.dumps({'status':'SEPARATE_PROVIDER_AND_APPEND_APPROVAL_REQUIRED','ssh_sessions':0,'provider_requests':0}));return
    a,inputs,r=verify();review=inputs['review_id'];folder=BASE/('original-case-live-review-'+review);folder.mkdir();f.backup.protect_private(folder)
    remote=(HERE/'original_review_remote.py').read_bytes();compile(remote,'approved_original_case_review','exec')
    audit=ROOT/'docs/rsg02/proposals/non-submission-closure-v1/dispatcher-bound-proof.json'
    assert f.sha(audit)=='319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf'
    header={'foundation_operation':r['operation'],'review_id':review,'founder_approval_sha256':a['request_sha256'],'audit_hex':audit.read_bytes().hex()}
    f.controller.save(folder/'dispatch.json',{'status':'DISPATCHING_ONCE_NO_RETRY','approval_reference':a['approval_reference'],'request_sha256':a['request_sha256'],'review_id':review,'maximum_provider_queries':8,'maximum_additional_cost_usd':'0.01','ssh_sessions':1,'provider_deadline_seconds':20,'ssh_deadline_seconds':180,'new_creation_authorized':False,'remote_sha256':hashlib.sha256(remote).hexdigest(),'started_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()})
    value={'status':'FAILED_OR_UNCERTAIN_NO_RETRY','review_id':review,'new_creation_authorized':False}
    try:
        payload=remote.hex().encode()+b'\n'+json.dumps(header).encode()+b'\n'
        p=subprocess.run(f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=payload,capture_output=True,timeout=180)
        value.update(exit_code=p.returncode,stdout_sha256=hashlib.sha256(p.stdout).hexdigest(),stderr_sha256=hashlib.sha256(p.stderr).hexdigest())
        assert len(p.stdout)<100000
        value['result']=json.loads(p.stdout)
        if p.returncode==0:value['status']=value['result']['status']
        print(json.dumps(value),flush=True)
    finally:f.controller.save(folder/'result.json',value)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--execute',action='store_true');main(p.parse_args().execute)
