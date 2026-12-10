"""Seal local evidence only after all candidate gates pass. Never authorizes it."""
import argparse
import datetime
import hashlib
import json
import re
import shutil
import uuid
import zipfile
from pathlib import Path
import release


def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def read(path):return json.loads(path.read_text())


def main(folder,controls):
    assert folder.resolve().is_relative_to(release.BASE) and controls.resolve().is_relative_to(release.BASE)
    source=release.approved.f.fingerprint(release.manifest())
    assert source=='f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b'
    built=read(folder/'result.json');runtime=read(folder/'linux-runtime-result.json');portable=read(folder/'portable-load-proof.json')
    image=read(folder/'accepted-image.json');storage=read(release.BASE/'storage-92e2d2eeab/result.json')
    binding=read(release.BASE/'final-storage-source-binding.json');execution=read(controls/'result.json')
    assert built['status']=='BUILT_PENDING_RUNTIME_REVIEW' and built['source_unchanged'] and built['source_sha256']==source
    assert runtime['status']=='PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP' and runtime['source_sha256']==source
    assert runtime['application_startup_deadline_seconds']==20 and runtime['actual_http_deadline_ms']==1000
    assert portable['status']=='PASS_LOCAL_NATIVE_PORTABLE_IMAGE_LOAD' and portable['source_sha256']==source
    assert image['status']=='PASS_LOCAL_NATIVE_LINUX_ARTIFACT_AND_RUNTIME_ONLY' and image['source_sha256']==source
    assert storage['status']=='PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' and len(storage['facts'])==52
    assert all(f['status']=='PASS' for f in storage['facts'])
    assert binding['source_sha256']==source and binding['all_sql_and_native_admission_inputs_byte_identical']
    assert execution['status']=='PASS_LOCAL_SCHEMA73_EXECUTION_CONTROLS_ONLY' and execution['failures']==execution['errors']==0
    assert all(sha(release.HERE/name)==value for name,value in execution['helper_hashes'].items())
    assert all(sha(release.OLD_HERE/name)==value for name,value in execution['inherited_helper_hashes'].items())
    assert sha(release.ROOT/image['archive'])==image['archive_sha256']
    assert sha(release.ROOT/image['runtime_proof'])==image['runtime_proof_sha256']
    passed=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',(folder/'build.log').read_text())))
    assert passed==309
    resources=read(folder/'resource-measurements.json');assert resources['stop_reason'] is None
    stamp=datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')
    packet=release.ROOT/'evidence/reliability/RSG-02/2026-11-24'/('unused-native-preparation-'+source[:12]+'-'+uuid.uuid4().hex[:8])
    packet.mkdir(parents=True)
    sources={
      'accepted-image.json':folder/'accepted-image.json','portable-load-proof.json':folder/'portable-load-proof.json',
      'rust-build-result.json':folder/'result.json','rust-build.log':folder/'build.log','secret-scan.log':folder/'secret-scan.log',
      'runtime-result.json':folder/'linux-runtime-result.json','resource-measurements.json':folder/'resource-measurements.json',
      'storage-result.json':release.BASE/'storage-92e2d2eeab/result.json','storage-final-source-binding.json':release.BASE/'final-storage-source-binding.json',
      'source-input-hashes.json':release.BASE/'source-hashes.json','execution-controls.json':controls/'result.json','execution-tests.log':controls/'tests.log',
      'policy.md':release.ROOT/'docs/rsg02/UNUSED-NATIVE-PREPARATION-REVIEW.md',
    }
    for name,path in sources.items():shutil.copyfile(path,packet/name)
    report={'status':'PASS_LOCAL_UNUSED_NATIVE_PREPARATION_REPAIR_ONLY','sealed_utc':stamp,'source_sha256':source,
      'rust_tests':309,'sql_checks':52,'offline_controller_tests':execution['tests_run'],'clock_cases_included_in_controller_total':5,
      'actual_linux_runtime_checks':len(runtime['underlying_check']['facts']),
      'runtime_image_id':portable['portable_loaded_image_id'],'verified_local_image_ids':portable['verified_local_image_ids'],
      'archive':image['archive'],'archive_sha256':image['archive_sha256'],'source_inputs':len(release.manifest()),
      'resource_measurements':resources,'approval_required_for_changed_one_window_policy':True,
      'source_binding_limitation':'SQL gate ran before rustfmt-only migration-registration line wrapping; SQL/admission inputs are byte-identical and explicitly bound to final source.',
      'provider_read_budget_note':'The old operator declaration is not an HTTP counter. The proposed execution request discloses the source-derived 125-read worst case, 26-read expected small-inventory path.',
      'no_new_provider_requests_during_local_gates':True,'schema73_deployed':False,'wallet_created':False,'ownership_accepted':False,
      'rsg02_complete':False,'production_ready':False,
      'remaining':['Exact changed policy and execution approval','Fresh encrypted staging backup and actual-data schema73 restore proof','Approved API-only staging rollout',
        'Fresh original/unused request reconciliation','Genuine native one-wallet approval and provider creation','Customer-only provider roots/accounts evidence','Saved customer passkey ownership proof'],
      'preserved_prior_evidence':['storage-369234792f: test fixture expiry mismatch rejected by guard','execution-tests-85d2738ee4: test module alias binding errors; no external execution']}
    release.save(packet/'report.json',report)
    sourcezip=release.BASE/('source-'+source[:16]+'.zip')
    with zipfile.ZipFile(sourcezip,'x',zipfile.ZIP_DEFLATED) as archive:
        for name in release.manifest():archive.write(release.SOURCE/name,name)
    release.save(packet/'source-archive.json',{'path':sourcezip.relative_to(release.ROOT).as_posix(),'sha256':sha(sourcezip),'source_sha256':source})
    index={p.name:sha(p) for p in sorted(packet.iterdir()) if p.is_file()}
    release.save(packet/'index.json',index)
    pointer={'status':report['status'],'packet':packet.relative_to(release.ROOT).as_posix(),'index_sha256':sha(packet/'index.json'),'source_sha256':source}
    release.save(release.ROOT/'docs/rsg02/unused-native-preparation-artifact-packet.json',pointer)
    print(json.dumps(pointer))


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=Path);parser.add_argument('controls',type=Path);args=parser.parse_args()
    main(args.folder,args.controls)
