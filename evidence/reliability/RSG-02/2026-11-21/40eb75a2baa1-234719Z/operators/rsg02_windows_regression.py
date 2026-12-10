"""Run exact-checkpoint Rust checks with the installed Windows MSVC toolchain."""
from pathlib import Path
import argparse,json,os,subprocess,time
from rsg02_release import ROOT,sha,write
def main(folder,source_root=False):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    checkpoint=ROOT if source_root else folder/'checkpoint';ident=json.loads((folder/'checkpoint.json').read_text())
    if source_root:
        review=json.loads((folder/'source-review.json').read_text())
        from rsg02_release import PACKET
        expected={**json.loads((PACKET/'source-hashes.json').read_text()),**review['supplemental_compile_time_inputs']}
    else:expected=ident['checkpoint_files_sha256']
    def stable():return all(sha(checkpoint/n)==h for n,h in expected.items())
    assert stable()
    vcvars=Path('C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat');assert vcvars.is_file()
    # Capture environment only in memory. Never log `set` output or provider vars.
    batch=folder/'msvc-environment.cmd'
    batch.write_text('@echo off\ncall "'+str(vcvars)+'" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n',encoding='utf-8')
    raw=subprocess.check_output(['cmd','/d','/c',str(batch)],text=True,timeout=30)
    compiler={}
    for line in raw.splitlines():
        if '=' not in line:continue
        k,v=line.split('=',1)
        if k.upper() in {'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION','VSCMD_ARG_TGT_ARCH','VSCMD_ARG_HOST_ARCH'}:compiler[k.upper()]=v
    assert 'PATH' in compiler and 'LIB' in compiler
    allowed={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed};env.update(compiler)
    env.update(CARGO_TARGET_DIR=str(ROOT/'target'),CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',PYTHONUTF8='1')
    stages=[]
    for name,args in [('rust_tests_msvc',['cargo','test','--workspace','--locked','--offline','-j','1']),('normal_feature_boundary_msvc',['python','tools/check_local_lab_boundary.py'])]:
        start=time.perf_counter()
        with (folder/(name+'.log')).open('w',encoding='utf-8') as log:
            try:r=subprocess.run(args,cwd=checkpoint,env=env,stdout=log,stderr=log,timeout=1200);code=r.returncode
            except subprocess.TimeoutExpired:code=124
        stages.append({'stage':name,'command':args,'exit_code':code,'elapsed_seconds':round(time.perf_counter()-start,3),'source_unchanged':stable(),'log_sha256':sha(folder/(name+'.log'))})
        print(json.dumps(stages[-1]),flush=True)
        if code:break
    result={'status':'PASS' if all(x['exit_code']==0 and x['source_unchanged'] for x in stages) and len(stages)==2 else 'FAIL','source_commit':ident['checkpoint_commit'],'source_root_cache_reused':source_root,'application_and_embedded_input_files_verified':len(expected),'operator_tool_sha256':sha(Path(__file__)),'compiler_environment':'installed vcvars64; only compiler paths/include/lib plus whitelisted base environment; no provider credentials','stages':stages,'provider_requests':0}
    write(folder/'windows-rust-correction.json',result)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);p.add_argument('--source-root',action='store_true');a=p.parse_args();main(a.folder,a.source_root)
