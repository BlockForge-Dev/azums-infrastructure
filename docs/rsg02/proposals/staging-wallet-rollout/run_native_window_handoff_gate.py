"""Final local-only evidence for the browser/envelope handoff; no real requests."""
import hashlib
import json
import subprocess
import time
import uuid
from pathlib import Path
import validate_native_window as gate

FILES = ['detached_native_create.mjs', 'detached_native_create.test.mjs',
         'native_create_capsule.py', 'test_native_create_capsule.py',
         'detached_whoami.mjs', 'detached_whoami.test.mjs', 'detached_transport.py',
         'run_native_window_handoff_gate.py']


def manifest():
    return {name: hashlib.sha256((gate.HERE/name).read_bytes()).hexdigest() for name in FILES}


def main():
    source = gate.manifest()
    helpers = manifest()
    folder = gate.BASE/('handoff-'+uuid.uuid4().hex[:10])
    folder.mkdir()
    gate.previous.helper.backup.protect_private(folder)
    record = {'status': 'RUNNING', 'source_sha256': gate.previous.helper.fingerprint(source),
              'helper_hashes': helpers, 'provider_queries': 0, 'real_native_prompts': 0,
              'wallet_created': False, 'fixture_scope': 'simulated WebAuthn assertions; actual local RSA/AES encryption; isolated filesystem and transport callbacks', 'stages': []}
    cases = [('browser', ['node', '--test-isolation=none', '--test',
                         str(gate.HERE/'detached_native_create.test.mjs'), str(gate.HERE/'detached_whoami.test.mjs')], 19),
             ('envelope', ['python', str(gate.HERE/'test_native_create_capsule.py')], 10)]
    for name, args, tests in cases:
        start = time.monotonic()
        with (folder/(name+'.log')).open('wb') as log:
            result = subprocess.run(args, cwd=gate.ROOT, stdout=log, stderr=log, timeout=120)
        raw = (folder/(name+'.log')).read_text(encoding='utf-8')
        assert result.returncode == 0
        assert ('tests '+str(tests) in raw) if name == 'browser' else ('Ran '+str(tests)+' tests' in raw)
        assert gate.manifest() == source and manifest() == helpers
        record['stages'].append({'stage': name, 'tests': tests, 'exit_code': result.returncode,
                                 'seconds': round(time.monotonic()-start, 3), 'log_sha256': hashlib.sha256((folder/(name+'.log')).read_bytes()).hexdigest()})
    record.update(status='PASS_LOCAL_NATIVE_WINDOW_HANDOFF_ONLY', source_unchanged=True, helpers_unchanged=True)
    gate.save(folder/'result.json', record)
    print(json.dumps({'folder': str(folder), 'status': record['status'], 'tests': 29, 'provider_queries': 0}), flush=True)


if __name__ == '__main__':
    main()
