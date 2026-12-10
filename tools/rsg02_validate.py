"""Validate/build an isolated RSG-02 checkpoint. No provider calls or deployment."""
from pathlib import Path
import argparse,datetime,hashlib,json,os,re,shutil,subprocess,sys,time
from rsg02_release import ROOT,ACCEPTED,sha,write,fingerprint

def main(folder):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    checkpoint=folder/'checkpoint';identity=json.loads((folder/'checkpoint.json').read_text())
    expected=identity['checkpoint_files_sha256'];assert identity['git_archive_verified_files']==len(expected)
    def stable():return all(sha(checkpoint/n)==h for n,h in expected.items())
    assert stable()
    results=[]
    allowed={'PATH','SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed}
    env.update(CI='true',PYTHONUTF8='1',CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432')
    def stage(name,args,cwd=checkpoint,extra=None,timeout=900):
        assert stable(),'checkpoint changed before '+name
        start=time.perf_counter();settings={**env,**(extra or {})}
        with (folder/(name+'.log')).open('w',encoding='utf-8') as log:
            try:r=subprocess.run(args,cwd=cwd,env=settings,stdout=log,stderr=log,timeout=timeout);code=r.returncode
            except subprocess.TimeoutExpired:code=124
        result={'stage':name,'command':args,'exit_code':code,'elapsed_seconds':round(time.perf_counter()-start,3),'source_unchanged':stable(),'log_sha256':sha(folder/(name+'.log'))}
        results.append(result);write(folder/'release-checks.json',{'status':'RUNNING','checkpoint_commit':identity['checkpoint_commit'],'stages':results,'provider_requests':0,'vps_used':False,'pushed':False})
        print(json.dumps(result),flush=True)
        return code==0 and result['source_unchanged']
    app=checkpoint/'apps/web';modules=ROOT/'apps/web/node_modules'
    lock=json.loads(re.sub(r',\s*([}\]])',r'\1',(app/'bun.lock').read_text()))
    pkg=json.loads((app/'package.json').read_text());versions={}
    for name in {**pkg['dependencies'],**pkg['devDependencies']}:
        v=json.loads((modules/name/'package.json').read_text())['version']
        assert lock['packages'][name][0].rsplit('@',1)[-1]==v,'installed dependency differs: '+name
        versions[name]=v
    write(folder/'frontend-dependencies.json',{'lock_sha256':sha(app/'bun.lock'),'top_level_installed_versions':versions,'package_json_sha256':sha(app/'package.json'),'node':subprocess.check_output(['node','--version'],text=True).strip(),'cache_reused':True,'limit':'All declared dependency versions match accepted Bun lock. Installed transitive file integrity was not independently reinstalled/verified. Build outputs are hashed; bit-for-bit multi-host reproducibility is not claimed.'})
    # A directory junction shares the existing cache; no application source is linked.
    if not (app/'node_modules').exists():
        if os.name=='nt':
            subprocess.run(['powershell','-NoProfile','-Command',"New-Item -ItemType Junction -Path '"+str(app/'node_modules').replace("'","''")+"' -Target '"+str(modules).replace("'","''")+"' | Out-Null"],check=True)
        else:(app/'node_modules').symlink_to(modules,target_is_directory=True)
    frontend=True
    # Retained contract fixture is test input, not a deployed application asset.
    fixture='evidence/v2/m30/developer-scenarios.json'
    (checkpoint/fixture).parent.mkdir(parents=True,exist_ok=True)
    shutil.copyfile(ROOT/fixture,checkpoint/fixture)
    wire_base=ROOT/'.local/commercial-qa/f77c920fb9bf'
    wires={'AZUMS_STAFF_RESTRICTION_WIRE_FILE':str(wire_base/'rsg01-financial.json')}
    for key,file in {'AZUMS_NATIVE_BASE_SPONSORSHIP_WIRE_FILE':'native-base-sponsorship.json','AZUMS_NATIVE_CCTP_MINT_WIRE_FILE':'native-cctp-mint.json','AZUMS_NATIVE_BASE_ACCOUNTS_WIRE_FILE':'native-base-accounts.json','AZUMS_NATIVE_FINANCIAL_WIRE_FILE':'native-responses.json','AZUMS_NATIVE_CCTP_WIRE_FILE':'native-cctp-economics.json','AZUMS_NATIVE_COMPLIANCE_WIRE_FILE':'native-compliance.json','AZUMS_NATIVE_WORKFLOW_WIRE_FILE':'native-workflow-responses.json','AZUMS_WALLET_OWNERSHIP_WIRE_FILE':'wallet-ownership-responses.json'}.items():
        assert (wire_base/file).is_file();wires[key]=str(wire_base/file)
    write(folder/'regression-test-inputs.json',{'retained_fixture':{fixture:sha(ROOT/fixture)},'local_wire_files':{Path(v).name:sha(Path(v)) for v in wires.values()},'scope':'retained local simulated test data only; no provider acceptance'})
    for name,args in [('typescript',['node','node_modules/typescript/bin/tsc','--noEmit']),('frontend_tests',['node','node_modules/vitest/vitest.mjs','run','--maxWorkers=1','--testTimeout=15000']),('frontend_lint',['node','node_modules/eslint/bin/eslint.js','.'])]:
        frontend=stage(name,args,app,wires if name=='frontend_tests' else None) and frontend
    output=checkpoint/'.local/website-builds/rsg02/output';output.parent.mkdir(parents=True,exist_ok=True)
    frontend=stage('frontend_build',['node','node_modules/vite/bin/vite.js','build'],app,{'AZUMS_WEB_OUTPUT_DIR':str(output),'VITE_AZUMS_WEBSITE_ONLY':'false','VITE_AZUMS_HOSTED_PILOT':'false'},timeout=900) and frontend
    if frontend:
        assert (output/'server/index.mjs').is_file()
        artifact={p.relative_to(output).as_posix():sha(p) for p in sorted(output.rglob('*')) if p.is_file()}
        write(folder/'frontend-artifact.json',{'status':'PASS_COMPILED','files':artifact,'content_sha256':fingerprint(artifact),'source':identity['checkpoint_commit'],'build_env':'whitelist; no provider secrets; no fixture or pilot flag','bytes':sum(p.stat().st_size for p in output.rglob('*') if p.is_file())})
    # Use the already-warm target cache, but compile from the isolated source tree.
    rust_env={'CARGO_TARGET_DIR':str(ROOT/'target')}
    if os.name=='nt':
        rust=stage('windows_rust_checks',[sys.executable,str(ROOT/'tools/rsg02_windows_regression.py'),str(folder),'--source-root'],timeout=1500)
    else:
        rust=stage('rust_tests',['cargo','test','--workspace','--locked','--offline','-j','1'],extra=rust_env,timeout=1200)
    rust=stage('native_route_contract',['python','tools/check_native_route_contract.py']) and rust
    if os.name!='nt':rust=stage('normal_feature_boundary',['python','tools/check_local_lab_boundary.py'],extra=rust_env) and rust
    status='PASS_EXECUTED_RELEASE_REGRESSIONS' if frontend and rust else 'FAIL_RELEASE_REGRESSIONS'
    final={'status':status,'checkpoint_commit':identity['checkpoint_commit'],'accepted_source_sha256':ACCEPTED,'stages':results,'frontend_artifact':frontend,'rust_regressions':rust,'provider_requests':0,'vps_used':False,'pushed':False,'deployment_authorized':False}
    write(folder/'release-checks.json',final);assert stable();print(json.dumps({'status':status,'folder':str(folder.relative_to(ROOT))}),flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);main(p.parse_args().folder)
