"""Source-bound local packet and offline Linux packaging for the unsigned restart."""
import argparse
import datetime
import difflib
import json
import pathlib
import re
import shutil
import stat
import subprocess
import sys
import types
import zipfile
import uuid
import validate_registration_reopen as candidate
import validate_replacement_local as previous

ROOT, BASE, SOURCE = candidate.ROOT, candidate.BASE, candidate.SOURCE
HERE = pathlib.Path(__file__).resolve().parent
helper = candidate.helper
bound = types.SimpleNamespace(ROOT=ROOT, BASE=BASE, SOURCE=SOURCE,
                              manifest=candidate.manifest, approved=previous.approved)


def seal_controls():
    folder = BASE / ('controls-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    helper.backup.protect_private(folder)
    names = ['registration_reopen_release.py', 'registration_reopen_rollout.py', 'registration_reopen_clone.py',
             'registration_reopen_grants_delta.sql', 'prepare_registration_reopen_enrollment.py',
             'registration_reopen_enrollment_run.py', 'test_registration_reopen_controls.py',
             'test_registration_reopen_session.py', 'replacement_rollout_remote.py',
             'replacement_service_spec.py', 'clone_acceptance.py', 'build_replacement_linux.py',
             'export_replacement_linux.py', 'prepare_replacement_linux_runtime.py', 'encrypted_transport.py']
    hashes = {n: helper.sha(HERE / n) for n in names}
    with (folder / 'tests.log').open('wb') as log:
        check = subprocess.run([sys.executable, '-m', 'unittest', 'discover', '-s', str(HERE),
                                '-p', 'test_registration_reopen_*.py', '-v'], cwd=ROOT,
                               stdout=log, stderr=log, timeout=90)
    assert hashes == {n: helper.sha(HERE / n) for n in names}
    text = (folder / 'tests.log').read_text()
    assert check.returncode == 0 and 'Ran 16 tests' in text
    record = {'status': 'PASS_LOCAL_REGISTRATION_REOPEN_CONTROLS', 'tests_run': 16,
              'source_sha256': helper.fingerprint(candidate.manifest()), 'controls': hashes,
              'log': (folder / 'tests.log').relative_to(ROOT).as_posix(), 'log_sha256': helper.sha(folder / 'tests.log'),
              'provider_requests': 0, 'ssh_sessions': 0, 'simulated_dependencies_only': True}
    helper.controller.save(folder / 'result.json', record)
    pointer = ROOT / ('docs/rsg02/registration-reopen-controls-' + helper.fingerprint(hashes)[:12] + '.json')
    if not pointer.exists():
        helper.controller.save(pointer, record)
    print(json.dumps({'status': record['status'], 'tests': 16, 'folder': str(folder), 'public_result': str(pointer)}), flush=True)


def accepted(pattern, status, source_sha=None):
    matches = []
    for path in BASE.glob(pattern):
        result = json.loads(path.read_text())
        if result.get('status') == status and (source_sha is None or result.get('source_sha256') == source_sha):
            matches.append((path, result))
    assert matches, f'Missing successful evidence: {pattern} / {status}'
    return max(matches, key=lambda item: item[0].stat().st_mtime)


def seal():
    hashes = candidate.manifest()
    source_sha = helper.fingerprint(hashes)
    rust_path, rust = accepted('validation-*/complete.json', 'PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_CORE', source_sha)
    storage_path, storage = accepted('storage-*/result.json', 'PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_STORAGE', source_sha)
    runtime_path, runtime = accepted('runtime-*/result.json', 'PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA70_AUTHORITY', source_sha)
    financial_path, financial = accepted('financial-*/result.json', 'PASS_LOCAL_RESTRICTED_FINANCIAL_REGRESSION', source_sha)
    assert storage['migration70_sha256'] == hashes['migrations/0070_unsigned_registration_reopen.sql']
    assert len(storage['facts']) == 29 and all(f['status'] == 'PASS' for f in storage['facts'])
    assert len(rust['stages']) == 5 and all(s['exit_code'] == 0 and s['source_unchanged'] for s in rust['stages'])
    for stage in rust['stages']:
        assert helper.sha(rust_path.parent / (stage['stage'] + '.log')) == stage['log_sha256']
    assert helper.sha(runtime_path.parent / 'runtime.log') == runtime['runtime_log_sha256']
    assert helper.sha(financial_path.parent / 'financial.log') == financial['log_sha256']
    tests = sum(int(n) for n in re.findall(r'test result: ok\. (\d+) passed; 0 failed;', (rust_path.parent / 'rust_tests.log').read_text()))
    baseline = json.loads((BASE / 'base-source-hashes.json').read_text())
    assert all(hashes.get(n) == h for n, h in baseline.items() if n.startswith(('apps/web/', 'sdk/', 'docs/contracts/')))
    packet = ROOT / 'evidence/reliability/RSG-02/2026-11-23' / ('wallet-registration-reopen-' + source_sha[:12])
    packet.mkdir(exist_ok=False)
    controls = ['validate_registration_reopen.py', 'validate_registration_reopen_runtime.py',
                'check_registration_reopen_storage.py', 'registration_reopen_release.py',
                'registration_reopen_clone.py', 'registration_reopen_rollout.py',
                'registration_reopen_grants_delta.sql', 'test_registration_reopen_controls.py']
    controls_before = {n: helper.sha(HERE / n) for n in controls}
    with (packet / 'offline-controls.log').open('wb') as log:
        check = subprocess.run([sys.executable, '-m', 'unittest', 'discover', '-s', str(HERE),
                                '-p', 'test_registration_reopen_controls.py', '-v'],
                               cwd=ROOT, stdout=log, stderr=log, timeout=60)
    assert check.returncode == 0
    assert controls_before == {n: helper.sha(HERE / n) for n in controls}
    helper.controller.save(packet / 'controls-hashes.json', controls_before)
    for name, data in [('source-hashes.json', hashes), ('base-source-hashes.json', baseline),
                       ('rust.json', rust), ('storage.json', storage), ('runtime.json', runtime), ('financial.json', financial),
                       ('authorization.json', json.loads((BASE / 'authorization.json').read_text()))]:
        helper.controller.save(packet / name, data)
    for stage in rust['stages']:
        shutil.copyfile(rust_path.parent / (stage['stage'] + '.log'), packet / ('rust-' + stage['stage'] + '.log'))
    shutil.copyfile(runtime_path.parent / 'runtime.log', packet / 'runtime.log')
    shutil.copyfile(financial_path.parent / 'financial.log', packet / 'financial.log')
    failures = {}
    for pattern in ('validation-*/progress.json', 'storage-*/result.json'):
        for path in BASE.glob(pattern):
            data = json.loads(path.read_text())
            if data.get('status') == 'FAIL':
                failures[path.relative_to(ROOT).as_posix()] = data
    helper.controller.save(packet / 'preserved-failures.json', failures)
    patch = []
    for name, digest in hashes.items():
        if baseline.get(name) == digest:
            continue
        old = (previous.SOURCE / name).read_text() if name in baseline else ''
        patch.extend(difflib.unified_diff(old.splitlines(True), (SOURCE / name).read_text().splitlines(True),
                                        fromfile='schema69/' + name, tofile='schema70/' + name))
    (packet / 'source.patch').write_text(''.join(patch), encoding='utf-8')
    shutil.copyfile(ROOT / 'docs/rsg02/WALLET-REGISTRATION-REOPEN-IMPLEMENTATION.md', packet / 'scope.md')
    archive = BASE / ('source-' + source_sha[:16] + '.zip')
    with zipfile.ZipFile(archive, 'x', compression=zipfile.ZIP_DEFLATED) as zipped:
        for name, digest in hashes.items():
            assert helper.sha(SOURCE / name) == digest
            zipped.write(SOURCE / name, name)
    with zipfile.ZipFile(archive) as zipped:
        assert zipped.testzip() is None
    verdict = {'status': 'PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_REPAIR_ONLY',
               'sealed_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
               'source_sha256': source_sha, 'source_files': len(hashes), 'rust_tests_passed': tests,
               'storage_checks_passed': len(storage['facts']), 'runtime_schema': 70,
               'source_archive': archive.relative_to(ROOT).as_posix(), 'source_archive_sha256': helper.sha(archive),
               'provider_requests': 0, 'ssh_sessions': 0, 'deployed': False, 'wallet_created': False,
               'genuine_passkey_accepted': False, 'financial_regression': 'PASS_ISOLATED_SIMULATED_ONLY',
               'frontend_and_public_contract_source_unchanged': True,
               'limitations': ['Linux build and hosted migration acceptance are separate gates.',
                               'No genuine registration, wallet ownership, creation or financial acceptance.']}
    helper.controller.save(packet / 'verdict.json', verdict)
    helper.controller.save(packet / 'index.json', {p.relative_to(packet).as_posix(): helper.sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    helper.controller.save(ROOT / 'docs/rsg02/registration-reopen-local-result.json',
                           {**verdict, 'packet': packet.relative_to(ROOT).as_posix(), 'index_sha256': helper.sha(packet / 'index.json')})
    for path in packet.rglob('*'):
        if path.is_file():
            path.chmod(stat.S_IREAD)
    archive.chmod(stat.S_IREAD)
    assert candidate.manifest() == hashes
    print(json.dumps({'status': verdict['status'], 'packet': str(packet), 'source_sha256': source_sha}), flush=True)


def build():
    text = (HERE / 'build_replacement_linux.py').read_text()
    text = text.replace('preparation-replacement-local-result.json', 'registration-reopen-local-result.json')
    text = text.replace('PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY', 'PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_REPAIR_ONLY')
    text = text.replace('azums-preparation-replacement:', 'azums-registration-reopen:')
    text = text.replace('Local preparation-replacement release candidate; no deployment authority',
                        'Local unsigned-registration restart candidate; no deployment authority')
    namespace = {'__name__': 'registration_reopen_linux_build'}
    exec(compile(text, 'registration_reopen_linux_build', 'exec'), namespace)
    namespace['gate'] = bound
    namespace['main']()


def accept_oci(folder):
    """Run acceptance on the image identity produced by the exported OCI config.

    BuildKit's local load and OCI exporters may use different metadata digests.
    Keep both original reports; verify the exported image has identical runtime
    configuration and filesystem, then check that exact image at startup.
    """
    folder = folder.resolve()
    assert folder.is_relative_to(BASE)
    report = json.loads((folder / 'release-image.json').read_text())
    assert report['source_sha256'] == helper.fingerprint(candidate.manifest())
    archive = ROOT / report['archive']
    assert helper.sha(archive) == report['archive_sha256']
    original = json.loads(subprocess.check_output(['docker', 'image', 'inspect', report['image_id']], timeout=30))[0]
    load_log = folder / 'local-oci-load.log'
    if not load_log.exists():
        with load_log.open('xb') as log:
            subprocess.run(['docker', 'load', '--input', str(archive)], stdout=log, stderr=log, timeout=120, check=True)
    # Containerd identifies the loaded single-platform image by manifest;
    # the classic Docker store identifies it by config. Both digests were
    # independently checked from the same complete, immutable OCI archive.
    actual = json.loads(subprocess.check_output(['docker', 'image', 'inspect', report['tag']], timeout=30))[0]
    assert actual['Id'] in {report['oci_manifest_digest'], report['oci_config_digest']}
    assert actual['Config'] == original['Config'], 'OCI runtime configuration differs from locally built image'
    assert actual['RootFS'] == original['RootFS'], 'OCI runtime filesystem differs from locally built image'
    assert actual['Os'] == original['Os'] == 'linux' and actual['Architecture'] == original['Architecture'] == 'amd64'
    assert actual['Config']['User'] == '10001:10001'
    assert actual['Config']['Labels']['com.azums.accepted-source'] == report['source_sha256']
    accepted = {**report, 'build_image_id': report['image_id'], 'image_id': actual['Id'],
                'same_runtime_config': True, 'same_runtime_rootfs': True, 'oci_loaded_locally': True,
                'verified_loadable_image_ids': [report['oci_manifest_digest'], report['oci_config_digest']]}
    alias = folder / 'oci-runtime-candidate'
    alias.mkdir(exist_ok=False)
    shutil.copytree(folder / 'checkpoint', alias / 'checkpoint', ignore=shutil.ignore_patterns('.git'))
    checkpoint = json.loads((folder / 'checkpoint.json').read_text())
    assert all(helper.sha(alias / 'checkpoint' / n) == h for n, h in checkpoint['build_inputs'].items())
    helper.controller.save(alias / 'release-image.json', accepted)
    helper.controller.save(folder / 'accepted-image.json', accepted)
    print(json.dumps({'status': 'PASS_EXACT_EXPORTED_OCI_IMAGE_BOUND', 'image_id': actual['Id'],
                      'same_runtime_config': True, 'same_runtime_rootfs': True}), flush=True)


def main(action, folder):
    if action == 'seal':
        seal()
    elif action == 'seal-controls':
        seal_controls()
    elif action == 'build':
        build()
    elif action == 'export':
        import export_replacement_linux as exporter
        exporter.gate = bound
        assert folder
        exporter.main(folder)
    elif action == 'accept-oci':
        assert folder
        accept_oci(folder)
    elif action == 'prepare-linux-runtime':
        import prepare_replacement_linux_runtime as prepare
        prepare.gate = bound
        prepare.main()
    elif action == 'linux-runtime':
        assert folder and folder.resolve().is_relative_to(BASE)
        runtime_candidate = folder / 'oci-runtime-candidate'
        assert (runtime_candidate / 'release-image.json').is_file()
        controller = BASE / 'linux-runtime-adapter-v2/controller.py'
        assert controller.is_file()
        with (folder / 'runtime-adapter.log').open('xb') as log:
            checked = subprocess.run([sys.executable, str(controller), str(runtime_candidate)], cwd=ROOT,
                                     stdout=log, stderr=log, timeout=1100)
        assert checked.returncode == 0
        records = []
        for line in (folder / 'runtime-adapter.log').read_text().splitlines():
            try:
                value = json.loads(line)
                if value.get('status') == 'PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP':
                    records.append(value)
            except (ValueError, AttributeError):
                continue
        assert len(records) == 1
        proof_path = ROOT / records[0]['result']
        assert proof_path.resolve().is_relative_to(previous.approved.BASE)
        proof = json.loads(proof_path.read_text())
        image = json.loads((folder / 'accepted-image.json').read_text())
        assert proof['source_sha256'] == image['source_sha256'] and proof['image_id'] == image['image_id']
        helper.controller.save(folder / 'linux-runtime-result.json', proof)
        print(json.dumps({'status': proof['status'], 'folder': str(folder)}), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=['seal', 'seal-controls', 'build', 'export', 'accept-oci', 'prepare-linux-runtime', 'linux-runtime'])
    parser.add_argument('folder', nargs='?', type=pathlib.Path)
    args = parser.parse_args()
    main(args.action, args.folder)
