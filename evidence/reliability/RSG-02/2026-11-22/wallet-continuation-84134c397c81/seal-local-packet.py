"""Seal the approved local-only continuation repair; no network or Git mutations."""
import datetime,hashlib,json,re,shutil,stat,sys,zipfile
from pathlib import Path
ROOT=Path.cwd().resolve();sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import fingerprint,sha,write
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960'
RUST=BASE/'continuation-rust-5a73d4654f'
STORAGE=BASE/'continuation-storage-8bb3178d3f'
def main():
    manifest=json.loads((RUST/'source-hashes.json').read_text())
    assert sources()==manifest,'final source changed after validation'
    result=json.loads((RUST/'complete.json').read_text())
    assert result['status']=='PASS_FINAL_SOURCE_RUST_AND_BOUNDARIES'
    assert result['source_sha256']==fingerprint(manifest)
    assert len(result['stages'])==6 and all(s['exit_code']==0 and s['source_unchanged'] for s in result['stages'])
    for s in result['stages']:assert sha(RUST/(s['stage']+'.log'))==s['log_sha256']
    sql=json.loads((STORAGE/'validation.json').read_text())
    assert sql['status']=='PASS_LOCAL_CONTINUATION_STORAGE_AND_CONCURRENCY_ONLY'
    assert sql['operator_sha256']==sha(ROOT/'tools/check_wallet_continuation_storage.py')
    assert all(sha(ROOT/p)==h for p,h in sql['migration_sha256'].items())
    assert len(sql['facts'])==38
    counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed;', (RUST/'rust_tests.log').read_text())
    assert counts and all(int(f)==0 for _,f in counts)
    rust_count=sum(int(p) for p,_ in counts)
    ignored=re.findall(r'^test (.*?) \.\.\. ignored, (.*)$',(RUST/'rust_tests.log').read_text(),re.M)
    assert len(ignored)==5
    device=(RUST/'device_helper.log').read_text();assert re.search(r'(?m)^.*\bpass 12$',device) and re.search(r'(?m)^.*\bfail 0$',device)
    log=(RUST/'local_financial_workflows.log').read_text()
    qa=re.findall(r'"qa_run":\s*"([a-f0-9]{12})"',log);assert len(qa)==1
    financial=json.loads((ROOT/'.local/commercial-qa'/qa[0]/'local-funded-validation.json').read_text())
    assert financial['status']=='PASS' and financial['real_provider_requests']==0 and not financial['genuine_provider_acceptance']
    previous={}
    for packet in sorted((ROOT/'evidence/reliability').glob('RSG-0[12]/**/index.json')):
        idx=json.loads(packet.read_text());assert sha(packet)==packet.with_name('index.sha256').read_text().split()[0]
        assert all(sha(packet.parent/p)==h for p,h in idx.items())
        previous[packet.parent.relative_to(ROOT).as_posix()]=sha(packet)
    assert len(previous)>=7
    original=json.loads((ROOT/'evidence/reliability/RSG-01/2026-11-21/56d13ddd2f251780/source-hashes.json').read_text())
    changed=sorted(p for p,h in original.items() if manifest.get(p)!=h)
    expected=sorted(['crates/identity/src/lib.rs','crates/identity/src/manual_wallets.rs','crates/identity/src/native_wallets.rs','crates/identity/src/provider_oneoff.rs','crates/platform/src/lib.rs','crates/providers/src/turnkey.rs','tools/turnkey-oneoff-device.mjs','tools/turnkey-oneoff-device.test.mjs'])
    assert changed==expected,changed
    archive=BASE/('continuation-source-'+fingerprint(manifest)[:16]+'.zip')
    assert not archive.exists(),'never overwrite a source archive'
    with zipfile.ZipFile(archive,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for p,h in manifest.items():
            raw=(ROOT/p).read_bytes();assert hashlib.sha256(raw).hexdigest()==h
            info=zipfile.ZipInfo(p,date_time=(2026,11,22,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED
            z.writestr(info,raw)
    with zipfile.ZipFile(archive) as z:assert z.testzip() is None and all(hashlib.sha256(z.read(p)).hexdigest()==h for p,h in manifest.items())
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22'/('wallet-continuation-'+fingerprint(manifest)[:12])
    assert not packet.exists(),'never overwrite immutable evidence'
    packet.mkdir(parents=True)
    def emit(name,data):write(packet/name,data)
    emit('evidence-parser-adjustment.json',{'initial_failure':'Sealer expected TAP summary markers; Node emitted its spec reporter summary.','resolution':'Accepted the same line-ending pass 12 / fail 0 totals after verifying the successful source-bound stage and log hash.','application_or_test_source_changed':False})
    emit('source-hashes.json',manifest);emit('rust-regression.json',result);emit('storage-concurrency.json',sql)
    emit('isolated-financial-workflows.json',financial)
    emit('preserved-packets.json',previous)
    emit('preserved-interrupted-financial-run.json',{'validation':json.loads((BASE/'continuation-rust-a1da91b874/validation.json').read_text()),'qa_run':'200e6eac4654','observed_failure':'Manual Scope::load rejected the expired fixture at manual_wallets.rs:151 after a long local environment interruption.','rust_test_elapsed_seconds':4697.23,'fixture_scope_extended':False,'limit':'Configured subprocess deadline did not prevent wall-time overshoot during the interruption; no bounded wall-time performance claim.'})
    emit('preserved-bootstrap-timeout.json',{'run':'continuation-rust-379e2fe29c','status':'FAIL_COMPILER_ENVIRONMENT_BOOTSTRAP','timeout_seconds':30,'test_stage_started':False,'fix':'Bounded bootstrap allowance increased to 120 seconds; no application or financial test coverage change.'})
    emit('preserved-compilation-timeout.json',json.loads((BASE/'continuation-rust-84cd3c793f/validation.json').read_text()))
    emit('preserved-initial-failure.json',json.loads((BASE/'continuation-rust-d820ab2b05/validation.json').read_text()))
    copied=expected+['crates/identity/src/wallet_continuation.rs','crates/identity/src/wallet_continuation/tests.rs','migrations/0067_manual_wallet_continuations.sql','tools/check_wallet_continuation_storage.py','tools/check_wallet_continuation_rust.py']
    for p in copied:
        dest=packet/'source'/p;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/p,dest)
        assert sha(dest)==manifest[p]
    for p in ['WALLET-CONTINUATION-LOCAL-APPROVAL.md','WALLET-CONTINUATION-IMPLEMENTATION.md']:
        dest=packet/'docs/rsg02'/p;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/'docs/rsg02'/p,dest)
    shutil.copyfile(Path(__file__),packet/'seal-local-packet.py')
    summary={'operation':'RSG02-APPROVED-LOCAL-WALLET-CONTINUATION-20261122','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'approval_reply':'call_7d096d0a135a47a9b50e228d52b06df3','status':'PASS_EXECUTED_LOCAL_CONTINUATION_REPAIR_ONLY','git_base':__import__('subprocess').check_output(['git','rev-parse','HEAD'],text=True).strip(),'source_sha256':fingerprint(manifest),'source_files':len(manifest),'source_archive':archive.relative_to(ROOT).as_posix(),'source_archive_sha256':sha(archive),'changed_previously_accepted_files':changed,'rust_tests_passed':rust_count,'default_suite_special_harness_tests_ignored':ignored,'storage_checks_passed':len(sql['facts']),'device_helper_tests_passed':12,'regression_stages_passed':6,'simulated_financial_workflows':financial,'previous_packets_verified_unchanged':len(previous),'provider_requests':0,'vps_used':False,'live_databases_changed':False,'real_wallets_created':0,'real_device_prompts_opened':0,'provider_spend':0,'pushed':False,'deployed':False,'images_rebuilt':False,'actual_old_unknown_guard_continuation':'BLOCKED_ABSENCE_IS_NOT_CONCLUSIVE_NO_EFFECT','full_rsg02_acceptance':'IN_PROGRESS','production_ready':False,'limits':['Local Windows Rust and isolated PostgreSQL; not a Linux release rebuild.','No genuine provider reconciliation, customer ownership, signing or funded network acceptance.','Current hosted superuser role and runtime SQLx CREATE dependency remain unresolved.','Prior capacity/soak results remain historical; not rerun or attributed to this revision.']}
    emit('manifest.json',summary)
    emit('index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    (packet/'index.sha256').write_text(sha(packet/'index.json')+'  index.json\n',encoding='ascii')
    idx=json.loads((packet/'index.json').read_text());assert all(sha(packet/p)==h for p,h in idx.items())
    assert sources()==manifest
    write(ROOT/'docs/rsg02/wallet-continuation-manifest.json',{**summary,'evidence_packet':packet.relative_to(ROOT).as_posix(),'index_sha256':sha(packet/'index.json')})
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps({'status':summary['status'],'source_sha256':summary['source_sha256'],'rust_tests':rust_count,'storage_checks':len(sql['facts']),'packet':packet.relative_to(ROOT).as_posix(),'artifacts':len(idx),'index_sha256':sha(packet/'index.json')}),flush=True)
if __name__=='__main__':main()
