"""Immutable local evidence and offline packaging for accepted-key finalization."""
import argparse
import difflib
import json
import pathlib
import re
import shutil
import stat
import subprocess
import sys
import types
import uuid
import zipfile
import validate_finalization as candidate
import validate_replacement_local as previous
import registration_reopen_release as reuse

ROOT, BASE, SOURCE, helper = candidate.ROOT, candidate.BASE, candidate.SOURCE, candidate.helper
HERE = pathlib.Path(__file__).resolve().parent
bound = types.SimpleNamespace(ROOT=ROOT, BASE=BASE, SOURCE=SOURCE,
                              manifest=candidate.manifest, approved=previous.approved)


def seal_controls():
    names = ['finalization_release.py', 'finalization_rollout.py', 'finalization_clone.py',
             'finalization_grants_delta.sql', 'test_finalization_controls.py',
             'registration_reopen_rollout.py', 'registration_reopen_release.py',
             'registration_reopen_clone.py', 'replacement_rollout_remote.py',
             'replacement_service_spec.py', 'clone_acceptance.py', 'encrypted_transport.py',
             'build_replacement_linux.py', 'export_replacement_linux.py',
             'prepare_replacement_linux_runtime.py']
    hashes = {n: helper.sha(HERE / n) for n in names}
    folder = BASE / ('controls-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    log = folder / 'tests.log'
    with log.open('xb') as out:
        result = subprocess.run([sys.executable, '-m', 'unittest', 'discover', '-s', str(HERE),
                                 '-p', 'test_finalization_controls.py', '-v'], cwd=ROOT,
                                stdout=out, stderr=out, timeout=60)
    assert result.returncode == 0 and 'Ran 10 tests' in log.read_text()
    assert hashes == {n: helper.sha(HERE / n) for n in names}
    helper.controller.save(folder / 'result.json', {
        'status': 'PASS_LOCAL_FINALIZATION_ROLLOUT_CONTROLS', 'tests_run': 10,
        'source_sha256': helper.fingerprint(candidate.manifest()), 'controls': hashes,
        'log': log.relative_to(ROOT).as_posix(),
        'log_sha256': helper.sha(log), 'provider_requests': 0, 'ssh_sessions': 0})
    print('PASS_LOCAL_FINALIZATION_ROLLOUT_CONTROLS', flush=True)


def accepted(pattern, status, fingerprint):
    found = [(p, json.loads(p.read_text())) for p in BASE.glob(pattern)]
    found = [(p, r) for p, r in found if r.get('status') == status and r.get('source_sha256') == fingerprint]
    assert found, 'Missing source-bound local gate: ' + status
    return max(found, key=lambda pair: pair[0].stat().st_mtime)


def seal():
    hashes = candidate.manifest()
    fingerprint = helper.fingerprint(hashes)
    core_path, core = accepted('validation-*/complete.json', 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_CORE', fingerprint)
    storage_path, storage = accepted('storage-*/result.json', 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_STORAGE', fingerprint)
    runtime_path, runtime = accepted('runtime-*/result.json', 'PASS_ACTUAL_LOCAL_RUNTIME_AND_SCHEMA71_AUTHORITY', fingerprint)
    financial_path, financial = accepted('financial-*/result.json', 'PASS_LOCAL_RESTRICTED_FINANCIAL_REGRESSION', fingerprint)
    assert len(core['stages']) == 5 and all(s['exit_code'] == 0 and s['source_unchanged'] for s in core['stages'])
    assert len(storage['facts']) >= 50 and all(f['status'] == 'PASS' for f in storage['facts'])
    assert storage['migration71_sha256'] == hashes['migrations/0071_accepted_registration_finalization.sql']
    assert helper.sha(runtime_path.parent / 'runtime.log') == runtime['runtime_log_sha256']
    assert helper.sha(financial_path.parent / 'financial.log') == financial['log_sha256']
    baseline = json.loads((BASE / 'base-source-hashes.json').read_text())
    assert all(hashes.get(n) == h for n, h in baseline.items() if n.startswith(('apps/web/', 'sdk/', 'docs/contracts/')))
    packet = ROOT / 'evidence/reliability/RSG-02/2026-11-23' / ('accepted-passkey-finalization-' + fingerprint[:12] + '-' + uuid.uuid4().hex[:8])
    packet.mkdir(exist_ok=False)
    for name, value in [('source-hashes.json', hashes), ('baseline-hashes.json', baseline),
                        ('core.json', core), ('storage.json', storage), ('runtime.json', runtime),
                        ('financial.json', financial), ('scope.json', json.loads((BASE / 'scope.json').read_text()))]:
        helper.controller.save(packet / name, value)
    for stage in core['stages']:
        source_log = core_path.parent / (stage['stage'] + '.log')
        assert helper.sha(source_log) == stage['log_sha256']
        shutil.copyfile(source_log, packet / ('core-' + source_log.name))
    shutil.copyfile(runtime_path.parent / 'runtime.log', packet / 'runtime.log')
    shutil.copyfile(financial_path.parent / 'financial.log', packet / 'financial.log')
    controls = ['prepare_finalization_source.py', 'apply_finalization_repair.py', 'finalization_registration.sql',
                'finalization.rs', 'patch_finalization_device.py', 'check_finalization_storage.py',
                'check_finalization_sql_parse.py', 'validate_finalization.py', 'validate_finalization_runtime.py',
                'finalization_release.py']
    helper.controller.save(packet / 'controls-hashes.json', {n: helper.sha(HERE / n) for n in controls})
    changes = []
    for name, digest in hashes.items():
        if baseline.get(name) == digest:
            continue
        before = (previous.ROOT / '.local/rsg02/20261121T222247Z-5e023960/registration-reopen-local/source' / name).read_text(encoding='utf-8') if name in baseline else ''
        changes.extend(difflib.unified_diff(before.splitlines(True), (SOURCE / name).read_text(encoding='utf-8').splitlines(True),
                                           fromfile='schema70/' + name, tofile='schema71/' + name))
    (packet / 'source.patch').write_text(''.join(changes), encoding='utf-8')
    shutil.copyfile(ROOT / 'docs/rsg02/ACCEPTED-PASSKEY-FINALIZATION-REPAIR.md', packet / 'scope.md')
    archive = BASE / ('source-' + fingerprint[:16] + '.zip')
    with zipfile.ZipFile(archive, 'x', compression=zipfile.ZIP_DEFLATED) as zipped:
        for name, digest in hashes.items():
            assert helper.sha(SOURCE / name) == digest
            zipped.write(SOURCE / name, name)
    with zipfile.ZipFile(archive) as zipped:
        assert zipped.testzip() is None
    count = sum(int(n) for n in re.findall(r'test result: ok\. (\d+) passed; 0 failed;', (core_path.parent / 'rust_tests.log').read_text()))
    verdict = {'status': 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_REPAIR_ONLY', 'source_sha256': fingerprint,
               'source_files': len(hashes), 'rust_tests_passed': count, 'storage_checks_passed': len(storage['facts']),
               'runtime_schema': 71, 'provider_requests': 0, 'ssh_sessions': 0, 'deployed': False,
               'wallet_created_by_repair_tests': False, 'genuine_provider_acceptance': False,
               'financial_regression': 'PASS_ISOLATED_SIMULATED_ONLY',
               'frontend_and_public_contract_source_unchanged': True,
               'source_archive': archive.relative_to(ROOT).as_posix(), 'source_archive_sha256': helper.sha(archive),
               'limitations': ['Linux artifact/startup, actual staging upgrade and real device/provider execution are separate gates.',
                               'Synthetic storage and financial results are not real wallet ownership or funded acceptance.']}
    helper.controller.save(packet / 'verdict.json', verdict)
    helper.controller.save(packet / 'index.json', {p.relative_to(packet).as_posix(): helper.sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    helper.controller.save(ROOT / 'docs/rsg02/accepted-passkey-finalization-local-result.json',
                           {**verdict, 'packet': packet.relative_to(ROOT).as_posix(), 'index_sha256': helper.sha(packet / 'index.json')})
    for path in packet.rglob('*'):
        if path.is_file():
            path.chmod(stat.S_IREAD)
    archive.chmod(stat.S_IREAD)
    assert candidate.manifest() == hashes
    print(json.dumps({'status': verdict['status'], 'packet': str(packet), 'rust_tests': count}), flush=True)


def build():
    text = (HERE / 'build_replacement_linux.py').read_text()
    text = text.replace('preparation-replacement-local-result.json', 'accepted-passkey-finalization-local-result.json')
    text = text.replace('PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY', 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_REPAIR_ONLY')
    text = text.replace('azums-preparation-replacement:', 'azums-accepted-key-finalization:')
    text = text.replace('Local preparation-replacement release candidate; no deployment authority',
                        'Local accepted-key finalization candidate; no deployment authority')
    namespace = {'__name__': 'accepted_key_linux_build'}
    exec(compile(text, 'accepted_key_linux_build', 'exec'), namespace)
    namespace['gate'] = bound
    namespace['main']()


def main(action, folder):
    if action == 'seal-controls':
        return seal_controls()
    if action == 'seal':
        return seal()
    if action == 'build':
        return build()
    # Reuse tested OCI identity verification and runtime adapters, bound to this
    # isolated candidate. Original schema70 evidence and controllers stay intact.
    reuse.ROOT, reuse.BASE, reuse.SOURCE = ROOT, BASE, SOURCE
    reuse.candidate, reuse.bound = candidate, bound
    reuse.main(action, folder)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=['seal', 'seal-controls', 'build', 'export', 'accept-oci', 'prepare-linux-runtime', 'linux-runtime'])
    parser.add_argument('folder', nargs='?', type=pathlib.Path)
    args = parser.parse_args()
    main(args.action, args.folder)
