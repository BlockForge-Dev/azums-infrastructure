"""Approved customer enrollment only; no arming or provider submission code."""
import argparse,datetime,hashlib,json,pathlib,shlex,subprocess,sys
import foundation_execute as f
import enrollment_spec as spec
from recovery_install import LOADER
ROOT=f.ROOT;BASE=f.BASE;HERE=f.HERE
AUTH=ROOT/'docs/rsg02/wallet-enrollment-preparation-authorization.json'
REQUEST=ROOT/'docs/rsg02/WALLET-ENROLLMENT-PREPARATION-APPROVAL.md'
INPUTS=ROOT/'docs/rsg02/wallet-enrollment-preparation-inputs.json'
FOLDER=BASE/('enrollment-'+spec.CANDIDATE)
BROWSER=BASE/'customer-enrollment-ca25da64'
def verify():
    assert AUTH.is_file(),'New exact customer enrollment preparation approval required'
    a=json.loads(AUTH.read_text());assert a['status']=='APPROVED_EXACT_ENROLLMENT_PREPARATION_ONLY'
    assert f.sha(REQUEST)==a['request_sha256'] and f.sha(INPUTS)==a['inputs_manifest_sha256']
    inputs=json.loads(INPUTS.read_text());assert f.sha(INPUTS) in REQUEST.read_text()
    assert all(f.sha(ROOT/n)==h for n,h in inputs['controls'].items())
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    assert inputs['candidate_id']==spec.CANDIDATE and inputs['continuation_id']==spec.CONTINUATION
    return a,inputs
def readiness():
    value=json.loads((BROWSER/'public-state.json').read_text());clock=datetime.datetime.now(datetime.timezone.utc)
    assert 0<=(clock-datetime.datetime.fromisoformat(value['observed_utc'])).total_seconds()<=30
    assert value['founder_authenticated'] and value['mfa_verified'] and value['workspace_member']
    assert value['owner_id']==spec.OWNER and value['organization_id']==spec.ORG
    foreground=json.loads((BROWSER/'foreground-proof.json').read_text())
    assert 0<=(clock-datetime.datetime.fromisoformat(foreground['observed_utc'])).total_seconds()<=10
    assert foreground['foreground_matches_controlled_chrome'] and foreground['controlled_browser_pid']==value['browser_pid']
def main(action='scope'):
    if action=='scope':print(json.dumps({'status':'SEPARATE_ENROLLMENT_APPROVAL_REQUIRED','provider_requests':0,'ssh_sessions':0,'candidate_id':spec.CANDIDATE}));return
    assert action in ['open','freeze','close'];a,inputs=verify()
    if action=='open':
        readiness()
        ui=json.loads((BASE/'ui-enrollment-staging-c78eaf2d3100/result.json').read_text())
        assert ui['status']=='PASS_APPROVED_STAGING_UI_HANDOFF_ROLLOUT' and ui['result']['frontend_source_sha256']==inputs['frontend_source_sha256']
        FOLDER.mkdir();f.backup.protect_private(FOLDER)
        start=datetime.datetime.now(datetime.timezone.utc)
        f.controller.save(FOLDER/'execution.json',{'started_utc':start.isoformat(),'deadline_utc':(start+datetime.timedelta(seconds=1800)).isoformat(),'approval_reference':a['approval_reference'],'max_ssh_sessions':3})
    else:assert FOLDER.is_dir() and (FOLDER/'open-dispatch.json').is_file()
    execution=json.loads((FOLDER/'execution.json').read_text());assert datetime.datetime.now(datetime.timezone.utc)<datetime.datetime.fromisoformat(execution['deadline_utc'])
    if action=='freeze':assert json.loads((FOLDER/'open-result.json').read_text())['result']['status']=='PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN'
    remote=(HERE/'enrollment_spec.py').read_bytes()+b'\n'+(HERE/'enrollment_remote.py').read_bytes();compile(remote,'approved_enrollment_preparation','exec')
    foundation=json.loads((BASE/'foundation-continuation-current.json').read_text())
    header={'action':action,'candidate_id':spec.CANDIDATE,'continuation_id':spec.CONTINUATION,'founder_approval_sha256':a['request_sha256'],'foundation_operation':foundation['operation']}
    f.controller.save(FOLDER/(action+'-dispatch.json'),{'state':'DISPATCHING_ONCE_NO_RETRY','approval_reference':a['approval_reference'],'maximum_provider_queries':8 if action=='open' else 0,'remote_sha256':hashlib.sha256(remote).hexdigest(),'new_creation_authorized':False})
    report={'status':'FAILED_OR_UNCERTAIN_NO_RETRY','action':action,'new_creation_authorized':False}
    try:
        p=subprocess.run(f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=remote.hex().encode()+b'\n'+json.dumps(header).encode()+b'\n',capture_output=True,timeout=180)
        report.update(exit_code=p.returncode,stdout_sha256=hashlib.sha256(p.stdout).hexdigest(),stderr_sha256=hashlib.sha256(p.stderr).hexdigest())
        assert len(p.stdout)<=100000
        result=json.loads(p.stdout);report['result']=result
        if p.returncode==0:report['status']=result['status']
        if action=='freeze' and result['status']=='PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED':
            f.controller.save(FOLDER/'frozen-plan.json',result['plan'])
            print(json.dumps({k:v for k,v in result.items() if k!='plan'}),flush=True)
        else:print(json.dumps(report),flush=True)
    finally:f.controller.save(FOLDER/(action+'-result.json'),report)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('action',choices=['scope','open','freeze','close'],default='scope',nargs='?');args=p.parse_args();main(args.action)
