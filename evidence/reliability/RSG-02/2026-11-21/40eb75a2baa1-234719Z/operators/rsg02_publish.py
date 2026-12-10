"""Bind measured local RSG-02 release evidence. Never deploys or contacts providers."""
from pathlib import Path
import argparse,datetime,hashlib,json,re,shutil,stat
from rsg02_release import ROOT,PACKET,ACCEPTED,sha,write,fingerprint
def main(folder,seal):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    ident=json.loads((folder/'checkpoint.json').read_text());checkpoint=folder/'checkpoint'
    assert all(sha(checkpoint/n)==h for n,h in ident['checkpoint_files_sha256'].items())
    accepted=json.loads((PACKET/'source-hashes.json').read_text());assert fingerprint(accepted)==ACCEPTED
    assert all(sha(ROOT/n)==h for n,h in accepted.items()),'accepted source changed'
    old=json.loads((PACKET/'index.json').read_text());assert all(sha(PACKET/n)==h for n,h in old.items())
    assert sha(PACKET/'index.json')==(PACKET/'index.sha256').read_text().split()[0]
    def load(name):
        p=folder/name;return json.loads(p.read_text(encoding='utf-8-sig')) if p.is_file() else None
    results=load('release-checks.json') or {};stages={s['stage']:s for s in results.get('stages',[])}
    front=load('frontend-artifact.json');oci_front=load('frontend-oci-validation.json');win=load('windows-rust-correction.json')
    back=load('backend-image.json');oci_back=load('backend-oci-validation.json');exposure=load('artifact-secret-check.json')
    sdk=load('sdk-typecheck-result.json')
    runtimes=sorted(folder.glob('runtime-*/validation.json'),key=lambda p:p.stat().st_mtime);runtime=json.loads(runtimes[-1].read_text()) if runtimes else None
    runtime_log=folder/'frontend-runtime-correction.log'
    front_runtime=None
    if runtime_log.exists():
        lines=runtime_log.read_text().splitlines()
        for line in lines:
            if line.startswith('{'):front_runtime=json.loads(line)
    gates={
        'accepted_source_and_git_archive':ident['git_archive_verified_files']==len(ident['checkpoint_files_sha256']),
        'typescript':stages.get('typescript',{}).get('exit_code')==0,
        'frontend_contract_tests':bool(front and front.get('test_disposition',{}).get('initial_passed')==164 and front['test_disposition'].get('corrected_case_passed')==1 and front['test_disposition'].get('skipped')==0),
        'frontend_lint':stages.get('frontend_lint',{}).get('exit_code')==0,
        'frontend_build':stages.get('frontend_build',{}).get('exit_code')==0,
        'frontend_image_runtime':bool(front_runtime and front_runtime['status']=='PASS_ISOLATED_LINUX_PRESENTATION_RUNTIME'),
        'frontend_portable_oci':bool(oci_front and oci_front['status']=='PASS_OCI_DESCRIPTOR_AND_BLOB_READBACK'),
        'windows_rust_and_normal_feature_boundary':bool(win and win['status']=='PASS'),
        'native_route_contract':stages.get('native_route_contract',{}).get('exit_code')==0,
        'typescript_sdk':bool(sdk and sdk['status']=='PASS'),
        'linux_backend_image':bool(back and back.get('exit_code')==0),
        'backend_portable_oci':bool(oci_back and oci_back['status']=='PASS_OCI_DESCRIPTOR_AND_BLOB_READBACK'),
        'image_migration_and_financial_restore':bool(runtime and runtime['status']=='PASS_EXECUTED_LOCAL_IMAGE_AND_MIGRATION_CHECKS'),
        'known_provider_secrets_absent':bool(exposure and exposure['status']=='PASS_KNOWN_SECRET_EXPOSURE_CHECK' and exposure['backend_binary_checked']),
    }
    def rust_count(name):
        p=folder/name
        if not p.exists():return None
        matches=re.findall(r'test result: ok\. (\d+) passed; 0 failed',p.read_text(errors='replace'))
        return sum(int(n) for n in matches) if matches else None
    samples=folder/'build-resource-samples.jsonl';resources=None
    if samples.exists():
        data=[json.loads(n) for n in samples.read_text().splitlines()]
        first,last=data[0],data[-1];total=(last['cpu_kernel_100ns']+last['cpu_user_100ns'])-(first['cpu_kernel_100ns']+first['cpu_user_100ns'])
        idle=last['cpu_idle_100ns']-first['cpu_idle_100ns']
        resources={'samples':len(data),'first_utc':first['utc'],'last_utc':last['utc'],'host_ram_bytes':first['host_memory_total'],'minimum_available_ram_bytes':min(x['host_memory_available'] for x in data),'minimum_free_disk_bytes':min(x['disk_free_bytes'] for x in data),'shared_host_cpu_percent':round((1-idle/total)*100,2) if total else None,'scope':'sampled interval during build only; shared machine; not production capacity'}
    tools={p.relative_to(ROOT).as_posix():sha(p) for p in sorted((ROOT/'tools').glob('rsg02_*')) if p.is_file()}
    all_local=all(gates.values())
    manifest={'status':'CONDITIONAL_LOCAL_RELEASE_READY_FOR_EXTERNAL_INVENTORY' if all_local else 'LOCAL_RELEASE_IN_PROGRESS_OR_INCOMPLETE','operation':'RSG02-RC-'+ident['checkpoint_commit'][:12],'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'accepted_application_source_sha256':ACCEPTED,'base_commit':'1e011868d8198afb5e3aa5072ab49f6204822e16','release_checkpoint':ident,'local_gates':gates,'release_stages':results.get('stages',[]),'corrected_windows_results':win,'windows_rust_tests_passed':rust_count('rust_tests_msvc.log'),'frontend_test_disposition':front.get('test_disposition') if front else None,'frontend_build_content_sha256':front.get('content_sha256') if front else None,'frontend_loaded_image':load('frontend-image.json'),'frontend_portable_archive':oci_front,'frontend_runtime':front_runtime,'backend_image':back,'backend_portable_archive':oci_back,'migration_and_restore':runtime,'provider_local_audit':load('provider-local-audit.json'),'artifact_credential_check':exposure,'build_resource_samples':resources,'operator_source_sha256':tools,'operator_source_limit':'Post-checkpoint corrections are test/transport/operator tools; the accepted application and checkpoint build files remain byte-identical. Tool sources are separately sealed.','rsg01_source_files_reverified':len(accepted),'rsg01_packet_artifacts_reverified':len(old),'unverified_hosted_rollback':True,'provider_account_requests':0,'provider_credits_consumed':0,'real_money_operations':0,'vps_used':False,'deployed':False,'pushed':False,'production_approved':False,'full_rsg02_completed':False,'next_boundary':'Explicit read-only Hostinger inventory approval; no deployment/spending/signing authority.','limits':['No claim of bit-for-bit multi-host binary reproducibility.','Installed frontend dependency versions match Bun lock; transitive package files were not independently reinstalled.','Representative local schema upgrade and candidate restart are not older hosted-image rollback certification.','No genuine provider, hosted load, external HTTPS, design-partner, legal or independent security acceptance.']}
    docs=ROOT/'docs/rsg02';docs.mkdir(exist_ok=True)
    destination=None
    if seal:
        stamp=datetime.datetime.now(datetime.timezone.utc)
        destination=ROOT/'evidence/reliability/RSG-02'/stamp.strftime('%Y-%m-%d')/(ident['checkpoint_commit'][:12]+'-'+stamp.strftime('%H%M%SZ'))
        assert not destination.exists();manifest['sealed_packet']=destination.relative_to(ROOT).as_posix()
    write(docs/'release-manifest.json',manifest)
    handoff=load('handoff-checkpoint.json')
    if handoff:
        manifest['reviewed_handoff_checkpoint']=handoff
        write(docs/'release-manifest.json',manifest)
    if destination:
        destination.mkdir(parents=True)
        # Explicit safe outputs only. No secrets, financial dumps, private wire bodies,
        # compiler environment dumps, node_modules or image archives are published.
        safe=['checkpoint.json','source-review.json','frontend-dependencies.json','regression-test-inputs.json','release-checks.json','frontend-artifact.json','frontend-image.json','frontend-oci-validation.json','backend-image.json','backend-image-first-timeout.json','backend-oci-validation.json','windows-rust-correction.json','windows-rust-correction-timeout-1200.json','provider-local-audit.json','artifact-secret-check.json','cargo-vendor.json','build-resource-samples.jsonl','sdk-typecheck-result.json','compiler-cache-cleanup.json','accepted-vs-base-stat.txt']
        for n in safe:
            if (folder/n).exists():shutil.copyfile(folder/n,destination/n)
        for n in ['typescript','frontend_tests','frontend_lint','frontend_build','rust_tests','rust_tests_msvc','rust_tests_msvc-timeout-1200','normal_feature_boundary','normal_feature_boundary_msvc','native_route_contract','retained-fixture-correction','sdk-typecheck','frontend-image-build','frontend-oci-export','frontend-runtime','frontend-runtime-diagnostic','frontend-runtime-correction','backend-image-build','backend-oci-export']:
            p=folder/(n+'.log')
            if p.exists():shutil.copyfile(p,destination/p.name)
        write(destination/'accepted-application-source-hashes.json',accepted)
        if runtime:write(destination/'local-image-migration-results.json',runtime)
        (destination/'runtime-history').mkdir()
        for p in runtimes:shutil.copyfile(p,destination/'runtime-history'/(p.parent.name+'.json'))
        if handoff:shutil.copyfile(folder/'handoff-checkpoint.json',destination/'handoff-checkpoint.json')
        (destination/'operators').mkdir()
        for n in tools:shutil.copyfile(ROOT/n,destination/'operators'/Path(n).name)
        (destination/'reports').mkdir()
        for p in docs.glob('*'):
            if p.is_file():shutil.copyfile(p,destination/'reports'/p.name)
        (destination/'README.md').write_text('# RSG-02 local release preparation evidence\n\nStatus: '+manifest['status']+'\n\nThis packet does not certify genuine providers, hosted reliability or production. Accepted RSG-01 source and historical packet reverified. Image archives and synthetic private data remain private; digests and exact scope are recorded in reports/release-manifest.json.\n',encoding='utf-8')
        index={p.relative_to(destination).as_posix():sha(p) for p in sorted(destination.rglob('*')) if p.is_file()}
        write(destination/'index.json',index);(destination/'index.sha256').write_text(sha(destination/'index.json')+'  index.json\n')
        assert all(sha(destination/n)==h for n,h in index.items())
        for p in destination.rglob('*'):
            if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps({'status':manifest['status'],'passing_local_gates':sum(gates.values()),'local_gates':len(gates),'missing_local_gates':[k for k,v in gates.items() if not v],'packet':str(destination.relative_to(ROOT)) if destination else None},indent=2),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);p.add_argument('--seal',action='store_true');a=p.parse_args();main(a.folder,a.seal)
