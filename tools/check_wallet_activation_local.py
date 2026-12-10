"""Source-bound LOCAL wallet activation prerequisites; never activates a real case."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import uuid

from rsg01_baseline import protect_private, sources
from rsg02_release import ROOT, sha, write


def main(base,preflight=False):
    base=base.resolve();assert base.is_relative_to(ROOT/'.local/rsg02')
    folder=base/('activation-local-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
    vcvars=Path('C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat')
    assert vcvars.is_file()
    batch=folder/'compiler-environment.cmd'
    batch.write_text('@echo off\ncall "'+str(vcvars)+'" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n',encoding='utf-8')
    try:
        raw=subprocess.check_output(['cmd','/d','/c',str(batch)],text=True,timeout=120)
    except (subprocess.TimeoutExpired,subprocess.CalledProcessError):
        write(folder/'bootstrap-failure.json',{'status':'FAIL_COMPILER_ENVIRONMENT_BOOTSTRAP','timeout_seconds':120,'operator_sha256':sha(Path(__file__)),'provider_requests':0,'vps_used':False})
        raise RuntimeError('bounded compiler environment setup failed; no environment values emitted') from None
    compiler={}
    for line in raw.splitlines():
        if '=' not in line:continue
        k,v=line.split('=',1)
        if k.upper() in {'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION','VSCMD_ARG_TGT_ARCH','VSCMD_ARG_HOST_ARCH'}:compiler[k.upper()]=v
    assert 'PATH' in compiler and 'LIB' in compiler
    allowed={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed};env.update(compiler)
    env.update(CARGO_TARGET_DIR=str(ROOT/'target'),CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',PYTHONUTF8='1')
    formatted=subprocess.run(['cargo','fmt','--all'],cwd=ROOT,env=env,capture_output=True,timeout=60)
    assert formatted.returncode==0,'Rust formatting/parser failed'
    manifest=sources();source_sha=hashlib.sha256(json.dumps(manifest,sort_keys=True,separators=(',',':')).encode()).hexdigest()
    write(folder/'source-hashes.json',manifest)
    stages=[]
    stages_to_run=[('rust_tests',['cargo','test','--workspace','--locked','--offline','-j','1']),('clippy',['cargo','clippy','--workspace','--all-targets','--locked','--offline','-j','1','--','-D','warnings']),('normal_feature_boundary',['python','tools/check_local_lab_boundary.py']),('native_route_contract',['python','tools/check_native_route_contract.py']),('device_helper',['node','tools/turnkey-oneoff-device.test.mjs']),('executable',['cargo','build','-p','azums-api','--locked','--offline','-j','1']),('split_role_storage',['python','tools/check_wallet_continuation_storage.py',str(base),'--split-roles']),('actual_database_startup',['python','tools/check_database_authority.py',str(base)]),('restricted_financial_workflows',['python','tools/check_local_funded_workflows.py','--restricted-database'])]
    if preflight:stages_to_run=[entry for entry in stages_to_run if entry[0] in ('executable','actual_database_startup')]
    for name,args in stages_to_run:
        assert sources()==manifest,'source changed before '+name
        start=time.monotonic()
        with (folder/(name+'.log')).open('w',encoding='utf-8') as log:
            try:result=subprocess.run(args,cwd=ROOT,env=env,stdout=log,stderr=log,timeout=1200);code=result.returncode
            except subprocess.TimeoutExpired:code=124
        entry={'stage':name,'command':args,'exit_code':code,'elapsed_seconds':round(time.monotonic()-start,3),'source_unchanged':sources()==manifest,'log_sha256':sha(folder/(name+'.log'))};stages.append(entry)
        write(folder/'validation.json',{'status':'RUNNING' if code==0 and entry['source_unchanged'] else 'FAIL','source_sha256':source_sha,'operator_sha256':sha(Path(__file__)),'stages':stages,'provider_requests':0,'vps_used':False})
        print(json.dumps({'folder':str(folder.relative_to(ROOT)),**entry}),flush=True)
        if code or not entry['source_unchanged']:return
    write(folder/'complete.json',{'status':'PASS_ACTIVATION_PREFLIGHT_ONLY' if preflight else 'PASS_WALLET_ACTIVATION_LOCAL_PREREQUISITES','source_sha256':source_sha,'stages':stages,'provider_requests':0,'vps_used':False})


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('base',type=Path);p.add_argument('--preflight',action='store_true');a=p.parse_args();main(a.base,a.preflight)
