"""Capture the local private-command wiring checks; does not execute commands."""
import hashlib
import json
import subprocess
import uuid
import validate_native_window as gate
import native_window_operator_command as command


def main():
    source = gate.manifest()
    assert gate.previous.helper.fingerprint(source) == command.SOURCE
    names = ['native_window_operator_command.py', 'test_native_window_operator_command.py', 'run_native_operator_gate.py']
    before = {n: hashlib.sha256((gate.HERE/n).read_bytes()).hexdigest() for n in names}
    folder = gate.BASE/('commands-'+uuid.uuid4().hex[:10])
    folder.mkdir()
    gate.previous.helper.backup.protect_private(folder)
    with (folder/'tests.log').open('wb') as log:
        result = subprocess.run(['python', str(gate.HERE/'test_native_window_operator_command.py')], stdout=log, stderr=log, timeout=60)
    assert result.returncode == 0 and 'Ran 6 tests' in (folder/'tests.log').read_text()
    assert gate.manifest() == source and before == {n: hashlib.sha256((gate.HERE/n).read_bytes()).hexdigest() for n in names}
    record = {'status': 'PASS_LOCAL_NATIVE_OPERATOR_COMMAND_WIRING', 'source_sha256': command.SOURCE, 'policy_sha256': command.POLICY,
              'tests': 6, 'exit_code': 0, 'source_unchanged': True, 'helper_hashes': before, 'provider_queries': 0, 'docker_commands_executed': 0,
              'log_sha256': hashlib.sha256((folder/'tests.log').read_bytes()).hexdigest()}
    gate.save(folder/'result.json', record)
    print(json.dumps({'folder': str(folder), 'status': record['status'], 'tests': 6}), flush=True)


if __name__ == '__main__':
    main()
