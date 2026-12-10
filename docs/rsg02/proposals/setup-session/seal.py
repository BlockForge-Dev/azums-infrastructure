"""Seal actual local gates, including explicit cached-test provenance. Inert import."""
import argparse,datetime,hashlib,json,re,shutil,uuid,zipfile
from pathlib import Path
import release,rollout


def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def read(path):return json.loads(path.read_text(encoding='utf-8'))


def main(folder,controls):
    assert folder.resolve().is_relative_to(release.BASE) and controls.resolve().is_relative_to(release.BASE)
    source=release.approved.f.fingerprint(release.manifest());assert source==rollout.SOURCE
    from acceptance import validate
    execution=read(controls/'result.json');validate(execution)
    built=read(folder/'result.json');runtime=read(folder/'linux-runtime-result.json');portable=read(folder/'portable-load-proof.json');image=read(folder/'accepted-image.json')
    assert built['status']=='BUILT_PENDING_RUNTIME_REVIEW' and built['source_unchanged'] and built['source_sha256']==source
    assert runtime['status']=='PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP' and runtime['source_sha256']==source
    assert runtime['application_startup_deadline_seconds']==20 and runtime['actual_http_deadline_ms']==1000
    assert len(runtime['underlying_check']['facts'])==24 and all(x['status']=='PASS' for x in runtime['underlying_check']['facts'])
    assert portable['status']=='PASS_LOCAL_NATIVE_PORTABLE_IMAGE_LOAD' and portable['source_sha256']==source
    assert image['status']=='PASS_LOCAL_NATIVE_LINUX_ARTIFACT_AND_RUNTIME_ONLY' and image['source_sha256']==source
    storage_matches=[p for p in sorted(release.BASE.glob('storage-*/result.json')) if read(p).get('status')=='PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' and read(p).get('source_sha256')==source]
    assert storage_matches,'Final source-bound storage run required'
    storage_path=storage_matches[-1];storage=read(storage_path)
    assert storage['status']=='PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' and len(storage['facts'])==74
    assert all(x['status']=='PASS' for x in storage['facts']) and storage['source_sha256']==source and storage['source_unchanged']
    projections=[]
    for path in sorted(release.BASE.glob('snapshot-proof-*/result.json')):
        record=read(path)
        if record['status']=='PASS_ACTUAL_ISOLATED_SCHEMA74_ROLLOUT_PROJECTION' and record['source_sha256']==source and record['rollout_remote_sha256']==hashlib.sha256(rollout.remote_source().encode()).hexdigest():projections.append(path)
    assert projections,'Actual source-bound SQL snapshot proof required'
    assert sha(release.ROOT/image['archive'])==image['archive_sha256'] and sha(release.ROOT/image['runtime_proof'])==image['runtime_proof_sha256']
    resources=read(folder/'resource-measurements.json');assert resources['stop_reason'] is None
    prior=release.BASE/'linux-943ecdab33be-4932f31f'
    prior_log=(prior/'build.log').read_text(encoding='utf-8');new_log=(folder/'build.log').read_text(encoding='utf-8')
    passed=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',prior_log)))
    assert passed==309 and 'test result: FAILED' not in prior_log and '#22 DONE ' in prior_log
    assert re.search(r'#[0-9]+ \[build 13/15\] RUN .*cargo test[^\n]+\n#[0-9]+ CACHED',new_log)
    old_checkpoint=read(prior/'checkpoint.json');new_checkpoint=read(folder/'checkpoint.json')
    assert old_checkpoint['source_sha256']==new_checkpoint['source_sha256']==source
    assert old_checkpoint['build_inputs']==new_checkpoint['build_inputs']
    assert old_checkpoint['source_hashes']==new_checkpoint['source_hashes']==release.manifest()
    provenance={'status':'PASS_IDENTICAL_SOURCE_CACHED_RUST_TEST_STAGE','rust_tests':passed,
      'test_log':(prior/'build.log').relative_to(release.ROOT).as_posix(),'settled_test_log_sha256':sha(prior/'build.log'),
      'original_controller_result':read(prior/'result.json'),
      'original_controller_log_hash_matches_settled_log':read(prior/'result.json')['log_sha256']==sha(prior/'build.log'),
      'limitation':'The first 40-minute build controller timed out after all Rust tests passed. Killing only its Docker client left its owned buildx child running until explicitly stopped. The original failed result is retained; the settled log is sealed separately. The new controller kills the owned process tree and its actual isolated timeout proof passed.',
      'checkpoint_inputs_identical':True,'new_test_stage_cached':True,'new_build_passed':True,
      'tests_reexecuted_in_cached_build':False,'source_sha256':source}
    process_records=[p for p in release.BASE.glob('owned-process-tree-proof-*/result.json') if read(p)['status']=='PASS_ACTUAL_OWNED_PROCESS_TREE_TIMEOUT']
    assert process_records
    packet=release.ROOT/'evidence/reliability/RSG-02/2026-11-24'/('bounded-wallet-setup-'+source[:12]+'-'+uuid.uuid4().hex[:8]);packet.mkdir(parents=True)
    sources={'accepted-image.json':folder/'accepted-image.json','portable-load-proof.json':folder/'portable-load-proof.json',
      'rust-build-result.json':folder/'result.json','rust-build.log':folder/'build.log','rust-tests-settled-prior.log':prior/'build.log',
      'prior-build-result.json':prior/'result.json','prior-build-resource-measurements.json':prior/'resource-measurements.json',
      'secret-scan.log':folder/'secret-scan.log','runtime-result.json':folder/'linux-runtime-result.json',
      'resource-measurements.json':folder/'resource-measurements.json','storage-result.json':storage_path,
      'snapshot-proof.json':projections[-1],'process-tree-proof.json':process_records[-1],
      'source-input-hashes.json':release.BASE/'source-hashes.json','execution-controls.json':controls/'result.json','execution-tests.log':controls/'tests.log',
      'policy.md':release.ROOT/'docs/rsg02/BOUNDED-WALLET-SETUP-POLICY.md','scope.json':release.HERE/'scope.json'}
    for name,path in sources.items():shutil.copyfile(path,packet/name)
    release.save(packet/'cached-rust-test-provenance.json',provenance)
    report={'status':'PASS_LOCAL_BOUNDED_WALLET_SETUP_REPAIR_ONLY','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),
      'source_sha256':source,'rust_tests':309,'rust_test_stage_cached_with_identical_input_proof':True,'sql_checks':74,
      'controller_tests':execution['tests_run'],'actual_cleanup_subprocess_proof':True,'actual_snapshot_checks':4,
      'actual_linux_runtime_checks':24,'runtime_image_id':portable['portable_loaded_image_id'],
      'source_inputs':len(release.manifest()),'resource_measurements':resources,
      'provider_queries_during_local_gates':0,'ssh_sessions_during_local_gates':0,'wallet_created':False,'ownership_accepted':False,
      'rsg02_complete':False,'production_ready':False,
      'remaining':['New exact bounded-preparation execution decision; previous approval explicitly forbids third window',
        'Fresh encrypted staging backup and isolated actual-data restore proof','Reviewed schema73-to74 API-only staging rollout',
        'Fresh original-attempt reconciliation','One real native device-approved unfunded creation','Provider customer-only root and both accounts readback','Saved customer passkey possession proof'],
      'limitations':['These gates certify the local repair only, not real provider acceptance or production reliability.',
        'Any reservation or uncertain provider result blocks later preparations; no automatic creation retry.',
        'Provider reconciliation is one bounded command; pending or incomplete evidence remains held.'],
      'preserved_failures':['cleanup case-root mismatch on the real unused schema73 attempt',
        'original local build deadline and owned child overrun','initial SQL fixture watchdog identifier error','initial cleanup fixture expiry-margin failure']}
    release.save(packet/'report.json',report)
    sourcezip=release.BASE/('source-'+source[:16]+'-'+uuid.uuid4().hex[:8]+'.zip')
    with zipfile.ZipFile(sourcezip,'x',zipfile.ZIP_DEFLATED) as archive:
        for name in release.manifest():archive.write(release.SOURCE/name,name)
    release.save(packet/'source-archive.json',{'path':sourcezip.relative_to(release.ROOT).as_posix(),'sha256':sha(sourcezip),'source_sha256':source})
    index={p.name:sha(p) for p in sorted(packet.iterdir()) if p.is_file()};release.save(packet/'index.json',index)
    pointer={'status':report['status'],'packet':packet.relative_to(release.ROOT).as_posix(),'index_sha256':sha(packet/'index.json'),'source_sha256':source}
    release.save(release.ROOT/'docs/rsg02/bounded-setup-artifact-packet.json',pointer)
    print(json.dumps(pointer))

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=Path);parser.add_argument('controls',type=Path);args=parser.parse_args();main(args.folder,args.controls)
