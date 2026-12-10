"""Seal local strategy evidence and exact review artifacts, never apply/deploy."""
from pathlib import Path
from collections import Counter
import datetime,difflib,hashlib,json,re,shutil,stat,sys,zipfile
ROOT=Path(__file__).resolve().parents[4];sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import sha,write,fingerprint
from inputs import hashes as candidate_hashes
W=ROOT/'.local/strategy/2026-11-22-correctness';E=W/'strategy-evidence';D=ROOT/'docs/strategy/2026-11-22'
def load(p):return json.loads(p.read_text(encoding='utf-8'))
def main():
    original=sources();assert fingerprint(original)=='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
    base=load(W/'strategy-base.json')['base_source_hashes'];assert base==original
    candidate=candidate_hashes();source=fingerprint(candidate)
    assert source=='05d1ff4559478850cce064f9c8e7a4698504cd28a2cac2cc823be06ac9c647e3'
    gates={g:load(E/'accepted-final'/(g+'-gate.json')) for g in ['sdk','frontend']}
    for g,v in gates.items():
        assert v['status']=='PASS' and v['candidate_inputs_unchanged'] and v['candidate_source_sha256']==source
        assert load(E/'accepted-final/candidate-inputs.json')==candidate
        for s in v['stages']:assert s['exit_code']==0 and sha(E/'accepted-final'/(s['stage']+'.log'))==s['log_sha256']
    text=re.sub(r'\x1b\[[0-9;]*m','',(E/'accepted-final/frontend_tests.log').read_text(encoding='utf-8'))
    assert re.search(r'Tests\s+187 passed\s+\(187\)',text),'All 187 tests must execute without skips'
    lint=(E/'accepted-final/frontend_lint.log').read_text(encoding='utf-8');assert '0 errors, 19 warnings' in lint
    actual=load(E/'actual-rust-6379184a/validation.json');assert actual['status']=='PASS_ACTUAL_RUST_NATIVE_SDK_READS_AND_AUTHORIZATION'
    assert actual['financial_records_created']==0 and actual['real_provider_requests']==0
    visual=load(E/'public-ui-accepted/validation.json');assert visual['status']=='PASS_LOCAL_BUILT_PUBLIC_UI' and len(visual['screens'])==6 and not visual['external_requests'] and not visual['script_errors']
    checkpoint=load(ROOT/'.local/rsg02/20261121T222247Z-5e023960/wallet-linux-3658a04bb63d/checkpoint.json')
    supplemental=checkpoint['supplemental_compile_inputs'];assert len(supplemental)==11
    assert all(sha(ROOT/n)==h==candidate[n] for n,h in supplemental.items())
    reference={**base,**supplemental}
    changed={n:h for n,h in candidate.items() if reference.get(n)!=h}
    assert not (set(base)-set(candidate))
    assert all(n.startswith(('apps/web/src/','sdk/typescript/','tools/check_strategy_')) for n in changed)
    assert all(candidate[n]==h for n,h in base.items() if n.startswith(('crates/','apps/api/','migrations/','infra/','docs/contracts/')))
    assert candidate['apps/web/src/styles.css']==base['apps/web/src/styles.css']
    binding=load(ROOT/'docs/rsg02/staging-wallet-foundation-review-binding.json');assert binding['staging_execution_approval'] is None and binding['provider_use_approval'] is None
    for name,key in [('STAGING-WALLET-FOUNDATION-EXECUTION-APPROVAL.md','request_sha256'),('STAGING-WALLET-ROLLOUT-PLAN.md','plan_sha256'),('staging-wallet-rollout-inputs.json','input_manifest_sha256')]:assert sha(ROOT/'docs/rsg02'/name)==binding[key]
    previous={}
    for index in (ROOT/'evidence/reliability').glob('RSG-0[12]/**/index.json'):
        assert sha(index)==index.with_name('index.sha256').read_text().split()[0]
        assert all(sha(index.parent/n)==h for n,h in load(index).items())
        previous[index.parent.relative_to(ROOT).as_posix()]=sha(index)
    assert len(previous)==12
    packet=ROOT/'evidence/strategy/2026-11-22'/source[:16];assert not packet.exists();packet.mkdir(parents=True)
    def emit(n,v):
        p=packet/n;p.parent.mkdir(parents=True,exist_ok=True);write(p,v)
    def copy(p,n):
        dest=packet/n;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(p,dest)
    emit('candidate-source-hashes.json',candidate);emit('base-source-hashes.json',base);emit('unchanged-supplemental-compile-inputs.json',supplemental);emit('changed-source-hashes.json',changed);emit('preserved-rsg-packets.json',previous);emit('preserved-staging-binding.json',binding)
    patch=[]
    for n in sorted(changed):
        old=(ROOT/n).read_text(encoding='utf-8').splitlines(True) if n in base else []
        new=(W/n).read_text(encoding='utf-8').splitlines(True)
        patch.extend(difflib.unified_diff(old,new,fromfile='a/'+n if old else '/dev/null',tofile='b/'+n))
    (packet/'review.patch').write_text(''.join(patch),encoding='utf-8',newline='\n')
    def archive(path,paths,folder):
        assert not path.exists()
        with zipfile.ZipFile(path,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
            for n,h in sorted(paths.items()):
                raw=(folder/n).read_bytes();assert hashlib.sha256(raw).hexdigest()==h
                info=zipfile.ZipInfo(n,date_time=(2026,11,22,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;z.writestr(info,raw)
        with zipfile.ZipFile(path) as z:assert z.testzip() is None and all(hashlib.sha256(z.read(n)).hexdigest()==h for n,h in paths.items())
    archive(packet/'changed-files.zip',changed,W)
    full=E/('strategy-source-'+source[:16]+'.zip');archive(full,candidate,W)
    sdk={p.relative_to(W/'sdk/typescript').as_posix():sha(p) for p in (W/'sdk/typescript').rglob('*') if p.is_file() and ('src' in p.relative_to(W/'sdk/typescript').parts or 'dist' in p.relative_to(W/'sdk/typescript').parts or p.name in ['README.md','package.json','package-lock.json','tsconfig.json','tsconfig.examples.json']) and 'node_modules' not in p.parts}
    archive(packet/'azums-sdk-correctness-local.zip',sdk,W/'sdk/typescript')
    for folder in [E/'accepted-final',E/'public-ui-accepted']:
        for p in folder.iterdir():
            if p.is_file():copy(p,'checks/'+folder.name+'/'+p.name)
    copy(E/'actual-rust-6379184a/validation.json','checks/actual-rust-sdk.json')
    for n in ['frontend_tests.log','frontend-gate.json','retained-test-input.json','public-ui/browser.log','public-ui-final/validation.json']:
        if (E/n).is_file():copy(E/n,'preserved-attempts/'+n)
    for p in D.rglob('*'):
        if p.is_file() and '__pycache__' not in p.parts and p.name!='final-manifest.json':copy(p,'docs/'+p.relative_to(D).as_posix())
    summary={'status':'PASS_SCOPED_LOCAL_STRATEGY_SDK_UI','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'candidate_source_sha256':source,'candidate_files':len(candidate),'base_rsg02_source_sha256':fingerprint(base),'base_rsg02_source_files':len(base),'changed_files':len(changed),'root_rsg02_source_unchanged':True,'backend_and_contracts_unchanged':True,'staging_authorization_unchanged':True,'previous_rsg_packets_preserved':len(previous),'frontend_tests_passed':187,'frontend_tests_skipped':0,'lint_errors':0,'retained_fast_refresh_warnings':19,'sdk_gate_stages':5,'frontend_gate_stages':4,'actual_rust_native_reads_and_authorization':'PASS','actual_rust_financial_records_created':0,'public_screenshots':6,'new_ssh_sessions':0,'real_provider_requests':0,'deployed':False,'pushed':False,'real_wallets_created':0,'real_money_operations':0,'full_source_archive':full.relative_to(ROOT).as_posix(),'full_source_archive_sha256':sha(full),'sdk_package_sha256':sha(packet/'azums-sdk-correctness-local.zip'),'changed_files_zip_sha256':sha(packet/'changed-files.zip'),'review_patch_sha256':sha(packet/'review.patch'),'rsg02_acceptance':'INCOMPLETE_UNCHANGED','production_readiness':'NOT_ACCEPTED','separate_full_strategy_document':'NOT_FOUND_LOCATION_REQUESTED','limits':['Whole-source indexed inventory plus focused semantic review, not independent exhaustive security certification.','Native SDK checks cover seven read routes and empty synthetic data, not funded provider workflows.','Legacy sandbox order recipe verified with an isolated HTTP contract receiver, not a fresh Rust order execution in this strategy run.','Agentic Payments is RFC only; no delegation/runtime/signing authority implemented.','Native obligation allocations and canonical admin aggregates remain reviewed future extensions.','Accepted hosted SDK downloads and release image are unchanged; source integration and packaging/rebuild require later review.','No new capacity/soak/hosted/external financial certification.']}
    emit('manifest.json',summary)
    # Check literal known provider/mail secrets without exposing their values.
    secrets=[]
    for p in (ROOT/'.local/provider-secrets').glob('*.json'):
        try:v=load(p)
        except (ValueError,UnicodeError):continue
        for k in ['api_key','secret_key','private_key_pkcs8']:
            if isinstance(v.get(k),str) and len(v[k])>=20:secrets.append(v[k].encode())
    mail=ROOT/'.local/provider-secrets/zoho_sandbox_mailer_password'
    if mail.exists():secrets.append(mail.read_bytes().strip())
    assert secrets
    for p in packet.rglob('*'):
        if p.is_file():assert not any(v and v in p.read_bytes() for v in secrets),'known provider credential in artifact'
    with zipfile.ZipFile(full) as z:
        for n in z.namelist():assert not any(v and v in z.read(n) for v in secrets)
    emit('known-literal-secret-check.json',{'status':'PASS','scope':'Known stored provider/mail values only; not an independent security audit.'})
    emit('index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    (packet/'index.sha256').write_text(sha(packet/'index.json')+'  index.json\n',encoding='ascii')
    assert all(sha(packet/n)==h for n,h in load(packet/'index.json').items())
    assert sources()==original and candidate_hashes()==candidate
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    write(D/'final-manifest.json',{**summary,'evidence_packet':packet.relative_to(ROOT).as_posix(),'index_sha256':sha(packet/'index.json')})
    print(json.dumps({'status':summary['status'],'source_sha256':source,'changed_files':len(changed),'packet':packet.relative_to(ROOT).as_posix(),'artifacts':len(load(packet/'index.json')),'index_sha256':sha(packet/'index.json')},indent=2),flush=True)
if __name__=='__main__':main()
