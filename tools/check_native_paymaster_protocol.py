"""Isolated native protocol checks; never invokes a financial provider.

The complete financial-engine and hosted acceptance gates are separate. Logs
and source hashes stay under .local; no credential or wallet file is loaded.
"""
from pathlib import Path
import hashlib
import json
import os
import re
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]


def sources():
    paths = subprocess.check_output(
        ['git', 'ls-files', '--cached', '--others', '--exclude-standard', '-z'],
        cwd=ROOT,
    ).decode().split('\0')
    return {
        p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest()
        for p in sorted(set(paths))
        if p and (ROOT / p).is_file() and (
            p.startswith('crates/providers/')
            or p in ['Cargo.toml', 'Cargo.lock', 'tools/check_native_cctp_protocol.py', 'tools/check_native_paymaster_protocol.py']
        )
    }


def main():
    folder = ROOT / '.local' / 'native-base-operation-protocol' / uuid.uuid4().hex[:12]
    folder.mkdir(parents=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith('AZUMS_')}
    env['CARGO_TARGET_DIR'] = str(ROOT / '.local/worktrees/provider-acceptance/target')
    env['CARGO_NET_OFFLINE'] = 'true'
    before = sources()
    stages = [
        ('format', ['cargo', 'fmt', '--all', '--', '--check']),
        ('tests', ['cargo', 'test', '-p', 'azums-providers', '--locked', '--offline']),
        ('clippy', ['cargo', 'clippy', '-p', 'azums-providers', '--all-targets', '--locked', '--offline', '--', '-D', 'warnings']),
        ('cached_audit', ['cargo', 'audit', '--no-fetch', '--no-yanked', '--json']),
    ]
    results = []
    for name, args in stages:
        start = time.perf_counter()
        with (folder / (name + '.log')).open('w', encoding='utf-8') as out:
            result = subprocess.run(args, cwd=ROOT, env=env, stdout=out, stderr=out)
        results.append({'stage': name, 'exit_code': result.returncode,
                        'elapsed_seconds': round(time.perf_counter() - start, 3)})
        print(json.dumps({'folder': str(folder.relative_to(ROOT)), **results[-1]}), flush=True)
        if result.returncode:
            raise SystemExit(result.returncode)
    output = (folder / 'tests.log').read_text(encoding='utf-8')
    rows = re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored', output)
    passed = sum(int(r[0]) for r in rows)
    assert passed >= 69 and sum(int(r[1]) for r in rows) == 0
    ignored = re.findall(r'^test ([\w:]+) \.\.\. ignored', output, re.M)
    assert ignored == ['webhook::tests::isolated_https'], ignored
    native = re.findall(r'^test (native::cctp::[\w:]+) \.\.\. ok$', output, re.M)
    assert len(native) >= 36, native
    paymaster = re.findall(r'^test (native::paymaster::[\w:]+) \.\.\. ok$', output, re.M)
    assert len(paymaster) >= 20, paymaster
    audit = json.loads((folder / 'cached_audit.log').read_text(encoding='utf-8'))
    assert audit['vulnerabilities']['count'] == 0 and audit['settings']['ignore'] == []
    assert sources() == before, 'provider inputs changed during validation'
    report = {
        'status': 'PASS', 'scope': 'LOCAL_BASE_USER_OPERATION_PROTOCOL_AND_RECOVERY_ONLY',
        'source_files': before,
        'source_sha256': hashlib.sha256(json.dumps(before, sort_keys=True).encode()).hexdigest(),
        'provider_unit_tests_passed': passed, 'native_cctp_protocol_tests_passed': len(native), 'base_paymaster_protocol_tests_passed': len(paymaster),
        'isolated_vector_scope': True, 'stages': results,
        'ignored_infrastructure_tests': ignored,
        'application_inputs_unchanged': True,
        'audit': {'vulnerabilities': 0, 'ignored_advisories': [],
                  'network_refresh': False, 'yanked_registry_check': False},
        'financial_provider_requests': 0, 'financial_engine_complete': False,
        'native_customer_api_connected': False, 'funded_route_acceptance': False,
        'full_list_satisfied': False, 'production_approved': False,
        'pushed': False, 'vps_used': False,
    }
    (folder / 'validation.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({'status': 'PASS', 'folder': str(folder.relative_to(ROOT)),
                      'provider_tests': passed, 'native_cctp_tests': len(native),
                      'financial_engine_complete': False}), flush=True)


if __name__ == '__main__':
    main()
