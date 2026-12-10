"""Seal local-only original-wallet recovery evidence; never activate it."""
import argparse,datetime,hashlib,json,re,shutil,stat,subprocess,sys,zipfile
from pathlib import Path
ROOT=Path.cwd().resolve();sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import fingerprint,sha,write
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960'

def main(rust_name,storage_name):
    rust=BASE/rust_name;storage=BASE/storage_name
    assert rust.is_relative_to(BASE) and storage.is_relative_to(BASE)
    manifest=json.loads((rust/'source-hashes.json').read_text())
    assert sources()==manifest,'source changed after validation'
    result=json.loads((rust/'complete.json').read_text())
    assert result['status']=='PASS_FINAL_SOURCE_RUST_AND_BOUNDARIES' and result['source_sha256']==fingerprint(manifest)
    assert len(result['stages'])==6 and all(s['exit_code']==0 and s['source_unchanged'] for s in result['stages'])
    for s in result['stages']:assert sha(rust/(s['stage']+'.log'))==s['log_sha256']
    sql=json.loads((storage/'validation.json').read_text())
    assert sql['status']=='PASS_LOCAL_CONTINUATION_AND_BOUNDED_NONACCEPTANCE_STORAGE' and len(sql['facts'])==63
    assert sql['operator_sha256']==sha(ROOT/'tools/check_wallet_continuation_storage.py')
    assert all(sha(ROOT/p)==h for p,h in sql['migration_sha256'].items())
    counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed;', (rust/'rust_tests.log').read_text())
    assert counts and all(int(f)==0 for _,f in counts)
    rust_count=sum(int(p) for p,_ in counts)
    ignored=re.findall(r'^test (.*?) \.\.\. ignored, (.*)$',(rust/'rust_tests.log').read_text(),re.M)
    assert len(ignored)==5
    helper=(rust/'device_helper.log').read_text()
    assert re.search(r'(?m)^.*\bpass 14$',helper) and re.search(r'(?m)^.*\bfail 0$',helper)
    qa=re.findall(r'"qa_run":\s*"([a-f0-9]{12})"',(rust/'local_financial_workflows.log').read_text());assert len(qa)==1
    financial=json.loads((ROOT/'.local/commercial-qa'/qa[0]/'local-funded-validation.json').read_text())
    assert financial['status']=='PASS' and financial['real_provider_requests']==0 and not financial['genuine_provider_acceptance']
    previous={}
    for index in sorted((ROOT/'evidence/reliability').glob('RSG-0[12]/**/index.json')):
        assert sha(index)==index.with_name('index.sha256').read_text().split()[0]
        assert all(sha(index.parent/p)==h for p,h in json.loads(index.read_text()).items())
        previous[index.parent.relative_to(ROOT).as_posix()]=sha(index)
    assert len(previous)>=10
    prior=json.loads((BASE/'continuation-rust-5a73d4654f/source-hashes.json').read_text())
    changed=sorted(p for p in set(prior)|set(manifest) if prior.get(p)!=manifest.get(p))
    assert 'migrations/0068_original_request_nonacceptance.sql' in changed
    assert 'crates/identity/src/wallet_continuation/request_window.rs' in changed
    assert 'apps/api/src/main.rs' not in changed and not any(p.startswith('apps/web/') for p in changed)
    archive=BASE/('bounded-original-source-'+fingerprint(manifest)[:16]+'.zip')
    if not archive.exists():
        with zipfile.ZipFile(archive,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
            for name,h in manifest.items():
                raw=(ROOT/name).read_bytes();assert hashlib.sha256(raw).hexdigest()==h
                info=zipfile.ZipInfo(name,date_time=(2026,11,22,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;z.writestr(info,raw)
    with zipfile.ZipFile(archive) as z:assert z.testzip() is None and all(hashlib.sha256(z.read(p)).hexdigest()==h for p,h in manifest.items())
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22'/('wallet-bounded-request-'+fingerprint(manifest)[:12]+'-final');assert not packet.exists();packet.mkdir(parents=True)
    def emit(name,data):
        target=packet/name;target.parent.mkdir(parents=True,exist_ok=True);write(target,data)
    emit('source-hashes.json',manifest);emit('rust-regression.json',result);emit('storage-concurrency.json',sql);emit('isolated-financial-workflows.json',financial);emit('preserved-packets.json',previous)
    emit('prior-storage-success.json',json.loads((BASE/'continuation-storage-4f5359eb51/validation.json').read_text()))
    emit('preserved-storage-bootstrap-failure.json',json.loads((BASE/'continuation-storage-f55aa100ba/validation.json').read_text()))
    for folder in sorted(BASE.glob('continuation-rust-*')):
        if folder==rust or not (folder/'validation.json').is_file():continue
        v=json.loads((folder/'validation.json').read_text())
        if v.get('status')=='FAIL' and v.get('source_sha256')==fingerprint(manifest):
            emit('failed-runs/'+folder.name+'.json',v)
            for stage in v['stages']:
                original_log=folder/(stage['stage']+'.log');assert sha(original_log)==stage['log_sha256']
                dest=packet/'failed-runs'/(folder.name+'-'+stage['stage']+'.log');shutil.copyfile(original_log,dest)
    for name in changed:
        if name in manifest:
            dest=packet/'source'/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/name,dest);assert sha(dest)==manifest[name]
    for s in result['stages']:
        dest=packet/'logs'/(s['stage']+'.log');dest.parent.mkdir(exist_ok=True);shutil.copyfile(rust/(s['stage']+'.log'),dest)
    for name in ['ORIGINAL-WALLET-LOCAL-CLOSURE.md','ORIGINAL-WALLET-ACTIVATION-REVIEW.md','WALLET-ORIGINAL-READBACK-RESULTS.md','proposals/bounded-original-request-v2/README.md','proposals/non-submission-closure-v1/README.md','proposals/non-submission-closure-v1/dispatcher-bound-proof.json','proposals/non-submission-closure-v1/audit_dispatcher.mjs','proposals/non-submission-closure-v1/historical-dispatcher.mjs','TURNKEY-ORIGINAL-CASE-SUPPORT-APPROVAL.md']:
        dest=packet/'docs/rsg02'/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/'docs/rsg02'/name,dest)
    shutil.copyfile(Path(__file__),packet/'seal-local-packet.py')
    emit('packaging-recovery.json',{'initial_failure':'Missing nested failed-runs directory in the local sealer; all application gates had already passed.','initial_sealer_sha256':sha(BASE/'seal-original-wallet-local.failed-v1.py'),'unsealed_partial_directory':'evidence/reliability/RSG-02/2026-11-22/wallet-bounded-request-699fd20fd9d4','fix':'Create nested metadata directories; preserve partial output; verify and reuse the identical source archive; seal a new final directory.','application_test_source_changed':False})
    shutil.copyfile(BASE/'seal-original-wallet-local.failed-v1.py',packet/'seal-local-packet.failed-v1.py')
    summary={'operation':'RSG02-ORIGINAL-WALLET-LOCAL-RECONCILIATION-20261122','status':'PASS_EXECUTED_LOCAL_REPAIR_ONLY_NOT_ACTIVATED','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'git_base':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'source_sha256':fingerprint(manifest),'source_files':len(manifest),'source_archive':archive.relative_to(ROOT).as_posix(),'source_archive_sha256':sha(archive),'changed_since_accepted_continuation':changed,'rust_tests_passed':rust_count,'special_harness_exclusions':ignored,'storage_checks_passed':len(sql['facts']),'device_helper_tests_passed':14,'regression_stages_passed':6,'simulated_financial_validation':financial,'previous_packets_verified_unchanged':len(previous),'new_real_provider_requests':0,'vps_used':False,'live_databases_changed':False,'real_wallets_created':0,'real_device_prompts_opened':0,'pushed':False,'deployed':False,'images_rebuilt':False,'actual_original_case':'HELD_NO_LIVE_DISPOSITION_OR_CREATION','real_activation_authorized':False,'owner_past_nonapproval_asserted':False,'email_path_stopped':True,'external_acceptance':'NOT_EXECUTED','hosted_production_readiness':'BLOCKED','limits':['Windows offline Rust and isolated PostgreSQL; no Linux image rebuild.','No customer ownership, genuine provider disposition or financial execution.','Review of provider inventory/dispatcher assumptions and fresh provider budget still required.','Staging ordinary-service/operator role and SQLx startup privilege separation remain unresolved.','No new capacity, soak, recovery-drill or production-certification claim.']}
    emit('manifest.json',summary)
    secrets=[]
    for path in (ROOT/'.local/provider-secrets').glob('*.json'):
        try:d=json.loads(path.read_text())
        except (ValueError,UnicodeError):continue
        for field in ['api_key','secret_key','private_key_pkcs8']:
            value=d.get(field)
            if isinstance(value,str) and len(value)>=20:secrets.append(value.encode())
    mail=ROOT/'.local/provider-secrets/zoho_sandbox_mailer_password'
    if mail.exists():
        raw=mail.read_bytes().strip()
        if len(raw)>=12:secrets.append(raw)
    assert secrets
    scanned=0
    for p in packet.rglob('*'):
        if p.is_file():
            raw=p.read_bytes();assert not any(value in raw for value in secrets),'known credential exposure';scanned+=1
    with zipfile.ZipFile(archive) as z:
        for p in z.namelist():assert not any(value in z.read(p) for value in secrets),'known source credential exposure'
    emit('known-secret-exposure-check.json',{'status':'PASS_KNOWN_LITERAL_SECRET_CHECK','packet_files_scanned':scanned,'source_archive_members_scanned':len(manifest),'credential_values_emitted':False,'limit':'Literal known local provider/mail values only; not an independent security audit.'})
    emit('index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    (packet/'index.sha256').write_text(sha(packet/'index.json')+'  index.json\n',encoding='ascii')
    assert all(sha(packet/p)==h for p,h in json.loads((packet/'index.json').read_text()).items()) and sources()==manifest
    write(ROOT/'docs/rsg02/original-wallet-local-manifest.json',{**summary,'evidence_packet':packet.relative_to(ROOT).as_posix(),'index_sha256':sha(packet/'index.json')})
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps({'status':summary['status'],'source_sha256':fingerprint(manifest),'rust_tests':rust_count,'storage_checks':len(sql['facts']),'previous_packets_verified':len(previous),'packet':packet.relative_to(ROOT).as_posix(),'artifacts':len(json.loads((packet/'index.json').read_text())),'index_sha256':sha(packet/'index.json')}),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('rust_name');p.add_argument('storage_name');a=p.parse_args();main(a.rust_name,a.storage_name)
