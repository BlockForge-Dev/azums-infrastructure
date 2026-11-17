"""Loopback-only operational preparation. Private backups stay under .local/m32.

No volume deletion, live credentials, remote deployment or message delivery.
Dispatch quarantine stops fixture producers; it is not an API financial-write gate.
"""
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import time
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]
PRIVATE = ROOT / '.local/m32'
BASELINE = ROOT / 'evidence/v2/m30/release.json'
POSTGRES = 'postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
PRODUCERS = ['worker-1', 'worker-2', 'indexer-1', 'lab-1', 'signer-fixture-1']
CODES = ['stuck_order', 'fee_sponsor_overrun', 'sweep_failure', 'webhook_dlq', 'provider_outage', 'invoice_mismatch']
REQUIRED_SECRETS = ['sandbox_token', 'identity_key', 'lab_token', 'billing_psp_key', 'signer_transport_token', 'postgres_password', 'database_url', 'database_url_host']
REQUIRED_KEYS = ['provider_private.pk8', 'provider_public.hex', 'sponsor_private.pk8', 'sponsor_public.hex', 'base_sponsor_private.pk8', 'base_sponsor_public.hex', 'receipt_private.pk8', 'receipt_public.hex']


def require(test, message):
    if not test:
        raise ValueError(message)


def now():
    return datetime.now(timezone.utc).isoformat()


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def run(*args, data=None, timeout=180):
    p = subprocess.run(args, input=data, capture_output=True, timeout=timeout)
    require(p.returncode == 0, 'Operational command failed; private output omitted')
    return p.stdout


def docker(*args, **kw):
    return run('docker', *args, **kw)


def environment(name):
    require(name in {'local', 'sandbox'}, 'Only local and sandbox are supported')
    return {'name': name, 'project': 'azums-m06' if name == 'local' else 'azums-v2-sandbox', 'port': 18080 if name == 'local' else 18090, 'secret_folder': ROOT / ('.local/secrets' if name == 'local' else '.local/environments/sandbox/secrets'), 'keys': ROOT / '.local/signer-fixture' / name}


def private_path(path):
    path = Path(path).resolve()
    require(path.is_relative_to(PRIVATE.resolve()), 'Private operational path must stay under .local/m32')
    return path


def write_private(path, value):
    path = private_path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.parent.chmod(0o700)
    temp = path.with_name(path.name + '.new')
    with temp.open('wb') as f:
        f.write(encoded(value) + b'\n')
        f.flush()
        os.fsync(f.fileno())
    temp.chmod(0o600)
    os.replace(temp, path)


def readonly_config(path, value):
    path = private_path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        require(path.read_bytes() == value, 'Existing restore configuration differs; refusing overwrite')
    else:
        with path.open('xb') as f:
            f.write(value)
        path.chmod(0o444)
    return path


@contextmanager
def lock(name):
    require(bool(re.fullmatch(r'[a-z0-9_-]{1,50}', name)), 'Invalid operation lock')
    PRIVATE.mkdir(parents=True, exist_ok=True)
    path = private_path(PRIVATE / (name + '.lock'))
    with path.open('x') as f:
        f.write(str(os.getpid()))
    try:
        yield
    finally:
        path.unlink()  # Only this task's exact, non-recursive lock file.


def inspect(name):
    return json.loads(docker('inspect', name))[0]


def running(env):
    return {suffix: inspect(env['project'] + '-' + suffix)['State']['Running'] for suffix in PRODUCERS}


