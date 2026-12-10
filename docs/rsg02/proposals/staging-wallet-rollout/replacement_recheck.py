"""Default is inert; one approved pinned SSH metadata read, no automatic retry."""
import argparse,datetime,hashlib,json,pathlib,shlex,subprocess
import validate_replacement_local as gate
from recovery_install import LOADER

REQUEST=gate.ROOT/'docs/rsg02/PREPARATION-REPLACEMENT-STAGING-RECHECK-APPROVAL.md'
AUTH=gate.ROOT/'docs/rsg02/preparation-replacement-recheck-authorization.json'
REMOTE=gate.approved.HERE/'replacement_recheck_remote.py'

def main(execute=False):
    if not execute:
        print(json.dumps({'status':'SEPARATE_READONLY_STAGING_APPROVAL_REQUIRED','ssh_sessions':1,'provider_requests':0,'service_changes':0}));return
    approval=json.loads(AUTH.read_text())
    assert approval['status']=='APPROVED_EXACT_PREPARATION_REPLACEMENT_READONLY_RECHECK'
    assert gate.approved.f.sha(REQUEST)==approval['request_sha256'] and gate.approved.f.sha(REMOTE)==approval['remote_sha256']
    assert gate.approved.f.sha(pathlib.Path(__file__))==approval['controller_sha256']
    local=json.loads((gate.ROOT/'docs/rsg02/preparation-replacement-local-result.json').read_text())
    assert local['status']=='PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY' and local['source_sha256']==gate.approved.f.fingerprint(gate.manifest())
    assert gate.approved.f.sha(gate.ROOT/local['packet']/'index.json')==approval['local_packet_index_sha256']==local['index_sha256']
    folder=gate.BASE/'staging-readonly-recheck';folder.mkdir(exist_ok=False);gate.approved.f.backup.protect_private(folder)
    raw=REMOTE.read_bytes();compile(raw,'approved_readonly_recheck','exec')
    gate.approved.f.controller.save(folder/'dispatch.json',{'approval_reference':approval['approval_reference'],
        'remote_sha256':gate.approved.f.sha(REMOTE),'ssh_sessions_reserved':1,'provider_requests':0,'retry_allowed':False})
    value={'status':'FAILED_OR_UNCERTAIN_NO_RETRY','provider_requests':0}
    try:
        result=subprocess.run(gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],input=raw.hex().encode()+b'\n',capture_output=True,timeout=180)
        value.update(exit_code=result.returncode,stdout_sha256=hashlib.sha256(result.stdout).hexdigest(),stderr_sha256=hashlib.sha256(result.stderr).hexdigest())
        assert len(result.stdout)<=100000
        if result.returncode==0:
            value['result']=json.loads(result.stdout);value['status']=value['result']['status']
        print(json.dumps(value),flush=True)
    finally:gate.approved.f.controller.save(folder/'result.json',value)

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--execute',action='store_true');main(parser.parse_args().execute)
