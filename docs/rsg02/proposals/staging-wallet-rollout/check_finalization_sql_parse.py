"""Parse/apply all candidate migrations on empty, isolated PostgreSQL only."""
import json
import os
import secrets
import subprocess
import time
import uuid
import validate_finalization as gate


def main():
    folder = gate.BASE / ('parse-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    gate.helper.backup.protect_private(folder)
    source = gate.manifest()
    name = 'azums-finalization-parse-' + uuid.uuid4().hex[:10]
    image = gate.helper.backup.PG
    created = False
    status = 'FAIL'
    def call(args, check=True, **kwargs):
        result = subprocess.run(args, capture_output=True, timeout=kwargs.pop('timeout', 40), **kwargs)
        if check and result.returncode:
            (folder / 'failure.stderr').write_bytes(result.stderr)
            raise RuntimeError('isolated SQL check failed; local source diagnostics retained')
        return result
    try:
        env = {**os.environ, 'POSTGRES_PASSWORD': secrets.token_hex(32)}
        call(['docker', 'run', '--pull=never', '-d', '--name', name, '--network', 'none',
              '--label', 'azums.test=accepted-passkey-parse', '--read-only', '--memory', '1g', '--cpus', '1',
              '--pids-limit', '128', '--tmpfs', '/var/lib/postgresql/data:rw,nosuid,size=1073741824',
              '--tmpfs', '/var/run/postgresql:rw,size=4m', '--tmpfs', '/tmp:rw,size=16m',
              '-e', 'POSTGRES_PASSWORD', '-e', 'POSTGRES_USER=local_dba', '-e', 'POSTGRES_DB=azums_staging', image], env=env)
        created = True
        for _ in range(100):
            if call(['docker', 'exec', name, 'sh', '-c',
                     'test "$(cat /proc/1/comm)" = postgres && pg_isready -U local_dba -d azums_staging'], False).returncode == 0:
                break
            time.sleep(.2)
        else:
            raise RuntimeError('isolated PostgreSQL unavailable')
        migrations = sorted((gate.SOURCE / 'migrations').glob('*.sql'))
        assert len(migrations) == 71
        sql = 'BEGIN;\n' + '\n'.join(p.read_text() for p in migrations) + '\nCOMMIT;'
        call(['docker', 'exec', '-i', name, 'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1',
              '-U', 'local_dba', '-d', 'azums_staging'], input=sql.encode(), timeout=90)
        assert gate.manifest() == source
        status = 'PASS_EMPTY_LOCAL_SCHEMA71_MIGRATIONS'
    finally:
        if created:
            item = json.loads(call(['docker', 'inspect', name]).stdout)[0]
            assert item['Config']['Labels'].get('azums.test') == 'accepted-passkey-parse'
            call(['docker', 'stop', '--time', '3', name], False)
            call(['docker', 'rm', name], False)
        record = {'status': status, 'source_sha256': gate.helper.fingerprint(source),
                  'migration71_sha256': source['migrations/0071_accepted_registration_finalization.sql'],
                  'provider_requests': 0, 'ssh_sessions': 0, 'test_data': 'empty isolated local PostgreSQL'}
        gate.helper.controller.save(folder / 'result.json', record)
        print(json.dumps({**record, 'folder': str(folder)}), flush=True)
    assert status == 'PASS_EMPTY_LOCAL_SCHEMA71_MIGRATIONS'


if __name__ == '__main__':
    main()