def quarantine(env):
    with lock('quarantine-' + env['name']):
        target = PRIVATE / ('quarantine-' + env['name'] + '.json')
        if target.exists():
            previous = json.loads(target.read_text())
            require(previous['status'] == 'RESUMED', 'Existing quarantine requires explicit recovery/resume')
        baseline = json.loads(BASELINE.read_text())
        before = running(env)
        require(all(before.values()), 'Start only from all expected fixture producers running')
        for suffix in PRODUCERS:
            require(inspect(env['project'] + '-' + suffix)['Image'] == baseline['runtime_image_id'], 'Unexpected fixture image')
        record = {'id': str(uuid.uuid4()), 'environment': env['name'], 'status': 'STOPPING', 'started_at_utc': now(), 'before': before, 'runtime_image_id': baseline['runtime_image_id']}
        write_private(target, record)
        docker('stop', '--time', '30', *[env['project'] + '-' + x for x in PRODUCERS], timeout=200)
        require(not any(running(env).values()), 'Producers did not stop; quarantine not acknowledged')
        require(inspect(env['project'] + '-api-1')['State']['Running'] and inspect(env['project'] + '-postgres-1')['State']['Running'], 'API/database evidence access unavailable')
        record.update(status='QUARANTINED', acknowledged_at_utc=now(), producers_stopped=5, api_and_database_running=True, api_financial_writes_blocked=False)
        write_private(target, record)
        return record


def resume(env, identity):
    with lock('quarantine-' + env['name']):
        target = PRIVATE / ('quarantine-' + env['name'] + '.json')
        record = json.loads(target.read_text())
        require(record['id'] == identity and record['environment'] == env['name'] and record['status'] in {'STOPPING', 'QUARANTINED'}, 'Stale or foreign quarantine identity')
        for suffix in PRODUCERS:
            require(inspect(env['project'] + '-' + suffix)['Image'] == record['runtime_image_id'], 'Image changed while quarantined; manual review required')
        docker('start', *[env['project'] + '-' + x for x in PRODUCERS])
        require(all(running(env).values()), 'Fixture producers failed to restart')
        record.update(status='RESUMED', resumed_at_utc=now())
        write_private(target, record)
        return record


def psql(container, statement):
    return docker('exec', '-i', container, 'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1', '-U', 'azums_local', '-d', 'azums_local', data=("SET TIME ZONE 'UTC'; SET statement_timeout='120s';" + statement + '\n').encode())


def table_names(container):
    names = json.loads(psql(container, "SELECT json_agg(tablename ORDER BY tablename) FROM pg_tables WHERE schemaname='public';"))
    require(names and all(re.fullmatch(r'[a-z_][a-z0-9_]*', x) for x in names), 'Unexpected table identifier')
    return names


def fingerprint_sql(names):
    require(names and len(names) == len(set(names)) and all(re.fullmatch(r'[a-z_][a-z0-9_]*', x) for x in names), 'Invalid fingerprint table set')
    parts = [f"SELECT '{name}' AS name,count(*)::bigint AS rows,encode(sha256(convert_to(coalesce(string_agg(h,'' ORDER BY h),''),'UTF8')),'hex') AS sha256 FROM (SELECT encode(sha256(convert_to(to_jsonb(t)::text,'UTF8')),'hex') AS h FROM public.\"{name}\" t) hashed" for name in names]
    return 'SELECT json_agg(v ORDER BY name)::text FROM (' + ' UNION ALL '.join(parts) + ') v;'


