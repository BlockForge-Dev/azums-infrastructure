"""Record offline orchestration regressions without external operations."""
import json,re,subprocess,sys,uuid
import validate_replacement_local as gate

def main():
    folder=gate.BASE/('offline-'+uuid.uuid4().hex[:10]);folder.mkdir()
    result=subprocess.run([sys.executable,'-m','unittest','discover','-s',str(gate.approved.HERE),'-p','test_*.py','-v'],capture_output=True,timeout=60)
    (folder/'tests.log').write_bytes(result.stdout+result.stderr)
    match=re.search(rb'Ran (\d+) tests',result.stderr);assert match
    record={'status':'PASS_OFFLINE_ORCHESTRATION' if result.returncode==0 else 'FAIL','exit_code':result.returncode,
        'tests_run':int(match[1]),'log_sha256':gate.approved.f.sha(folder/'tests.log'),
        'controls':{name:gate.approved.f.sha(gate.approved.HERE/name) for name in ['enrollment_preflight_v2.py','test_enrollment_preflight_v2.py']},
        'provider_requests':0,'ssh_sessions':0}
    gate.approved.f.controller.save(folder/'result.json',record)
    print(json.dumps(record),flush=True)
    if result.returncode:raise SystemExit(result.returncode)

if __name__=='__main__':main()
