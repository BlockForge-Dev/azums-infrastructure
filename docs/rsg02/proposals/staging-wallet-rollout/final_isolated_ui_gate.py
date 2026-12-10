"""Final logged, sequential gate against the frozen isolated UI source."""
import datetime,json,os,pathlib,re,subprocess,sys,time,uuid
import build_isolated_wallet_ui as build
import foundation_execute as f
ROOT=f.ROOT;WEB=build.WEB
def main():
    folder=WEB.parent/('final-gate-'+uuid.uuid4().hex[:10]);folder.mkdir();f.backup.protect_private(folder)
    before=build.inventory();source=f.fingerprint(before)
    stages=[];started=time.monotonic();status='FAIL';artifact=None
    definitions=[('lint',['node','node_modules/eslint/bin/eslint.js','src/components/connected/native-wallets.tsx','src/components/connected/native-wallet-continuation.test.tsx'],90),('typescript',['node','node_modules/typescript/bin/tsc','--noEmit'],180),('frontend-tests',['node','node_modules/vitest/vitest.mjs','run','--maxWorkers=1','--reporter=json','--outputFile='+str(folder/'vitest.json')],600),('build-and-actual-image-startup',[sys.executable,str(pathlib.Path(__file__).with_name('build_isolated_wallet_ui.py'))],1200)]
    try:
        for name,args,limit in definitions:
            print(json.dumps({'stage':name,'frontend_source_sha256':source,'provider_requests':0}),flush=True)
            begin=time.monotonic();log=folder/(name+'.log')
            with log.open('wb') as out:p=subprocess.run(args,cwd=WEB,stdout=out,stderr=out,timeout=limit)
            stages.append({'stage':name,'command':args,'exit_code':p.returncode,'elapsed_seconds':round(time.monotonic()-begin,3),'log_sha256':f.sha(log)})
            assert p.returncode==0 and build.inventory()==before,'Stage failed or source changed'
            if name=='build-and-actual-image-startup':
                lines=log.read_text(encoding='utf-8').splitlines();artifact=json.loads(next(line for line in reversed(lines) if line.startswith('{')))
        tests=json.loads((folder/'vitest.json').read_text());assert tests['success'] and tests['numFailedTests']==0
        new=[t for t in tests['testResults'] if t['name'].replace('\\','/').endswith('native-wallet-continuation.test.tsx')];assert len(new)==1
        assert len(new[0]['assertionResults'])==4 and all(t['status']=='passed' for t in new[0]['assertionResults'])
        assert f.fingerprint(f.sources())==f.adapter.SOURCE
        status='PASS_FINAL_SOURCE_BOUND_ISOLATED_UI_GATE'
    finally:
        result={'status':status,'frontend_source_sha256':source,'backend_source_unchanged':f.adapter.SOURCE,'source_files':before,'stages':stages,'artifact':artifact,'provider_requests':0,'vps_used':False,'deployed':False,'elapsed_seconds':round(time.monotonic()-started,3),'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
        if (folder/'vitest.json').exists():
            tests=json.loads((folder/'vitest.json').read_text());result['tests']={k:tests.get(k) for k in ['success','numPassedTests','numFailedTests','numPendingTests','numTotalTests','numPassedTestSuites','numPendingTestSuites']}
        f.controller.save(folder/'validation.json',result)
        if status.startswith('PASS'):f.controller.save(WEB.parent/'final-gate-current.json',{'folder':folder.relative_to(ROOT).as_posix(),'frontend_source_sha256':source,'artifact':artifact})
        print(json.dumps({'status':status,'folder':folder.relative_to(ROOT).as_posix(),'frontend_source_sha256':source,'artifact':artifact}),flush=True)
if __name__=='__main__':main()
