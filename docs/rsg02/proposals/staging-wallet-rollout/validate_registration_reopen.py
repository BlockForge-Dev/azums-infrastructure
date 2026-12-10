"""Source-bound local validation of the user's requested safe registration reopen."""
import json,os,pathlib,subprocess,time,uuid
import prepare_registration_reopen_source as prep

ROOT,BASE,SOURCE=prep.ROOT,prep.BASE,prep.SOURCE
helper=prep.base.approved.f

def manifest():
    names=set(json.loads((BASE/'base-source-hashes.json').read_text()))
    names|={'migrations/0070_unsigned_registration_reopen.sql','crates/identity/src/wallet_continuation/registration_reopen.rs'}
    return {n:helper.sha(SOURCE/n) for n in sorted(names)}

def compiler(folder):
    batch=folder/'compiler.cmd';batch.write_text('@echo off\ncall "C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n')
    raw=subprocess.check_output(['cmd','/d','/c',str(batch)],text=True,timeout=120)
    keep={'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION','VSCMD_ARG_TGT_ARCH','VSCMD_ARG_HOST_ARCH'}
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}}
    env.update({k.upper():v for line in raw.splitlines() if '=' in line for k,v in [line.split('=',1)] if k.upper() in keep})
    env.update(CARGO_TARGET_DIR=str(ROOT/'target'),CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',PYTHONUTF8='1')
    return env

def main():
    folder=BASE/('validation-'+uuid.uuid4().hex[:10]);folder.mkdir();helper.backup.protect_private(folder);env=compiler(folder)
    subprocess.run(['cargo','fmt','--all'],cwd=SOURCE,env=env,check=True,capture_output=True,timeout=60)
    snapshot=manifest();fingerprint=helper.fingerprint(snapshot);helper.controller.save(folder/'source-hashes.json',snapshot)
    stages=[]
    for stage,args in [('rust_tests',['cargo','test','--workspace','--locked','--offline','-j','1']),('clippy',['cargo','clippy','--workspace','--all-targets','--locked','--offline','-j','1','--','-D','warnings']),('normal_features',['python','tools/check_local_lab_boundary.py']),('native_routes',['python','tools/check_native_route_contract.py']),('device_helper',['node','tools/turnkey-oneoff-device.test.mjs'])]:
        assert manifest()==snapshot;start=time.monotonic()
        with (folder/(stage+'.log')).open('wb') as log:
            try:p=subprocess.run(args,cwd=SOURCE,env=env,stdout=log,stderr=log,timeout=1200);code=p.returncode
            except subprocess.TimeoutExpired:code=124
        stages.append({'stage':stage,'exit_code':code,'seconds':round(time.monotonic()-start,3),'source_unchanged':manifest()==snapshot,'log_sha256':helper.sha(folder/(stage+'.log'))})
        record={'status':'RUNNING' if code==0 else 'FAIL','source_sha256':fingerprint,'stages':stages,'provider_queries':0,'staging_changed':False}
        (folder/'progress.json').write_text(json.dumps(record,indent=2));print(json.dumps({'folder':str(folder),**stages[-1]}),flush=True)
        assert code==0 and manifest()==snapshot
    record['status']='PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_CORE';helper.controller.save(folder/'complete.json',record)

if __name__=='__main__':main()
