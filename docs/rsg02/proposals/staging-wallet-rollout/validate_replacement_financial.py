"""Run existing financial regression against isolated candidate and restricted DB."""
import hashlib,json,os,pathlib,subprocess,time,uuid
import validate_replacement_local as gate

def main():
    base,source=gate.BASE,gate.SOURCE
    source_hashes=gate.manifest();source_sha=gate.approved.f.fingerprint(source_hashes)
    folder=base/('financial-'+uuid.uuid4().hex[:10]);folder.mkdir();gate.approved.f.backup.protect_private(folder)
    batch=folder/'compiler.cmd';batch.write_text('@echo off\ncall "C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n')
    raw=subprocess.check_output(['cmd','/d','/c',str(batch)],text=True,timeout=120)
    keys={'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION','VSCMD_ARG_TGT_ARCH','VSCMD_ARG_HOST_ARCH'}
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}}
    env.update({k.upper():v for line in raw.splitlines() if '=' in line for k,v in [line.split('=',1)] if k.upper() in keys})
    env.update(CARGO_TARGET_DIR=str(gate.ROOT/'target'),CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',PYTHONUTF8='1',AZUMS_TEST_DATABASE_AUTHORITY='restricted')
    (source/'.local/commercial-qa').mkdir(parents=True,exist_ok=True)
    start=time.monotonic()
    with (folder/'financial.log').open('wb') as log:
        try:result=subprocess.run(['python','tools/check_local_funded_workflows.py'],cwd=source,env=env,stdout=log,stderr=log,timeout=1200);code=result.returncode
        except subprocess.TimeoutExpired:code=124
    assert gate.manifest()==source_hashes
    gate.approved.f.controller.save(folder/'result.json',{'status':'PASS_LOCAL_RESTRICTED_FINANCIAL_REGRESSION' if code==0 else 'FAIL',
        'exit_code':code,'source_sha256':source_sha,'source_unchanged':True,'seconds':round(time.monotonic()-start,3),
        'log_sha256':gate.approved.f.sha(folder/'financial.log'),'provider_requests':0,'vps_used':False,'genuine_funded_acceptance':False})
    print(json.dumps({'status':'PASS' if code==0 else 'FAIL','folder':str(folder)}),flush=True)
    if code:raise SystemExit(code)

if __name__=='__main__':main()
