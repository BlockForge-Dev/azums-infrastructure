"""Actual normal API startup and role denial, all on disposable local state."""
import json, os, shutil, subprocess, time, uuid
import validate_replacement_local as gate

def main():
    folder=gate.BASE/('runtime-'+uuid.uuid4().hex[:10]);folder.mkdir();gate.approved.f.backup.protect_private(folder)
    source=gate.manifest();fingerprint=gate.approved.f.fingerprint(source)
    batch=folder/'compiler.cmd';batch.write_text('@echo off\ncall "C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n')
    raw=subprocess.check_output(['cmd','/d','/c',str(batch)],text=True,timeout=120)
    compiler_keys={'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION','VSCMD_ARG_TGT_ARCH','VSCMD_ARG_HOST_ARCH'}
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}}
    env.update({k.upper():v for line in raw.splitlines() if '=' in line for k,v in [line.split('=',1)] if k.upper() in compiler_keys})
    env.update(CARGO_TARGET_DIR=str(gate.ROOT/'target'),CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',PYTHONUTF8='1')
    with (folder/'build.log').open('wb') as log:
        built=subprocess.run(['cargo','build','-p','azums-api','--locked','--offline','-j','1'],cwd=gate.SOURCE,env=env,stdout=log,stderr=log,timeout=1200)
    assert built.returncode==0
    binary=gate.SOURCE/'target/debug/azums-api.exe';binary.parent.mkdir(parents=True,exist_ok=True)
    shutil.copyfile(gate.ROOT/'target/debug/azums-api.exe',binary)
    assert gate.approved.f.sha(binary)==gate.approved.f.sha(gate.ROOT/'target/debug/azums-api.exe')
    local=gate.SOURCE/'.local/rsg02';local.mkdir(parents=True,exist_ok=True)
    before=set(local.glob('database-authority-*'))
    with (folder/'runtime.log').open('wb') as log:
        result=subprocess.run(['python','tools/check_database_authority.py',str(local)],cwd=gate.SOURCE,env=env,stdout=log,stderr=log,timeout=1000)
    added=set(local.glob('database-authority-*'))-before
    assert len(added)==1
    proof=json.loads((added.pop()/'validation.json').read_text())
    assert gate.manifest()==source
    record={'status':'PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA69_AUTHORITY' if result.returncode==0 and proof['status']=='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP' else 'FAIL',
        'source_sha256':fingerprint,'binary_sha256':gate.approved.f.sha(binary),'proof':proof,
        'runtime_log_sha256':gate.approved.f.sha(folder/'runtime.log'),'provider_requests':0,'vps_used':False}
    gate.approved.f.controller.save(folder/'result.json',record)
    print(json.dumps({'status':record['status'],'folder':str(folder)}),flush=True)
    assert record['status']=='PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA69_AUTHORITY'

if __name__=='__main__':main()
