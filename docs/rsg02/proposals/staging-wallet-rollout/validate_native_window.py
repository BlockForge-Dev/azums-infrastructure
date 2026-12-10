"""Offline source-bound gate. No deployment or provider use."""
from pathlib import Path
import hashlib,json,os,subprocess,time,uuid
import validate_registration_reopen as previous
from wire_native_window_source import ROOT,BASE,SOURCE,HERE

def manifest():
    names=set(json.loads((BASE/'base-source-hashes.json').read_text()))
    names.update(['migrations/0072_native_device_window.sql','crates/identity/src/native_device_window.rs','crates/providers/src/turnkey_native_stamp.rs'])
    return {n:hashlib.sha256((SOURCE/n).read_bytes()).hexdigest() for n in sorted(names)}

def save(p,v):p.write_text(json.dumps(v,indent=2))
def main():
    folder=BASE/('validation-'+uuid.uuid4().hex[:10]);folder.mkdir();env=previous.compiler(folder)
    subprocess.run(['cargo','fmt','--all'],cwd=SOURCE,env=env,check=True,capture_output=True,timeout=120)
    snapshot=manifest();fingerprint=hashlib.sha256(json.dumps(snapshot,sort_keys=True,separators=(',',':')).encode()).hexdigest();save(folder/'source-hashes.json',snapshot)
    stages=[]
    for stage,args in [('rust_tests',['cargo','test','--workspace','--locked','--offline','-j','1']),('clippy',['cargo','clippy','--workspace','--all-targets','--locked','--offline','-j','1','--','-D','warnings']),('normal_features',['python','tools/check_local_lab_boundary.py']),('native_routes',['python','tools/check_native_route_contract.py']),('device_helper',['node','tools/turnkey-oneoff-device.test.mjs'])]:
        assert manifest()==snapshot;start=time.monotonic()
        with (folder/(stage+'.log')).open('wb') as log:
            try:p=subprocess.run(args,cwd=SOURCE,env=env,stdout=log,stderr=log,timeout=1800);code=p.returncode
            except subprocess.TimeoutExpired:code=124
        stages.append({'stage':stage,'exit_code':code,'seconds':round(time.monotonic()-start,3),'source_unchanged':manifest()==snapshot,'log_sha256':hashlib.sha256((folder/(stage+'.log')).read_bytes()).hexdigest()})
        record={'status':'RUNNING' if code==0 else 'FAIL','source_sha256':fingerprint,'stages':stages,'provider_queries':0,'staging_changed':False}
        save(folder/'progress.json',record);print(json.dumps({'folder':str(folder),**stages[-1]}),flush=True)
        assert code==0 and manifest()==snapshot
    record['status']='PASS_LOCAL_NATIVE_DEVICE_WINDOW_CORE';save(folder/'complete.json',record)
if __name__=='__main__':main()
