"""Bounded, source-bound checks in the approved isolated copy; no providers."""
import datetime, hashlib, json, os, pathlib, subprocess, sys, time, uuid
import enrollment_run as approved

ROOT=approved.ROOT
BASE=approved.BASE/'preparation-replacement-local'
SOURCE=BASE/'source'

def manifest():
    baseline=json.loads((BASE/'base-source-hashes.json').read_text())
    names=set(baseline)|{'migrations/0069_unused_preparation_replacement.sql',
        'crates/identity/src/wallet_continuation/preparation_replacement.rs'}
    if (BASE/'compile-supplement.json').exists():names.update(json.loads((BASE/'compile-supplement.json').read_text()))
    return {name:approved.f.sha(SOURCE/name) for name in sorted(names)}

def main():
    auth=json.loads((BASE/'authorization.json').read_text())
    assert auth['user_answer']=='Approve the local-only repair'
    assert approved.f.sha(ROOT/auth['request'])==auth['request_sha256']
    folder=BASE/('validation-'+uuid.uuid4().hex[:10]);folder.mkdir();approved.f.backup.protect_private(folder)
    vcvars=pathlib.Path('C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat')
    batch=folder/'compiler.cmd';batch.write_text('@echo off\ncall "'+str(vcvars)+'" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n')
    raw=subprocess.check_output(['cmd','/d','/c',str(batch)],text=True,timeout=120)
    keep={'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION','VSCMD_ARG_TGT_ARCH','VSCMD_ARG_HOST_ARCH'}
    compiler={k.upper():v for line in raw.splitlines() if '=' in line for k,v in [line.split('=',1)] if k.upper() in keep}
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}}
    env.update(compiler);env.update(CARGO_TARGET_DIR=str(ROOT/'target'),CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',PYTHONUTF8='1')
    subprocess.run(['cargo','fmt','--all'],cwd=SOURCE,env=env,check=True,capture_output=True,timeout=60)
    source=manifest();fingerprint=approved.f.fingerprint(source)
    approved.f.controller.save(folder/'source-hashes.json',source)
    stages=[]
    for label,args in [
        ('rust_tests',['cargo','test','--workspace','--locked','--offline','-j','1']),
        ('clippy',['cargo','clippy','--workspace','--all-targets','--locked','--offline','-j','1','--','-D','warnings']),
        ('normal_features',['python','tools/check_local_lab_boundary.py']),
        ('native_routes',['python','tools/check_native_route_contract.py']),
        ('device_helper',['node','tools/turnkey-oneoff-device.test.mjs']),
    ]:
        assert manifest()==source
        started=time.monotonic()
        with (folder/(label+'.log')).open('wb') as log:
            try:p=subprocess.run(args,cwd=SOURCE,env=env,stdout=log,stderr=log,timeout=1200);code=p.returncode
            except subprocess.TimeoutExpired:code=124
        stages.append({'stage':label,'exit_code':code,'seconds':round(time.monotonic()-started,3),
            'log_sha256':approved.f.sha(folder/(label+'.log')),'source_unchanged':manifest()==source})
        record={'status':'RUNNING' if code==0 else 'FAIL','source_sha256':fingerprint,'stages':stages,
            'provider_requests':0,'ssh_sessions':0,'deployed':False,'accepted_root_unchanged':approved.f.sources()==json.loads((BASE/'base-source-hashes.json').read_text())}
        (folder/'progress.json').write_text(json.dumps(record,indent=2))
        print(json.dumps({'folder':str(folder),**stages[-1]}),flush=True)
        assert code==0 and stages[-1]['source_unchanged']
    record['status']='PASS_ISOLATED_SOURCE_RUST_AND_BOUNDARIES'
    approved.f.controller.save(folder/'complete.json',record)

if __name__=='__main__':main()
