"""Local affected gates for the isolated strategy candidate; no deployments."""
from pathlib import Path
import hashlib,json,os,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[4];sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import fingerprint,sha
from inputs import hashes as candidate_hashes, fingerprint as candidate_fingerprint
W=ROOT/'.local/strategy/2026-11-22-correctness';E=W/'strategy-evidence'
def main(group):
    global E
    if len(sys.argv)>2:E=E/sys.argv[2]
    E.mkdir(parents=True,exist_ok=True);assert fingerprint(sources())=='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
    frozen=candidate_hashes();(E/'candidate-inputs.json').write_text(json.dumps(frozen,indent=2)+'\n',encoding='utf-8')
    node='node';tsc=str(ROOT/'apps/web/node_modules/typescript/lib/tsc.js')
    sdk=[('sdk_build',[node,tsc,'-p','sdk/typescript/tsconfig.json'],W),('sdk_type_examples',[node,tsc,'-p','sdk/typescript/tsconfig.examples.json'],W),('sdk_native_and_kits',[node,'tools/check_strategy_sdk.mjs'],W),('sdk_legacy_transport',[node,'tools/check_v2_m30_sdk.mjs'],W),('sdk_webhook_verifier',[node,'tools/check_webhook_sdk.mjs'],W)]
    web=W/'apps/web'
    frontend=[('frontend_typecheck',[node,tsc,'--noEmit','-p','tsconfig.json'],web),('frontend_tests',[node,'node_modules/vitest/vitest.mjs','run'],web),('frontend_lint',[node,'node_modules/eslint/bin/eslint.js','.'],web),('frontend_build',[node,'node_modules/vite/bin/vite.js','build'],web)]
    stages=sdk if group=='sdk' else [frontend[1]] if group=='frontend-wires' else frontend;records=[]
    allowed={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed};env.update(CI='1',NO_UPDATE_NOTIFIER='1',AZUMS_EVIDENCE_DIRECTORY=str(E/'legacy-sdk'))
    if group=='frontend-wires' or (group=='frontend' and len(sys.argv)>2 and sys.argv[2]=='accepted-final'):
        private=ROOT/'.local/commercial-qa/2c0dbb3c48a0'
        wire={'AZUMS_NATIVE_BASE_SPONSORSHIP_WIRE_FILE':'native-base-sponsorship.json','AZUMS_NATIVE_CCTP_MINT_WIRE_FILE':'native-cctp-mint.json','AZUMS_NATIVE_BASE_ACCOUNTS_WIRE_FILE':'native-base-accounts.json','AZUMS_NATIVE_FINANCIAL_WIRE_FILE':'native-responses.json','AZUMS_NATIVE_CCTP_WIRE_FILE':'native-cctp-economics.json','AZUMS_NATIVE_COMPLIANCE_WIRE_FILE':'native-compliance.json','AZUMS_NATIVE_WORKFLOW_WIRE_FILE':'native-workflow-responses.json','AZUMS_WALLET_OWNERSHIP_WIRE_FILE':'wallet-ownership-responses.json'}
        inputs={}
        for key,n in wire.items():assert (private/n).is_file();env[key]=str(private/n);inputs[n]=sha(private/n)
        staff=ROOT/'.local/commercial-qa/f77c920fb9bf/rsg01-financial.json';assert staff.is_file();env['AZUMS_STAFF_RESTRICTION_WIRE_FILE']=str(staff);inputs['staff-restrictions-rsg01-financial.json']=sha(staff)
        (E/'wire-input-hashes.json').write_text(json.dumps({'historical_local_rust_run':'2c0dbb3c48a0','sha256':inputs,'real_provider_acceptance':False},indent=2)+'\n',encoding='utf-8')
    for name,args,cwd in stages:
        path=E/(name+'.log');assert not path.exists(),'Preserve prior run; use a new explicit attempt log'
        begin=time.monotonic()
        with path.open('x',encoding='utf-8') as log:
            try:result=subprocess.run(args,cwd=cwd,env=env,stdout=log,stderr=log,timeout=900);code=result.returncode
            except subprocess.TimeoutExpired:code=124
        records.append({'stage':name,'exit_code':code,'seconds':round(time.monotonic()-begin,3),'log_sha256':sha(path)})
        assert fingerprint(sources())=='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
        assert candidate_hashes()==frozen,'Isolated candidate source changed during verification'
        (E/(group+'-gate.json')).write_text(json.dumps({'status':'PASS' if code==0 and len(records)==len(stages) else 'INCOMPLETE' if code==0 else 'FAIL','candidate_source_sha256':candidate_fingerprint(frozen),'candidate_inputs_unchanged':True,'stages':records,'root_rsg02_source_unchanged':True,'provider_requests':0,'deployed':False},indent=2)+'\n',encoding='utf-8')
        print(json.dumps(records[-1]),flush=True)
        if code:raise SystemExit(code)
if __name__=='__main__':main(sys.argv[1])
