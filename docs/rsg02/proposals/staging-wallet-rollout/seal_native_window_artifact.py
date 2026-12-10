"""Seal existing local evidence. No SSH, provider calls or deployment."""
import datetime
import hashlib
import json
import shutil
import subprocess
import sys
import uuid
from pathlib import Path

import native_window_release as release


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_text(encoding='utf-8'))


def save(path, value):
    with path.open('x', encoding='utf-8') as output:
        json.dump(value, output, indent=2)


def main():
    root, base = release.ROOT, release.BASE
    here = Path(__file__).resolve().parent
    source = release.manifest()
    fingerprint = release.approved.f.fingerprint(source)
    report_path = root/'docs/rsg02/native-window-artifact-local-result.json'
    report = read(report_path)
    assert report['source_sha256'] == fingerprint
    component = read(root/'docs/rsg02/native-window-local-result.json')
    component_packet = root/component['packet']
    assert sha(component_packet/'index.json') == component['packet_index_sha256']
    assert all(sha(component_packet/name) == digest for name, digest in read(component_packet/'index.json').items())
    image = base/'linux-6feb75ca9ac0-1ed876bd'
    built = read(image/'result.json')
    runtime = read(image/'linux-runtime-result.json')
    portable = read(image/'portable-load-proof.json')
    assert built['source_sha256'] == fingerprint and built['exit_code'] == 0 and built['source_unchanged']
    assert sha(image/'build.log') == built['log_sha256']
    assert runtime['status'] == 'PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP'
    assert runtime['image_id'] == built['image_id'] and runtime['source_sha256'] == fingerprint
    facts = runtime['underlying_check']['facts']
    assert len(facts) == 21 and all(f['status'] == 'PASS' for f in facts)
    assert sha(root/report['runtime_proof']) == report['runtime_proof_sha256']
    assert portable['status'] == 'PASS_LOCAL_NATIVE_PORTABLE_IMAGE_LOAD'
    assert portable['rootfs_layers_identical'] and portable['entire_runtime_configuration_identical']
    assert portable['source_sha256'] == fingerprint
    assert portable['verified_local_image_ids'] == report['verified_local_image_ids']
    assert sha(root/report['archive']) == report['archive_sha256']
    packet = root/'evidence/reliability/RSG-02/2026-11-23'/('native-window-artifact-'+fingerprint[:12]+'-'+uuid.uuid4().hex[:8])
    packet.mkdir(exist_ok=False)
    helpers = ['native_window_service_spec.py', 'test_native_window_service_spec.py',
               'native_window_clone.py', 'native_window_grants_delta.sql',
               'build_native_window_linux.py', 'check_native_window_linux.py',
               'verify_native_oci_load.py', 'seal_native_window_artifact.py']
    before = {name: sha(here/name) for name in helpers}
    process = subprocess.run([sys.executable, '-m', 'unittest', '-v', 'test_native_window_service_spec'],
                             cwd=here, capture_output=True, timeout=45)
    log = process.stdout+process.stderr
    (packet/'service-tests.log').write_bytes(log)
    assert process.returncode == 0 and b'Ran 4 tests' in log and b'OK' in log
    save(packet/'service-tests.json', {'status':'PASS_LOCAL_PURE_SERVICE_SPEC', 'tests':4,
                                      'log_sha256':sha(packet/'service-tests.log'),
                                      'helper_hashes':before, 'provider_requests':0, 'ssh_sessions':0})
    copies = {
        'component-index.json':component_packet/'index.json',
        'component-result.json':root/'docs/rsg02/native-window-local-result.json',
        'artifact-result.json':report_path,
        'policy.md':root/'docs/rsg02/NATIVE-CREATE-WINDOW-REVIEW.md',
        'policy-decision.json':root/'docs/rsg02/native-create-policy-review-decision.json',
        'build-result.json':image/'result.json', 'build.log':image/'build.log',
        'export-result.json':image/'release-image.json',
        'runtime-result.json':image/'linux-runtime-result.json',
        'runtime.log':image/'runtime72-1be90c64b3/runtime.log',
        'authority-probe-binding.json':image/'runtime72-1be90c64b3/adapter-binding.json',
        'authority-probe.diff':image/'runtime72-1be90c64b3/authority-probe.diff',
        'portable-load-proof.json':image/'portable-load-proof.json',
    }
    for name, path in copies.items():
        shutil.copyfile(path, packet/name)
    (packet/'controls').mkdir()
    for name in helpers:
        shutil.copyfile(here/name, packet/'controls'/name)
    save(packet/'source-hashes.json', source)
    verdict = {**report, 'sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),
               'component_packet':component['packet'], 'component_index_sha256':component['packet_index_sha256'],
               'service_spec_tests':4, 'component_rust_tests':309, 'storage_checks':34,
               'handoff_tests':29, 'command_wiring_tests':6,
               'superseded_inference':'The old accepted-image.json config digest is not a locally verified runnable image ID. Use portable-load-proof.json.',
               'runtime_harness':'Terminal schema71 assertions bound to72; added negative runtime dispatch-column leak check. Original harness and binding diff retained.',
               'limitations':[
                   'This is a local wallet repair artifact gate, not full RSG-02 acceptance.',
                   'No fresh staging database clone or schema72 staging rollout performed.',
                   'No genuine creation, customer possession proof or funded provider workflow performed.',
                   'The Windows Rust run exceeded its configured process timeout; no strict timeout, timing or capacity claim is made.',
                   'Local component tests use isolated simulated provider data; they do not certify provider acceptance.',
               ]}
    save(packet/'verdict.json', verdict)
    assert release.manifest() == source
    assert all(sha(here/name) == digest for name, digest in before.items())
    index = {p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()}
    save(packet/'index.json', index)
    assert all(sha(packet/name) == digest for name,digest in read(packet/'index.json').items())
    pointer = {'status':report['status'], 'source_sha256':fingerprint,
               'packet':packet.relative_to(root).as_posix(), 'index_sha256':sha(packet/'index.json'),
               'wallet_created':False, 'execution_authorized':False}
    save(root/'docs/rsg02/native-window-artifact-packet.json', pointer)
    print(json.dumps(pointer))


if __name__ == '__main__':
    main()
