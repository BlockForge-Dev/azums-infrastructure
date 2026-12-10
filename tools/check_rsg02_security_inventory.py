"""Exercise remote metadata redaction with isolated synthetic commands/files."""
import builtins
import hashlib
import io
import json
from pathlib import Path
import types

import rsg02_security_inventory as collector


def main():
    marker = 'RSG02_SYNTHETIC_PRIVATE_VALUE_' + 'z' * 40
    documents = {
        'alchemy': {'api_key': marker, 'application': 'Azums Staging', 'networks': ['solana_devnet', 'base_sepolia'], 'captured_at': 'present'},
        'turnkey_platform': {'private_key_pkcs8': marker, 'public_key': marker, 'role': 'platform_staging', 'organization_id': '60d45888-5f74-48f4-bfcf-104c6ff09050'},
        'anchain': {'api_key': marker, 'provider': 'anchain_data', 'environment': 'staging'},
        'paystack_test': {'secret_key': 'sk_' + 'test_' + marker, 'mode': 'test', 'webhook_signing_secret': marker},
        'paystack_api_key': 'sk_' + 'test_' + marker,
        'paystack_catalog': {'version': 'test-v1', 'approved': False, 'plans': [{'currency': 'NGN', 'interval': 'monthly', 'renewal': 'automatic', 'provider_plan_code': marker}]},
    }
    variables = ['AZUMS_ALCHEMY_SETTINGS_FILE', 'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE', 'AZUMS_ANCHAIN_SETTINGS_FILE', 'AZUMS_PAYSTACK_TEST_SETTINGS_FILE', 'AZUMS_PAYSTACK_SECRET_KEY_FILE', 'AZUMS_PLAN_CATALOG_FILE']
    files = {'/private/' + name: (value if isinstance(value, str) else json.dumps(value)).encode() for name, value in documents.items()}
    files['/private/Caddyfile'] = ('staging.getazums.com {\n basic_auth {\n founder ' + marker + '\n }\n reverse_proxy staging-api:8080\n}').encode()
    container = {'Image': 'sha256:synthetic', 'Config': {'Image': 'synthetic', 'User': '10001', 'Labels': {}, 'Env': [key + '=/run/secrets/' + name for key, name in zip(variables, documents)]}, 'HostConfig': {'ReadonlyRootfs': True, 'LogConfig': {'Type': 'json-file', 'Config': {'max-size': '10m', 'unsafe-extra': marker}}}, 'NetworkSettings': {'Ports': {}, 'Networks': {}}, 'Mounts': [{'Destination': '/run/secrets/' + name, 'Source': '/private/' + name, 'Type': 'bind', 'RW': False} for name in documents]}
    gateway = {'Config': {'Image': 'caddy:synthetic'}, 'Mounts': [{'Destination': '/etc/caddy/Caddyfile', 'Source': '/private/Caddyfile', 'Type': 'bind', 'RW': False}]}
    calls = []

    def run(args, **kwargs):
        calls.append(args)
        if args[:2] == ['/usr/sbin/sshd', '-T']:
            body = 'permitrootlogin yes\npasswordauthentication yes\nhostkey ' + marker
        elif args[:3] == ['nft', '-j', 'list']:
            body = json.dumps({'nftables': [{'rule': {'comment': marker, 'expr': []}}]})
        elif args[:2] == ['docker', 'inspect']:
            body = json.dumps([container if args[2] == 'synthetic-api' else gateway])
        elif args[:2] == ['docker', 'ps']:
            body = 'synthetic-api' if '--filter' in args else 'synthetic-caddy|caddy:synthetic'
        elif args[0] in ('ufw', 'systemctl'):
            body = ''
        else:
            raise AssertionError('Unreviewed command in isolated test')
        return types.SimpleNamespace(stdout=body, returncode=0)

    class FakePath:
        def __init__(self, path):
            self.path = path

        def __str__(self):
            return self.path

        def iterdir(self):
            return iter(())

        def is_dir(self):
            return False

    fake = {'subprocess': types.SimpleNamespace(run=run, TimeoutExpired=TimeoutError), 'os': types.SimpleNamespace(stat=lambda path: types.SimpleNamespace(st_mode=0o100444, st_uid=0, st_gid=0, st_size=len(files.get(path, b'')), st_mtime=0)), 'pathlib': types.SimpleNamespace(Path=FakePath)}

    def imported(name, *args, **kwargs):
        return fake[name] if name in fake else builtins.__import__(name, *args, **kwargs)

    def opened(path, mode):
        if path not in files:
            raise FileNotFoundError()
        return io.BytesIO(files[path])

    output = []
    environment = {'__builtins__': {**vars(builtins), '__import__': imported, 'open': opened, 'print': output.append}}
    exec(compile(collector.REMOTE, '<isolated-readonly-collector>', 'exec'), environment)
    assert len(output) == 1 and marker not in output[0], 'Synthetic secret escaped metadata redaction'
    result = json.loads(output[0])
    assert len(result['provider_metadata']) == 6
    assert result['provider_metadata'][3]['test_prefix'] and not result['provider_metadata'][3]['live_prefix']
    assert result['gateway'][0]['authentication_directives_present']['basic_auth']
    assert result['ssh']['settings'] == {'permitrootlogin': 'yes', 'passwordauthentication': 'yes'}
    assert result['staging_containers'][0]['logging']['bounded_options'] == {'max-size': '10m'}
    assert result['packet_filter']['configuration']['nftables'][0]['rule'] == {'expr': []}
    files['/private/oversized'] = b'x' * 65537
    try:
        environment['read']('/private/oversized')
    except ValueError:
        pass
    else:
        raise AssertionError('File read bound not enforced')
    print(json.dumps({'status': 'PASS_ISOLATED_METADATA_REDACTION_AND_BOUNDS', 'provider_cases': 6, 'synthetic_secret_returned': False, 'gateway_ssh_log_filter_redaction': True, 'file_read_bound': True, 'external_commands_executed': 0, 'provider_requests': 0, 'collector_sha256': hashlib.sha256(Path(collector.__file__).read_bytes()).hexdigest()}))


if __name__ == '__main__':
    main()
