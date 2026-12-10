"""Source-bound local checks; accepted-passkey creation authorization stays off."""
import json
import subprocess
import time
import uuid
import prepare_finalization_source as prep
import validate_registration_reopen as original

ROOT, BASE, SOURCE, helper = prep.ROOT, prep.BASE, prep.SOURCE, prep.helper


def manifest():
    names = set(json.loads((BASE / 'base-source-hashes.json').read_text()))
    names |= {'migrations/0071_accepted_registration_finalization.sql',
              'crates/identity/src/wallet_continuation/finalization.rs'}
    return {name: helper.sha(SOURCE / name) for name in sorted(names)}


def main():
    folder = BASE / ('validation-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    helper.backup.protect_private(folder)
    env = original.compiler(folder)
    subprocess.run(['cargo', 'fmt', '--all'], cwd=SOURCE, env=env, check=True, capture_output=True, timeout=60)
    snapshot = manifest()
    fingerprint = helper.fingerprint(snapshot)
    helper.controller.save(folder / 'source-hashes.json', snapshot)
    stages = []
    for stage, args in [('rust_tests', ['cargo', 'test', '--workspace', '--locked', '--offline', '-j', '1']),
                        ('clippy', ['cargo', 'clippy', '--workspace', '--all-targets', '--locked', '--offline', '-j', '1', '--', '-D', 'warnings']),
                        ('normal_features', ['python', 'tools/check_local_lab_boundary.py']),
                        ('native_routes', ['python', 'tools/check_native_route_contract.py']),
                        ('device_helper', ['node', 'tools/turnkey-oneoff-device.test.mjs'])]:
        assert manifest() == snapshot
        started = time.monotonic()
        with (folder / (stage + '.log')).open('wb') as log:
            try:
                result = subprocess.run(args, cwd=SOURCE, env=env, stdout=log, stderr=log, timeout=1800)
                code = result.returncode
            except subprocess.TimeoutExpired:
                code = 124
        stages.append({'stage': stage, 'exit_code': code, 'seconds': round(time.monotonic() - started, 3),
                       'source_unchanged': manifest() == snapshot, 'log_sha256': helper.sha(folder / (stage + '.log'))})
        record = {'status': 'RUNNING' if code == 0 else 'FAIL', 'source_sha256': fingerprint,
                  'stages': stages, 'provider_requests': 0, 'ssh_sessions': 0, 'deployed': False}
        (folder / 'progress.json').write_text(json.dumps(record, indent=2))
        print(json.dumps({'folder': str(folder), **stages[-1]}), flush=True)
        assert code == 0 and manifest() == snapshot
    record['status'] = 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_CORE'
    helper.controller.save(folder / 'complete.json', record)


if __name__ == '__main__':
    main()
