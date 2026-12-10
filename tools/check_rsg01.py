"""Reproducible LOCAL RSG-01 regression, fault, capacity and recovery gate.

Never pushes, deploys, provisions real wallets or accepts provider credentials.
Run from the repository with installed offline dependencies and local Docker.
"""
from pathlib import Path
import hashlib,json,os,re,subprocess,time,uuid
from rsg01_baseline import ROOT,sources,hardware,protect_private


def main():
    folder=ROOT/'.local/rsg01'/('final-'+uuid.uuid4().hex[:12]);folder.mkdir(parents=True)
    protect_private(folder)
    manifest=sources();(folder/'source-hashes.json').write_text(json.dumps(manifest,indent=2)+'\n')
    env={k:v for k,v in os.environ.items() if not k.upper().startswith('AZUMS_')};env.update(CARGO_NET_OFFLINE='true',RUST_MIN_STACK='33554432',CARGO_TARGET_DIR=str(ROOT/'target'))
    results=[];facts={'hardware':hardware(),'base_commit':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()}
    (folder/'environment.json').write_text(json.dumps(facts,indent=2)+'\n')
    def execute(name,args,cwd=ROOT,extra=None):
        assert sources()==manifest,'source changed before '+name
        start=time.perf_counter();stage_env=env.copy();stage_env.update(extra or {})
        with (folder/(name+'.log')).open('w',encoding='utf-8') as out:r=subprocess.run(args,cwd=cwd,env=stage_env,stdout=out,stderr=out)
        stable=sources()==manifest
        results.append({'stage':name,'exit_code':r.returncode,'elapsed_seconds':round(time.perf_counter()-start,3),'source_unchanged':stable})
        (folder/'results.json').write_text(json.dumps({'status':'RUNNING' if r.returncode==0 and stable else 'FAIL','stages':results,'real_provider_requests':0,'pushed':False,'vps_used':False},indent=2)+'\n')
        print(json.dumps({'folder':str(folder.relative_to(ROOT)),**results[-1]}),flush=True)
        if r.returncode or not stable:raise RuntimeError('RSG-01 stage failed: '+name+'; inspect '+str(folder/(name+'.log')))
    print(json.dumps({'status':'STARTING','folder':str(folder.relative_to(ROOT))}),flush=True)
    for name,args in [
        ('format',['cargo','fmt','--all','--','--check']),
        ('native_route_contract',['python','tools/check_native_route_contract.py']),
        ('rust',['cargo','test','--workspace','--locked','--offline']),
        ('clippy',['cargo','clippy','--workspace','--all-targets','--locked','--offline','--','-D','warnings']),
        ('normal_build',['cargo','build','-p','azums-api','-p','azums-worker','--locked','--offline']),
    ]:execute(name,args)
    execute('sdk_build',['node',str(ROOT/'apps/web/node_modules/typescript/bin/tsc'),'-p','tsconfig.json'],ROOT/'sdk/typescript')
    before=set((ROOT/'.local/commercial-qa').iterdir())
    execute('financial',['python','tools/check_local_funded_workflows.py'],extra={'AZUMS_TEST_RSG01':'true'})
    created=set((ROOT/'.local/commercial-qa').iterdir())-before;assert len(created)==1
    qa=created.pop().name;private=ROOT/'.local/commercial-qa'/qa
    financial=json.loads((private/'rsg01-financial.json').read_text());assert financial['status']=='PASS'
    supplemental={}
    for mode in ['process','writes','streams']:
        before_extension=set((ROOT/'.local/commercial-qa').iterdir())
        execute('financial_'+mode,['python','tools/check_rsg01_extension.py',mode])
        added=set((ROOT/'.local/commercial-qa').iterdir())-before_extension;assert len(added)==1
        supplemental[mode]=str(added.pop().relative_to(ROOT))
    for name,args in [
        ('staff',['python','tools/check_staff_auth.py']),('observer',['python','tools/check_native_observer.py']),
        ('webhook_tls',['node','tools/check_native_webhook_https.cjs']),('smtp',['python','tools/check_hosted_mail.py']),
        ('mfa_smtp',['python','-c',"import sys,asyncio,os;sys.path.insert(0,'tools');import check_hosted_mail as m;asyncio.run(m.main(enrollment=True),loop_factory=asyncio.SelectorEventLoop if os.name=='nt' else None)"]),
        ('website_smtp',['python','-c',"import sys,asyncio,os;sys.path.insert(0,'tools');import check_hosted_mail as m;asyncio.run(m.main(website=True),loop_factory=asyncio.SelectorEventLoop if os.name=='nt' else None)"]),
        ('audit',['cargo','audit','--no-fetch','--no-yanked','--json']),
        ('commercial_contract',['python','tools/generate_commercial_contract.py','--check']),
        ('frontend_contract',['python','tools/generate_provider_frontend.py','--check']),
        ('default_feature_boundary',['python','tools/check_local_lab_boundary.py']),
    ]:execute(name,args)
    wire={'AZUMS_STAFF_RESTRICTION_WIRE_FILE':str(private/'rsg01-financial.json')}
    for key,file in {'AZUMS_NATIVE_BASE_SPONSORSHIP_WIRE_FILE':'native-base-sponsorship.json','AZUMS_NATIVE_CCTP_MINT_WIRE_FILE':'native-cctp-mint.json','AZUMS_NATIVE_BASE_ACCOUNTS_WIRE_FILE':'native-base-accounts.json','AZUMS_NATIVE_FINANCIAL_WIRE_FILE':'native-responses.json','AZUMS_NATIVE_CCTP_WIRE_FILE':'native-cctp-economics.json','AZUMS_NATIVE_COMPLIANCE_WIRE_FILE':'native-compliance.json','AZUMS_NATIVE_WORKFLOW_WIRE_FILE':'native-workflow-responses.json','AZUMS_WALLET_OWNERSHIP_WIRE_FILE':'wallet-ownership-responses.json'}.items():wire[key]=str(private/file)
    for name,args in [('typescript',['node','node_modules/typescript/bin/tsc','--noEmit']),('frontend_tests',['node','node_modules/vitest/vitest.mjs','run','--maxWorkers=1','--testTimeout=15000']),('frontend_lint',['node','node_modules/eslint/bin/eslint.js','.']),('frontend_build',['node','node_modules/vite/bin/vite.js','build'])]:execute(name,args,ROOT/'apps/web',wire)
    execute('sdk_typescript',['node',str(ROOT/'apps/web/node_modules/typescript/bin/tsc'),'-p','tsconfig.json','--noEmit'],ROOT/'sdk/typescript')
    execute('financial_restore',['python','tools/check_local_native_restore.py',qa])
    execute('durability',['python','tools/rsg01_durability.py',qa])
    def locate(log,pattern):
        matches=re.findall(pattern,(folder/log).read_text());assert matches,log;return matches[-1]
    durability=locate('durability.log',r'"evidence":\s*"([^"]+)"').replace('\\\\','\\')
    execute('resource_exhaustion',['python','tools/rsg01_resource_faults.py',durability])
    execute('runtime_capacity_soak',['python','tools/rsg01_runtime.py',qa,'--soak-seconds','3600'])
    execute('credential_scan',['python','tools/secret_scan.py'])
    assert sources()==manifest
    runtime=locate('runtime_capacity_soak.log',r'"folder":\s*"([^"]+)"').replace('\\\\','\\')
    resources=locate('resource_exhaustion.log',r'"folder":\s*"([^"]+)"').replace('\\\\','\\')
    restore=sorted((private).glob('restore-*/validation.json'),key=lambda p:p.stat().st_mtime)[-1]
    output={'status':'PASS_EXECUTED_LOCAL_CHECKS','scope':'RSG01_LOCAL_REVIEW_NOT_PRODUCTION_CERTIFICATION','gate_folder':str(folder.relative_to(ROOT)),'qa_run':qa,'base_commit':facts['base_commit'],'source_files':len(manifest),'source_fingerprint':hashlib.sha256(json.dumps(manifest,sort_keys=True,separators=(',',':')).encode()).hexdigest(),'stages':results,'durability_folder':durability,'runtime_folder':runtime,'restore_validation':str(restore.relative_to(ROOT)),'real_provider_requests':0,'real_funds_moved':False,'pushed':False,'vps_used':False,'full_RSG01_certified':False,'production_approved':False,'evidence_reused':False}
    output.update(supplemental_qa_folders=supplemental,resource_fault_folder=resources)
    (folder/'validation.json').write_text(json.dumps(output,indent=2)+'\n')
    print(json.dumps({'status':output['status'],'folder':str(folder.relative_to(ROOT)),'qa_run':qa}),flush=True)
    return folder


if __name__=='__main__':main()
