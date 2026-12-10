"""Publish source-bound LOCAL repair evidence; never deploy or contact providers."""
import datetime,difflib,json,re,shutil,stat,zipfile
import validate_replacement_local as gate

def main():
    root,base,source=gate.ROOT,gate.BASE,gate.SOURCE
    source_hashes=gate.manifest();source_sha=gate.approved.f.fingerprint(source_hashes)
    original=json.loads((base/'base-source-hashes.json').read_text())
    assert gate.approved.f.sources()==original
    def accepted(pattern,status):
        matches=[]
        for path in base.glob(pattern):
            result=json.loads(path.read_text())
            if result.get('status')==status:matches.append((path,result))
        return sorted(matches,key=lambda pair:pair[0].stat().st_mtime,reverse=True)
    rust=next((p,r) for p,r in accepted('validation-*/complete.json','PASS_ISOLATED_SOURCE_RUST_AND_BOUNDARIES') if r['source_sha256']==source_sha)
    storage=next((p,r) for p,r in accepted('storage-*/result.json','PASS_LOCAL_PREPARATION_REPLACEMENT_STORAGE') if r['migration69_sha256']==source_hashes['migrations/0069_unused_preparation_replacement.sql'])
    financial=next((p,r) for p,r in accepted('financial-*/result.json','PASS_LOCAL_RESTRICTED_FINANCIAL_REGRESSION') if r['source_sha256']==source_sha)
    runtime=next((p,r) for p,r in accepted('runtime-*/result.json','PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA69_AUTHORITY') if r['source_sha256']==source_sha)
    offline=accepted('offline-*/result.json','PASS_OFFLINE_ORCHESTRATION')[0]
    assert offline[1]['tests_run']==53
    assert all(gate.approved.f.sha(gate.approved.HERE/name)==digest for name,digest in offline[1]['controls'].items())
    assert gate.approved.f.sha(offline[0].parent/'tests.log')==offline[1]['log_sha256']
    assert gate.approved.f.sha(runtime[0].parent/'runtime.log')==runtime[1]['runtime_log_sha256']
    assert len(rust[1]['stages'])==5 and all(s['exit_code']==0 and s['source_unchanged'] for s in rust[1]['stages'])
    for stage in rust[1]['stages']:assert gate.approved.f.sha(rust[0].parent/(stage['stage']+'.log'))==stage['log_sha256']
    assert gate.approved.f.sha(financial[0].parent/'financial.log')==financial[1]['log_sha256']
    assert len(storage[1]['facts'])>=24
    logs=(rust[0].parent/'rust_tests.log').read_text()
    tests=sum(int(n) for n in re.findall(r'test result: ok\. (\d+) passed; 0 failed;',logs))
    assert tests>=275
    changed=[p for p in source_hashes if p in original and source_hashes[p]!=original[p]]
    assert all(source_hashes.get(p)==sha for p,sha in original.items() if p.startswith(('apps/web/','sdk/','docs/contracts/')))
    packet=root/'evidence/reliability/RSG-02/2026-11-23'/('wallet-preparation-replacement-'+source_sha[:12])
    assert not packet.exists()
    packet.mkdir(parents=True)
    write=gate.approved.f.controller.save
    for name,obj in [('source-hashes.json',source_hashes),('base-source-hashes.json',original),
                     ('rust.json',rust[1]),('storage.json',storage[1]),('financial.json',financial[1]),
                     ('runtime.json',runtime[1]),('offline.json',offline[1]),
                     ('authorization.json',json.loads((base/'authorization.json').read_text()))]:write(packet/name,obj)
    for prefix,path in [('rust',rust[0]),('storage',storage[0]),('financial',financial[0])]:
        if prefix=='rust':
            for stage in rust[1]['stages']:shutil.copyfile(path.parent/(stage['stage']+'.log'),packet/(prefix+'-'+stage['stage']+'.log'))
        elif prefix=='financial':shutil.copyfile(path.parent/'financial.log',packet/'financial.log')
    shutil.copyfile(runtime[0].parent/'runtime.log',packet/'runtime.log')
    shutil.copyfile(offline[0].parent/'tests.log',packet/'offline-tests.log')
    controls=packet/'controls';controls.mkdir()
    for name in ['enrollment_preflight_v2.py','test_enrollment_preflight_v2.py','check_replacement_storage.py',
                 'validate_replacement_local.py','validate_replacement_financial.py','validate_replacement_runtime.py',
                 'validate_replacement_offline.py','prepare_replacement_source.py','apply_replacement_candidate.py',
                 'refresh_replacement_candidate.py','seal_replacement_local.py']:
        shutil.copyfile(gate.approved.HERE/name,controls/name)
    shutil.copyfile(root/'docs/rsg02/PREPARATION-REPLACEMENT-LOCAL-REVIEW.md',packet/'policy-review.md')
    differences=[]
    for relative in changed:
        differences.extend(difflib.unified_diff((root/relative).read_text().splitlines(True),
            (source/relative).read_text().splitlines(True),fromfile='accepted/'+relative,tofile='candidate/'+relative))
    (packet/'source.patch').write_text(''.join(differences),encoding='utf-8',newline='\n')
    for relative in ['migrations/0069_unused_preparation_replacement.sql',
                     'crates/identity/src/wallet_continuation/preparation_replacement.rs']:
        target=packet/'new-source'/relative;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(source/relative,target)
    archive=base/('source-'+source_sha[:16]+'.zip')
    with zipfile.ZipFile(archive,'x',compression=zipfile.ZIP_DEFLATED) as zipped:
        for relative,digest in source_hashes.items():
            assert gate.approved.f.sha(source/relative)==digest
            zipped.write(source/relative,relative)
    with zipfile.ZipFile(archive) as zipped:
        assert zipped.testzip() is None
    prior={}
    for path in sorted((root/'evidence/reliability').glob('RSG-0[12]/**/index.json')):
        if path.parent==packet:continue
        entries=json.loads(path.read_text())
        assert all(gate.approved.f.sha(path.parent/n)==sha for n,sha in entries.items())
        prior[path.relative_to(root).as_posix()]=gate.approved.f.sha(path)
    write(packet/'preserved-packets.json',prior)
    failures={}
    for path in sorted(base.glob('validation-*/progress.json')):
        value=json.loads(path.read_text())
        if value['status']=='FAIL':failures[path.relative_to(root).as_posix()]=value
    for path in sorted(base.glob('storage-*/result.json')):
        value=json.loads(path.read_text())
        if value['status']!='PASS_LOCAL_PREPARATION_REPLACEMENT_STORAGE':failures[path.relative_to(root).as_posix()]=value
    write(packet/'preserved-failures.json',failures)
    verdict={'status':'PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'source_sha256':source_sha,'source_files':len(source_hashes),'changed_existing_source_files':changed,
        'source_archive':archive.relative_to(root).as_posix(),'source_archive_sha256':gate.approved.f.sha(archive),
        'rust_tests_passed':tests,'storage_checks_passed':len(storage[1]['facts']),
        'offline_orchestration_tests_passed':offline[1]['tests_run'],
        'normal_api_runtime':'PASS_LOCAL_SCHEMA69_AND_ROLE_DENIAL',
        'restricted_financial_regression':'PASS_SIMULATED_LOCAL_ONLY','frontend_and_api_contract_source_unchanged':True,
        'accepted_root_source_unchanged':True,'provider_calls_during_repair':0,'ssh_sessions_during_repair':0,
        'wallets_created':0,'deployed':False,'pushed':False,'rsg02':'IN_PROGRESS_NOT_COMPLETE',
        'limitations':['Local Windows Rust and disposable PostgreSQL; no new Linux release image or hosted migration acceptance.',
          'No genuine customer passkey, wallet creation, signing or funded-provider acceptance.',
          'No capacity/soak/reliability certification attributed to this new source.',
          'The network-selector correction is offline-only; a future staging executor requires review.']}
    write(packet/'verdict.json',verdict)
    ignored=re.findall(r'^test (.*?) \.\.\. ignored(?:, (.*))?$',logs,re.M)
    write(packet/'default-suite-ignored.json',ignored)
    report=f'''# Unused wallet preparation: local repair result

**PASS for the executed local repair scope. RSG-02 remains IN PROGRESS.**

The founder approved this local-only repair after enrollment eligibility was saved
but setup failed before any new enrollment, passkey request or wallet-creation
guard. The old 15-minute preparation expired at 02:23:40 Lagos on 23 November.
Its expiry and original records have not been extended or reset.

## Implemented behavior

Migration 69 and a disabled-by-default, private staging operator command permit
one audited replacement for that exact unused preparation. They require an
expired old scope, fresh closure evidence, fresh conclusive provider evidence,
and fresh attributed founder approval. Any old enrollment, intent, creation guard,
wallet, resolution or uncertain dispatch blocks replacement. Tenant locks and
unique constraints admit only one competing request. Abandonment and its exact
replacement approval must commit together; an interrupted transaction rolls back
both. Old scope enrollment, arming and dispatch are denied after abandonment.

No public endpoint, signing authority, export permission, funds authority or real
account grant was added. Runtime cannot write the new operator records.

The offline orchestration correction selects the verified internal Postgres
network. Its tested preflight requires the expected role/schema, frontend handoff,
runtime-only watchdog, paused workers, fresh founder MFA and actual browser focus
before a future scope is issued. A future external executor must collect genuine
observations and be reviewed separately; these offline tests are not live proof.

## Final source and executed evidence

- Candidate source/compile-input fingerprint: `{source_sha}` ({len(source_hashes)} files).
- Accepted root source remains `{gate.approved.f.adapter.SOURCE}`; it was not merged or changed.
- {tests} default Rust tests passed; {len(ignored)} default-suite specialized cases remain explicitly ignored there. The separate restricted financial harness passed its executed case.
- Clippy with warnings denied, normal API/worker feature boundary, actual native route mapping and device-helper tests passed.
- {len(storage[1]['facts'])} disposable PostgreSQL migration, concurrency, failure and actual-role checks passed.
- {offline[1]['tests_run']} offline orchestration tests passed.
- Actual local Windows API startup and schema-69 role denial passed, using synthetic data and loopback HTTP.
- Simulated wallet/payment/billing workflows passed with the restricted runtime role. This is not genuine provider-funded acceptance.

[Evidence packet](../../{packet.relative_to(root).as_posix()}/verdict.json).
[Reviewable source changes](../../{packet.relative_to(root).as_posix()}/source.patch).
Source archive: `{archive.relative_to(root).as_posix()}`; SHA-256 `{verdict['source_archive_sha256']}`.

## Limitations and next review

The deployed backend remains schema 68 with its reviewed image. This local repair
has no new Linux release image or hosted migration acceptance yet. The approved
Lovable frontend source `c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03`
remains the separately deployed frontend; the backend snapshot is not authority
to replace that UI.

No provider calls, SSH, deployment, push, wallet creation, device prompt or funds
operation occurred during this repair. The earlier UI rollout and eligibility
observation are separate historical approved actions. Wallet ownership, genuine
signing and funded acceptance remain NOT TESTED. Other RSG-02 financial/provider,
hosted reliability and production gates remain open. No capacity or soak result
has been attributed to this source.

Next: review this tested local repair, prepare its exact Linux release and staging
rollout controls, then obtain the separately required external approvals. Do not
reuse the consumed observation budget or retry the old failed enrollment command.
'''
    public_report=root/'docs/rsg02/PREPARATION-REPLACEMENT-LOCAL-RESULTS.md'
    with public_report.open('x',encoding='utf-8',newline='\n') as output:output.write(report)
    (packet/'report.md').write_text(report,encoding='utf-8',newline='\n')
    write(packet/'index.json',{p.relative_to(packet).as_posix():gate.approved.f.sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    (packet/'index.sha256').write_text(gate.approved.f.sha(packet/'index.json')+'  index.json\n',encoding='ascii')
    assert all(gate.approved.f.sha(packet/name)==digest for name,digest in json.loads((packet/'index.json').read_text()).items())
    assert gate.manifest()==source_hashes and gate.approved.f.sources()==original
    write(root/'docs/rsg02/preparation-replacement-local-result.json',{**verdict,'packet':packet.relative_to(root).as_posix(),'index_sha256':gate.approved.f.sha(packet/'index.json')})
    for path in packet.rglob('*'):
        if path.is_file():path.chmod(stat.S_IREAD)
    archive.chmod(stat.S_IREAD)
    print(json.dumps({'status':verdict['status'],'packet':str(packet),'tests':tests,'storage':len(storage[1]['facts'])}),flush=True)

if __name__=='__main__':main()