class Snapshot:
    def __init__(self, container):
        self.p = subprocess.Popen(['docker', 'exec', '-i', container, 'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1', '-U', 'azums_local', '-d', 'azums_local'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def query(self, statement):
        marker = 'AZUMS_M32_QUERY_' + uuid.uuid4().hex
        self.p.stdin.write((statement + "\nSELECT '" + marker + "';\n").encode())
        self.p.stdin.flush()
        lines = []
        while True:
            line = self.p.stdout.readline()
            require(line, 'Snapshot transaction failed; private error omitted')
            if line.strip() == marker.encode():
                return json.loads(b''.join(lines))
            lines.append(line)

    def __enter__(self):
        try:
            self.meta = self.query("SET TIME ZONE 'UTC'; SET statement_timeout='120s'; BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; SELECT json_build_object('snapshot',pg_export_snapshot(),'captured_at_utc',clock_timestamp());")
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *args):
        # Closing psql rolls back the read-only exporter transaction, including on failure.
        self.p.stdin.close()
        try:
            self.p.wait(timeout=20)
        except subprocess.TimeoutExpired:
            self.p.terminate()
            self.p.wait(timeout=10)
        self.p.stdout.close()
        self.p.stderr.close()


def verify_bundle(folder):
    folder = private_path(folder)
    manifest = json.loads((folder / 'manifest.json').read_text())
    require(manifest['format'] == 'azums-m32-private-backup-v1', 'Unknown private backup format')
    require(manifest['environment'] in {'local', 'sandbox'}, 'Invalid backup environment')
    require(sorted(manifest['secret_files']) == sorted(REQUIRED_SECRETS) and sorted(manifest['key_files']) == sorted(REQUIRED_KEYS), 'Every required service secret and protocol key purpose must be present')
    observed = set()
    for path in folder.rglob('*'):
        require(not path.is_symlink(), 'Backup symlinks are forbidden')
        if path.is_file() and path.name != 'manifest.json':
            name = path.relative_to(folder).as_posix()
            require(name in manifest['files'], 'Unexpected backup member')
            require(sha(path.read_bytes()) == manifest['files'][name], 'Backup member digest mismatch')
            observed.add(name)
    require(observed == set(manifest['files']) and {'database.dump', 'signer-journal.json', 'tables.json'} <= observed, 'Incomplete backup')
    require(set(manifest['files']) == {'database.dump', 'signer-journal.json', 'tables.json'} | {'secrets/' + x for x in manifest['secret_files']} | {'keys/' + x for x in manifest['key_files']}, 'Non-allowlisted backup member')
    require(all(re.fullmatch(r'[a-z_]+(?:\.pk8|\.hex)?', x) for x in manifest['secret_files'] + manifest['key_files']), 'Invalid private backup file name')
    return manifest


def backup(env):
    state = json.loads((PRIVATE / ('quarantine-' + env['name'] + '.json')).read_text())
    require(state['status'] == 'QUARANTINED' and not any(running(env).values()), 'Stop fixture producers before consistent backup')
    folder = private_path(PRIVATE / ('backup-' + env['name'] + '-' + uuid.uuid4().hex[:12]))
    folder.mkdir(parents=True, exist_ok=False)
    folder.chmod(0o700)
    db = env['project'] + '-postgres-1'
    names = table_names(db)
    with Snapshot(db) as snapshot:
        rows = snapshot.query(fingerprint_sql(names))
        with (folder / 'database.dump').open('xb') as out:
            p = subprocess.run(['docker', 'exec', db, 'pg_dump', '-U', 'azums_local', '-d', 'azums_local', '-Fc', '--snapshot', snapshot.meta['snapshot']], stdout=out, stderr=subprocess.PIPE, timeout=300)
        require(p.returncode == 0, 'Snapshot database dump failed; private error omitted')
    (folder / 'tables.json').write_bytes(encoded(rows) + b'\n')
    docker('cp', env['project'] + '-signer-fixture-1:/var/lib/azums-signer/journal.json', str(folder / 'signer-journal.json'))
    secret_files = REQUIRED_SECRETS
    key_files = REQUIRED_KEYS
    for kind, source, files in [('secrets', env['secret_folder'], secret_files), ('keys', env['keys'], key_files)]:
        (folder / kind).mkdir()
        for name in files:
            original = source / name
            require(original.is_file() and not original.is_symlink(), 'Required backup key/secret missing or symlinked')
            shutil.copyfile(original, folder / kind / name)
            (folder / kind / name).chmod(0o444)
    require(not any(running(env).values()), 'Quarantine was bypassed during backup')
    files = {p.relative_to(folder).as_posix(): sha(p.read_bytes()) for p in folder.rglob('*') if p.is_file()}
    manifest = {'format': 'azums-m32-private-backup-v1', 'environment': env['name'], 'captured_at_utc': str(snapshot.meta['captured_at_utc']), 'quarantine_id': state['id'], 'runtime_image_id': state['runtime_image_id'], 'files': files, 'secret_files': secret_files, 'key_files': key_files, 'tables': len(rows), 'rows': sum(x['rows'] for x in rows), 'encrypted_backup': False, 'offsite': False, 'pitr': False}
    write_private(folder / 'manifest.json', manifest)
    verify_bundle(folder)
    return folder, manifest


def restore(folder):
    manifest = verify_bundle(folder)
    folder = private_path(folder)
    token = uuid.uuid4().hex[:12]
    container, volume = 'azums-m32-restore-' + token, 'azums_m32_restore_' + token
    start = time.monotonic()
    exists = subprocess.run(['docker', 'volume', 'inspect', volume], capture_output=True)
    require(exists.returncode != 0, 'Restore volume already exists; refusing reuse')
    docker('volume', 'create', '--label', 'azums.m32.drill=' + token, volume)
    docker('run', '-d', '--pull', 'never', '--name', container, '--label', 'azums.m32.drill=' + token, '--network', 'none', '--mount', 'type=volume,source=' + volume + ',target=/var/lib/postgresql/data', '-e', 'POSTGRES_USER=azums_local', '-e', 'POSTGRES_DB=azums_local', '-e', 'POSTGRES_HOST_AUTH_METHOD=trust', POSTGRES)
    try:
        for _ in range(90):
            # The image's init server accepts Unix sockets before initdb finishes.
            # TCP readiness waits for the final postmaster, not that temporary server.
            p = subprocess.run(['docker', 'exec', container, 'pg_isready', '-h', '127.0.0.1', '-U', 'azums_local', '-d', 'azums_local'], capture_output=True)
            if p.returncode == 0:
                break
            time.sleep(.5)
        else:
            raise ValueError('Isolated restore PostgreSQL did not become ready')
        with (folder / 'database.dump').open('rb') as data:
            p = subprocess.run(['docker', 'exec', '-i', container, 'pg_restore', '-U', 'azums_local', '-d', 'azums_local', '--exit-on-error', '--single-transaction'], stdin=data, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=300)
        if p.returncode != 0:
            error = private_path(PRIVATE / ('restore-error-' + token + '.log'))
            error.write_bytes(p.stderr)
            error.chmod(0o600)
        require(p.returncode == 0, 'Isolated restore failed; private output omitted')
        expected = json.loads((folder / 'tables.json').read_text())
        actual = json.loads(psql(container, fingerprint_sql(table_names(container))))
        require(actual == expected, 'Restored table counts/content differ from exported snapshot')
        migrations = json.loads(psql(container, "SELECT json_agg(x ORDER BY version) FROM (SELECT version,success,encode(checksum,'hex') AS sha384 FROM _sqlx_migrations) x;"))
        require(len(migrations) == 25 and all(x['success'] for x in migrations), 'Restored migration set invalid')
        for row in migrations:
            path = next((ROOT / 'migrations').glob(f"{row['version']:04d}_*.sql"))
            require(hashlib.sha384(path.read_bytes()).hexdigest() == row['sha384'], 'Restored applied migration checksum mismatch')
        record = {'container': container, 'volume': volume, 'drill_id': token, 'tables_matched': len(actual), 'rows_matched': sum(x['rows'] for x in actual), 'snapshot_table_commitment': sha(encoded(actual)), 'database_restore_and_verify_seconds': round(time.monotonic() - start, 3), 'snapshot_rows_lost': 0, 'pitr_proven': False, 'production_rpo_rto_proven': False, 'network_mode': inspect(container)['HostConfig']['NetworkMode'], 'published_ports': inspect(container)['HostConfig']['PortBindings'] or {}}
        require(record['network_mode'] == 'none' and not record['published_ports'], 'Restore drill isolation failure')
        write_private(PRIVATE / ('restore-' + token + '.json'), record)
        # Restore artifacts are deliberately retained, never automatically deleted.
        return record
    except BaseException:
        docker('stop', '--time', '10', container)
        raise


def observe(env):
    db = env['project'] + '-postgres-1'
    queries = {
        'stuck_order': "SELECT count(*) FROM payment_orders WHERE state IN ('pending_finality_fixture','awaiting_payment_fixture','partially_paid_fixture') AND expires_at<now()-interval '5 minutes' AND updated_at<now()-interval '5 minutes'",
        'sweep_failure': "SELECT count(*) FROM fixture_sweep_proposals s LEFT JOIN payouts p ON p.organization_id=s.organization_id AND p.id=s.payout_id WHERE s.state='unknown' OR p.state IN ('failed_confirmed_fixture','action_required_fixture','unknown_outcome')",
        'webhook_dlq': "SELECT count(*) FROM webhook_deliveries WHERE state IN ('dead_letter','blocked_authority')",
        'invoice_mismatch': "SELECT (SELECT count(*) FROM billing_invoices i WHERE total_minor<>(document::jsonb->>'total_minor')::numeric OR document_sha256<>encode(sha256(convert_to(document,'UTF8')),'hex') OR coalesce((SELECT sum(c.amount_minor) FROM billing_credit_notes c WHERE c.organization_id=i.organization_id AND c.invoice_id=i.id),0)>total_minor)+(SELECT count(*) FROM (SELECT journal_id FROM billing_ledger_entries GROUP BY journal_id HAVING sum(CASE direction WHEN 'DEBIT' THEN amount_minor ELSE -amount_minor END)<>0) x)",
    }
    counts = {name: int(psql(db, statement + ';')) for name, statement in queries.items()}
    overruns = 0
    for prefix, unit in [('', 'lamports'), ('base_', 'wei')]:
        ceiling = 'fee_ceiling_' + unit + ('+rent_ceiling_lamports' if unit == 'lamports' else '')
        spent = 'modeled_fee_spent_' + unit + ('+modeled_rent_spent_lamports' if unit == 'lamports' else '')
        q = f"SELECT count(*) FROM (SELECT organization_id,sum(CASE WHEN state IN ('reserved','consumed') THEN {ceiling} WHEN state='spent_fixture' THEN {spent} ELSE 0 END) AS used FROM {prefix}sponsor_reservations WHERE budget_day=floor(extract(epoch FROM clock_timestamp())/86400)::bigint GROUP BY organization_id) r JOIN LATERAL (SELECT (document::jsonb->'rules'->>'daily_fee_budget_{unit}')::numeric AS cap FROM {prefix}sponsor_policies WHERE organization_id=r.organization_id ORDER BY revision DESC LIMIT 1) p ON true WHERE r.used>p.cap;"
        overruns += int(psql(db, q))
    counts['fee_sponsor_overrun'] = overruns
    failures = 0
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    for port in [env['port'] + 1, env['port'] + 2]:
        try:
            with opener.open(f'http://127.0.0.1:{port}/health/ready', timeout=3) as response:
                require(response.status == 200, 'Fixture provider unhealthy')
        except (OSError, ValueError):
            failures += 1
    counts['provider_outage'] = failures
    return {'environment': env['name'], 'observed_at_utc': now(), 'counts': counts, 'mode': 'local_canonical_state_and_fixture_health', 'live_provider_verified': False}


def alerts(snapshot):
    environment(snapshot['environment'])
    require(set(snapshot['counts']) == set(CODES), 'Incomplete operational snapshot')
    require(all(type(x) is int and x >= 0 for x in snapshot['counts'].values()), 'Counts must be exact nonnegative integers')
    return [{'code': code, 'count': snapshot['counts'][code], 'severity': 'critical' if code in {'fee_sponsor_overrun', 'invoice_mismatch'} else 'warning', 'fingerprint': sha((snapshot['environment'] + '\n' + code).encode())} for code in CODES if snapshot['counts'][code] > 0]


def journal_read(path):
    path = private_path(path)
    if not path.exists():
        return []
    require(path.stat().st_size <= 10 * 1024 * 1024, 'Incident journal bound exceeded')
    records = []
    previous = '0' * 64
    for line in path.read_bytes().splitlines():
        item = json.loads(line)
        require(item['previous_sha256'] == previous and item['sequence'] == len(records) + 1, 'Incident journal chain changed')
        raw = {k: v for k, v in item.items() if k != 'sha256'}
        require(item['sha256'] == sha(encoded(raw)), 'Incident journal digest changed')
        records.append(item)
        previous = item['sha256']
    return records


def incident(env, code, action, expected_revision, actor):
    require(code in CODES and action in {'OPEN', 'ACKNOWLEDGE', 'RESOLVE'}, 'Unknown incident code/action')
    require(bool(re.fullmatch(r'[A-Za-z][A-Za-z0-9_. -]{2,79}', actor)), 'Use a short operator identity label')
    require(type(expected_revision) is int and expected_revision >= 0, 'Invalid incident revision')
    with lock('incidents-' + env['name']):
        path = PRIVATE / ('incidents-' + env['name'] + '.jsonl')
        records = journal_read(path)
        prior = [x for x in records if x['code'] == code]
        require((prior[-1]['revision'] if prior else 0) == expected_revision, 'Stale incident revision')
        status = prior[-1]['action'] if prior else 'RESOLVE'
        require(action == 'OPEN' and status == 'RESOLVE' or action == 'ACKNOWLEDGE' and status == 'OPEN' or action == 'RESOLVE' and status == 'ACKNOWLEDGE', 'Invalid incident transition')
        record = {'sequence': len(records) + 1, 'previous_sha256': records[-1]['sha256'] if records else '0' * 64, 'environment': env['name'], 'code': code, 'action': action, 'revision': expected_revision + 1, 'actor': actor, 'at_utc': now(), 'independent_operator_verified': False}
        record['sha256'] = sha(encoded(record))
        with path.open('ab') as f:
            f.write(encoded(record) + b'\n')
            f.flush()
            os.fsync(f.fileno())
        return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['observe', 'quarantine', 'resume', 'backup', 'restore', 'incident'])
    parser.add_argument('--environment', choices=['local', 'sandbox'], default='local')
    parser.add_argument('--quarantine-id')
    parser.add_argument('--backup-directory', type=Path)
    parser.add_argument('--code', choices=CODES)
    parser.add_argument('--transition', choices=['OPEN', 'ACKNOWLEDGE', 'RESOLVE'])
    parser.add_argument('--expected-revision', type=int)
    parser.add_argument('--actor')
    args = parser.parse_args()
    env = environment(args.environment)
    try:
        if args.action == 'observe':
            snapshot = observe(env)
            result = {'snapshot': snapshot, 'alerts': alerts(snapshot), 'messages_sent': 0}
        elif args.action == 'quarantine':
            result = quarantine(env)
        elif args.action == 'resume':
            result = resume(env, args.quarantine_id)
        elif args.action == 'backup':
            folder, manifest = backup(env)
            result = {'private_backup_directory': str(folder.relative_to(ROOT)), 'tables': manifest['tables'], 'rows': manifest['rows'], 'encrypted': False, 'offsite': False}
        elif args.action == 'restore':
            manifest = verify_bundle(args.backup_directory)
            require(manifest['environment'] == args.environment, 'Backup environment mismatch')
            result = restore(args.backup_directory)
        else:
            result = incident(env, args.code, args.transition, args.expected_revision, args.actor or '')
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError):
        parser.exit(1, 'Local operation failed; private output omitted. Inspect task-owned state; no volume was deleted.\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
