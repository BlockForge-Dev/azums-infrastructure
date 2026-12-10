"""Seal source-bound local wallet foundation evidence. Never contact a provider/host."""
import datetime, hashlib, json, re, shutil, stat, sys, zipfile
from collections import Counter
from urllib.parse import urlsplit
from pathlib import Path
ROOT=Path.cwd().resolve(); BASE=Path(__file__).resolve().parent
sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import fingerprint, sha, write
SOURCE='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'

def main(linux_name):
    gate=BASE/'activation-local-089a9edacb'; candidate=BASE/'wallet-linux-3658a04bb63d'
    linux=BASE/linux_name
    assert linux.parent==BASE
    manifest=json.loads((gate/'source-hashes.json').read_text())
    assert fingerprint(manifest)==SOURCE and len(manifest)==874 and sources()==manifest
    result=json.loads((gate/'complete.json').read_text())
    assert result['status']=='PASS_WALLET_ACTIVATION_LOCAL_PREREQUISITES' and result['source_sha256']==SOURCE
    assert len(result['stages'])==9
    for stage in result['stages']:
        assert stage['exit_code']==0 and stage['source_unchanged']
        assert sha(gate/(stage['stage']+'.log'))==stage['log_sha256']
    windows_counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed;', (gate/'rust_tests.log').read_text())
    assert sum(int(n) for n,_ in windows_counts)==292 and all(int(n)==0 for _,n in windows_counts)
    exclusions=re.findall(r'^test (.*?) \.\.\. ignored, (.*)$',(gate/'rust_tests.log').read_text(),re.M)
    assert len(exclusions)==5
    helper=(gate/'device_helper.log').read_text()
    assert re.search(r'(?m)^.*\bpass 14$',helper) and re.search(r'(?m)^.*\bfail 0$',helper)
    sql=json.loads((BASE/'continuation-storage-3ce5f82224/validation.json').read_text())
    assert sql['status']=='PASS_LOCAL_CONTINUATION_AND_BOUNDED_NONACCEPTANCE_STORAGE'
    assert len(sql['facts'])==71
    assert Counter(x['status'] for x in sql['facts'])=={'PASS':14,'PASS_DENIED':54,'PASS_LOCAL_FIXTURE_ONLY':1,'PASS_DEFAULT_GRANTS_ONLY':1,'PASS_NO_WALLET_OR_DISPATCH':1}
    assert sql['operator_sha256']==sha(ROOT/'tools/check_wallet_continuation_storage.py')
    assert all(sha(ROOT/n)==h for n,h in sql['migration_sha256'].items())
    windows=json.loads((BASE/'database-authority-b5fb5489a9/validation.json').read_text())
    assert windows['status']=='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP' and len(windows['facts'])==20
    financial=json.loads((ROOT/'.local/commercial-qa/2c0dbb3c48a0/local-funded-validation.json').read_text())
    assert financial['status']=='PASS' and financial['real_provider_requests']==0 and not financial['genuine_provider_acceptance']
    assert financial['native_financial_workflows_under_restricted_runtime'] is True
    image=json.loads((candidate/'release-image.json').read_text())
    runtime=json.loads((linux/'validation.json').read_text())
    assert image['source_sha256']==SOURCE and image['source_unchanged'] and not image['deployed']
    assert runtime['status']=='PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP'
    assert runtime['source_sha256']==SOURCE and runtime['image_id']==image['image_id'] and runtime['linux_binary_sha256']==image['linux_binary_sha256']
    assert runtime['underlying_check']['status']=='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP'
    assert len(runtime['underlying_check']['facts'])==20 and all(x['status']=='PASS' for x in runtime['underlying_check']['facts'])
    assert runtime['network_internal'] and runtime['provider_requests']==0
    clone=json.loads((BASE/'retained-clone-authority-2489b3fb69/validation.json').read_text())
    assert clone['status']=='PASS_RETAINED_ACTUAL_COPY_MIGRATION_45_TO_68_RESTRICTED_AUTHORITY'
    assert clone['source_sha256']==SOURCE and clone['image_id']==image['image_id']
    assert clone['facts']['original_tables_verified']==171 and clone['facts']['all_original_column_values_unchanged']
    linux_counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed;', (candidate/'linux-build.log').read_text())
    assert sum(int(n) for n,_ in linux_counts)==292 and all(int(n)==0 for _,n in linux_counts)
    assert sha(ROOT/image['archive'])==image['archive_sha256']
    checkpoint=json.loads((candidate/'checkpoint.json').read_text())
    assert checkpoint['source_hashes']==manifest
    assert all(sha(candidate/'checkpoint'/n)==h for n,h in checkpoint['checkpoint_files_sha256'].items())
    previous={}
    for index in sorted((ROOT/'evidence/reliability').glob('RSG-0[12]/**/index.json')):
        assert sha(index)==index.with_name('index.sha256').read_text().split()[0]
        assert all(sha(index.parent/n)==h for n,h in json.loads(index.read_text()).items())
        previous[index.parent.relative_to(ROOT).as_posix()]=sha(index)
    assert len(previous)>=11
    archive=BASE/('wallet-authority-source-'+SOURCE[:16]+'.zip')
    assert not archive.exists()
    with zipfile.ZipFile(archive,'x',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for n,h in checkpoint['checkpoint_files_sha256'].items():
            raw=(candidate/'checkpoint'/n).read_bytes();assert hashlib.sha256(raw).hexdigest()==h
            info=zipfile.ZipInfo(n,date_time=(2026,11,22,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;z.writestr(info,raw)
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None and len(z.namelist())==len(checkpoint['checkpoint_files_sha256'])
        assert all(hashlib.sha256(z.read(n)).hexdigest()==h for n,h in checkpoint['checkpoint_files_sha256'].items())
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22'/('wallet-database-authority-'+SOURCE[:12]+'-final')
    assert not packet.exists();packet.mkdir(parents=True)
    def emit(n,v):
        dest=packet/n;dest.parent.mkdir(parents=True,exist_ok=True);write(dest,v)
    def copy(path,n):
        dest=packet/n;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(path,dest)
    emit('source-hashes.json',manifest);emit('checkpoint.json',checkpoint);emit('regression.json',result)
    emit('storage-concurrency.json',sql);emit('windows-startup.json',windows);emit('restricted-financial.json',financial)
    emit('linux-image.json',image);emit('linux-startup.json',runtime);emit('retained-actual-clone.json',clone);emit('preserved-packets.json',previous)
    for stage in result['stages']:copy(gate/(stage['stage']+'.log'),'logs/windows/'+stage['stage']+'.log')
    runs=list((linux/'shadow/.local/rsg02').glob('database-authority-*'));assert len(runs)==1
    for path in runs[0].iterdir():
        if path.is_file() and (path.suffix in ['.stdout','.stderr'] or path.name=='normal-api.log'):
            copy(path,'logs/linux-startup/'+path.name)
    for name in ['linux-build.log','oci-export.log','secret-scan.log','build-result.json','build-started.json','export-identity-check-failure.json']:
        copy(candidate/name,'logs/linux/'+name)
    for name in ['activation-local-61ccc09e4e','activation-local-d78859d721']:
        folder=BASE/name
        for leaf in ['validation.json','complete.json']:
            if (folder/leaf).exists():copy(folder/leaf,'preserved-failed-runs/'+name+'/'+leaf)
    for name in ['wallet-linux-2d229d0d370e','wallet-linux-ec1371e720ab','wallet-linux-c66b325cf220']:
        folder=BASE/name
        for leaf in ['build-result.json','superseded.json','secret-scan.log']:
            if (folder/leaf).exists():copy(folder/leaf,'preserved-failed-runs/'+name+'/'+leaf)
    failed_linux=BASE/'linux-authority-ab8c531d56'
    for leaf in ['validation.json','failure-diagnosis.json']:
        copy(failed_linux/leaf,'preserved-failed-runs/'+failed_linux.name+'/'+leaf)
    for path in (failed_linux/'shadow/.local/rsg02').glob('database-authority-*/validation.json'):
        copy(path,'preserved-failed-runs/'+failed_linux.name+'/underlying-validation.json')
    for name in ['original-wallet-policy-decision.json','approvals/original-wallet-policy-2026-11-22.md','DATABASE-AUTHORITY-IMPLEMENTATION.md','STAGING-WALLET-ROLLOUT-READONLY-APPROVAL.md','STAGING-WALLET-ROLLOUT-READONLY-RESULTS.md','STAGING-WALLET-ROLLOUT-PLAN.md','STAGING-WALLET-FOUNDATION-EXECUTION-APPROVAL.md','staging-wallet-rollout-inputs.json','WALLET-DATABASE-AUTHORITY-LOCAL-CLOSURE.md','proposals/staging-wallet-rollout/service_spec.py','proposals/staging-wallet-rollout/test_service_spec.py']:
        copy(ROOT/'docs/rsg02'/name,'docs/rsg02/'+name)
    copy(BASE/'wallet-rollout-readonly-20261122T111057Z.json','approved-readonly-staging-observation.json')
    for name in ['backup_adapter.py','test_backup_adapter.py']:
        copy(ROOT/'docs/rsg02/proposals/staging-wallet-rollout'/name,'docs/rsg02/proposals/staging-wallet-rollout/'+name)
    copy(BASE/'offline-rollout-tests.log','logs/offline-rollout-tests.log')
    for name in ['export-wallet-candidate.py','check-linux-authority.py','check-retained-clone-authority.py','seal-database-authority.py']:
        copy(BASE/name,'local-tooling/'+name)
    verdicts={
        'executed_local_wallet_foundation_functional_acceptance':'PASS_SCOPED',
        'financial_correctness_under_restricted_runtime':'PASS_EXECUTED_ISOLATED_SCENARIOS',
        'wallet_review_concurrency_safety':'PASS_EXECUTED_71_STORAGE_CHECKS',
        'locally_measured_scalability':'NOT_RERUN_IN_THIS_CHANGE',
        'long_run_stability':'NOT_RERUN_IN_THIS_CHANGE',
        'local_wallet_foundation_gate':'PASS',
        'complete_RSG02':'INCOMPLETE',
        'external_provider_wallet_acceptance':'NOT_EXECUTED',
        'hosted_wallet_activation':'HELD',
        'production_readiness':'NOT_ACCEPTED'}
    summary={'status':'PASS_SCOPED_LOCAL_DATABASE_AUTHORITY_NOT_DEPLOYED','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'source_sha256':SOURCE,'source_files':874,'checkpoint_commit':checkpoint['checkpoint_commit'],'image_id':image['image_id'],'oci_archive_sha256':image['archive_sha256'],'source_archive':archive.relative_to(ROOT).as_posix(),'source_archive_sha256':sha(archive),'rust_tests_each_platform':292,'unique_rust_tests':292,'special_harness_exclusions':exclusions,'commercial_harness_executed_separately':True,'windows_stages_passed':9,'storage_checks':71,'startup_checks_each_platform':20,'device_helper_tests':14,'service_spec_tests':4,'previous_packets_verified':len(previous),'verdicts':verdicts,'staging_read_sessions_this_turn':1,'new_real_provider_requests':0,'live_database_mutations':False,'deployed':False,'pushed':False,'real_wallets_created':0,'old_case':'HELD_UNKNOWN_UNCHANGED','limits':['Synthetic financial assets and isolated receivers are not external-provider acceptance.','Exact Linux image startup/migration checks use synthetic local records; a new real staging encrypted backup and restore is still required before live DDL.','Read-only staging evidence is a dated snapshot, not perpetual drift clearance.','Local image/checkpoint evidence does not authorize deployment or provider use.','No new capacity, soak or complete RSG-01/RSG-02 certification is claimed.','Database roles restrict the service principal, not host root or the existing database administrator.']}
    summary.update(offline_backup_guard_tests=7,retained_actual_copy_tables_verified=171)
    emit('manifest.json',summary)
    secrets=[]
    for path in (ROOT/'.local/provider-secrets').glob('*.json'):
        try:d=json.loads(path.read_text())
        except (ValueError,UnicodeError):continue
        for key in ['api_key','secret_key','private_key_pkcs8']:
            v=d.get(key)
            if isinstance(v,str) and len(v)>=20:secrets.append(v.encode())
    mail=ROOT/'.local/provider-secrets/zoho_sandbox_mailer_password'
    if mail.exists():secrets.append(mail.read_bytes().strip())
    for directory in [runs[0],BASE/'database-authority-b5fb5489a9']:
        for p in directory.iterdir():
            if not p.is_file():continue
            if p.name=='admin-password' or p.suffix=='.secret':secrets.append(p.read_bytes().strip())
            elif p.name.endswith('.url') or p.name.endswith('.url.linux'):
                value=urlsplit(p.read_text()).password
                if value:secrets.append(value.encode())
    assert secrets
    for path in packet.rglob('*'):
        if path.is_file():assert not any(v and v in path.read_bytes() for v in secrets),'known literal credential exposure'
    with zipfile.ZipFile(archive) as z:
        for n in z.namelist():assert not any(v and v in z.read(n) for v in secrets)
    emit('known-literal-secret-check.json',{'status':'PASS','scope':'Known locally stored provider/mail credential values only; not an independent security audit.','credential_values_emitted':False})
    emit('index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    (packet/'index.sha256').write_text(sha(packet/'index.json')+'  index.json\n',encoding='ascii')
    assert all(sha(packet/n)==h for n,h in json.loads((packet/'index.json').read_text()).items()) and sources()==manifest
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    handoff={**summary,'evidence_packet':packet.relative_to(ROOT).as_posix(),'index_sha256':sha(packet/'index.json')}
    write(ROOT/'docs/rsg02/wallet-database-authority-local-manifest.json',handoff)
    print(json.dumps({'status':summary['status'],'packet':handoff['evidence_packet'],'index_sha256':handoff['index_sha256'],'artifacts':len(json.loads((packet/'index.json').read_text()))},indent=2),flush=True)

if __name__=='__main__':main(sys.argv[1])
