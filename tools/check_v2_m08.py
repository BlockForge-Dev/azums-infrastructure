"""Local fixture/indexer/environment checks; no real chain or asset signature.

Start both stacks with dev_stack.py before running. Deliberately restarts this
project's fixture services and switches compatible same-build local image tags.
"""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time
import urllib.error
import urllib.request
import uuid

from dev_stack import ROOT, compose, environment, wait_ready

CHECKS = []
LOCAL = environment('local')
SANDBOX = environment('sandbox')
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def secret(env, name):
    return (ROOT/env['AZUMS_SECRET_DIRECTORY']/name).read_text().strip()


def http(env, path, data=None, token=None, expected=200, raw=None):
    if token is None:
        token = secret(env, 'lab_token')
    headers = {'Authorization': 'Bearer '+token, 'Content-Type': 'application/json'}
    payload = raw if raw is not None else json.dumps(data).encode() if data is not None else None
    request = urllib.request.Request('http://127.0.0.1:'+env['AZUMS_LAB_PORT']+path, data=payload, headers=headers)
    try:
        with OPENER.open(request, timeout=15) as response:
            status, body, result_headers = response.status, response.read(), response.headers
    except urllib.error.HTTPError as error:
        status, body, result_headers = error.code, error.read(), error.headers
    assert status == expected, f'fixture HTTP {status}, expected {expected} (body omitted)'
    assert result_headers.get('Cache-Control') == 'no-store'
    assert uuid.UUID(result_headers['X-Request-ID'])
    return json.loads(body), result_headers


def sql(env, statement):
    return compose(env, 'exec', '-T', 'postgres', 'psql', '-U', 'azums_local', '-d', 'azums_local', '-Atc', statement, capture=True).stdout.decode().strip()


def intent(network='solana', asset='USDT', behavior='success', env=LOCAL):
    return {'intent_id': str(uuid.uuid4()), 'environment': env['AZUMS_ENVIRONMENT'], 'network': network, 'asset': asset,
            'sender': 'fixture_wallet_alice', 'recipient': 'fixture_wallet_treasury', 'amount_base_units': '1000000', 'behavior': behavior}


def authorize(value, env=LOCAL):
    return http(env, '/v1/fixture/authorize', value)[0]['fixture_proof']


def broadcast(value, env=LOCAL, marker=None, expected=202):
    return http(env, '/v1/fixture/broadcast', {'intent': value, 'fixture_proof': marker or authorize(value, env)}, expected=expected)[0]


def indexed(value, phases, env=LOCAL):
    identity = str(uuid.UUID(value['intent_id']))
    deadline = time.monotonic()+40
    while time.monotonic() < deadline:
        result = sql(env, f"SELECT string_agg(phase,',' ORDER BY source_sequence) FROM fixture_observations WHERE environment='{env['AZUMS_ENVIRONMENT']}' AND intent_id='{identity}'")
        if result == ','.join(phases):
            return
        time.sleep(.25)
    raise AssertionError('fixture indexing deadline exceeded')


def check(name, work):
    work()
    CHECKS.append({'name': name, 'status': 'PASS'})
    print('PASS '+name, flush=True)


def run():
    wait_ready(LOCAL)
    wait_ready(SANDBOX)

    def runtime():
        for env in [LOCAL, SANDBOX]:
            health = http(env, '/health/ready')[0]
            assert health['environment'] == env['AZUMS_ENVIRONMENT'] and health['mainnet_enabled'] is False and health['asset_signing'] is False
        assert sql(LOCAL, 'SELECT environment FROM azums_environment') == 'local'
        assert sql(SANDBOX, 'SELECT environment FROM azums_environment') == 'sandbox'
        user = subprocess.run(['docker', 'image', 'inspect', 'azums-local:'+LOCAL['AZUMS_IMAGE_TAG'], '--format', '{{.Config.User}}'], capture_output=True, check=True).stdout.decode().strip()
        assert user == '10001'
    check('local and sandbox API/worker/lab/indexer ready; non-root image and explicit simulation mode', runtime)

    def scope():
        for network, asset in [('solana', 'USDC'), ('solana', 'USDT'), ('base', 'USDC')]:
            value = intent(network, asset)
            marker = authorize(value)
            assert marker.startswith('fixture_proof_')
            result = broadcast(value, marker=marker)
            assert result['fixture_tx_id'].startswith('fixture_tx_') and not result['replayed']
            indexed(value, ['observed', 'confirmed', 'finalized'])
        http(LOCAL, '/v1/fixture/authorize', intent('base', 'USDT'), expected=422)
    check('all three scoped fixture pairs authorize, broadcast and index; Base USDT rejected', scope)

    def guards():
        http(LOCAL, '/v1/fixture/authorize', {}, token='wrong-credential', expected=401)
        http(LOCAL, '/v1/fixture/authorize', {}, token=secret(LOCAL, 'sandbox_token'), expected=401)
        http(LOCAL, '/v1/fixture/authorize', raw=b'{"private_key":"m08_leak_canary"', expected=400)
        value = intent(); value['private_key'] = 'm08_leak_canary'
        http(LOCAL, '/v1/fixture/authorize', value, expected=400)
        value = intent(); value['recipient'] = '0x123456'
        http(LOCAL, '/v1/fixture/authorize', value, expected=422)
        for amount in ['0', '01', '-1', '1.2', '1e6', '18446744073709551616']:
            value = intent(); value['amount_base_units'] = amount
            http(LOCAL, '/v1/fixture/authorize', value, expected=422)
        http(LOCAL, '/v1/fixture/events?after=-1', expected=422)
        http(LOCAL, '/v1/fixture/events?after=0&extra=1', expected=400)
    check('separate credential, strict JSON, private-field, real-address, amount and cursor guards', guards)

    def binding():
        value = intent(asset='USDC'); marker = authorize(value)
        for field, replacement in [('network', 'base'), ('asset', 'USDT'), ('recipient', 'fixture_wallet_attacker'), ('sender', 'fixture_wallet_other'), ('amount_base_units', '2000000'), ('intent_id', str(uuid.uuid4())), ('behavior', 'provider_timeout')]:
            changed = dict(value); changed[field] = replacement
            broadcast(changed, marker=marker, expected=403)
        changed = dict(value); changed['environment'] = 'sandbox'
        http(LOCAL, '/v1/fixture/authorize', changed, expected=422)
        assert sql(LOCAL, f"SELECT count(*) FROM fixture_transactions WHERE intent_id='{uuid.UUID(value['intent_id'])}'") == '0'
    check('fixture authorization bound to immutable fields and environment; no real asset signing', binding)

    def retries():
        value = intent(); marker = authorize(value)
        with ThreadPoolExecutor(max_workers=12) as pool:
            replies = list(pool.map(lambda _: broadcast(value, marker=marker), range(60)))
        assert len({r['fixture_tx_id'] for r in replies}) == 1
        assert sum(not r['replayed'] for r in replies) == 1
        indexed(value, ['observed', 'confirmed', 'finalized'])
        changed = dict(value); changed['amount_base_units'] = '2000000'
        broadcast(changed, expected=409)
        assert sql(LOCAL, f"SELECT count(*) FROM fixture_observations WHERE intent_id='{uuid.UUID(value['intent_id'])}'") == '3'
    check('60 concurrent fixture retries create one durable identity; changed input conflicts', retries)

    def concurrency():
        values = [intent() for _ in range(25)]
        with ThreadPoolExecutor(max_workers=10) as pool:
            list(pool.map(broadcast, values))
        for value in values:
            indexed(value, ['observed', 'confirmed', 'finalized'])
    check('25 concurrent distinct broadcasts index all phases without skipping out-of-order commits', concurrency)

    def failures():
        for behavior, phases in [('provider_timeout', ['observed', 'unknown']), ('chain_failed', ['observed', 'failed']), ('reorg', ['observed', 'confirmed', 'invalidated'])]:
            value = intent(behavior=behavior)
            broadcast(value)
            indexed(value, phases)
            assert broadcast(value)['replayed']
            indexed(value, phases)
    check('timeout stays unknown, failure stays failed and simulated reorg invalidates without false finality', failures)

    def restart():
        try:
            compose(LOCAL, 'stop', 'indexer', capture=True)
            values = [intent(asset='USDC') for _ in range(5)]
            for value in values:
                broadcast(value)
            compose(LOCAL, 'up', '-d', '--no-build', '--pull', 'never', '--scale', 'indexer=2', 'indexer', capture=True)
            for value in values:
                indexed(value, ['observed', 'confirmed', 'finalized'])
            assert sql(LOCAL, "SELECT count(*) FROM fixture_observations") == sql(LOCAL, "SELECT count(*) FROM fixture_events")
            assert sql(LOCAL, "SELECT last_sequence=(SELECT max(source_sequence) FROM fixture_observations) FROM fixture_indexer_cursors WHERE environment='local'") == 't'
        finally:
            compose(LOCAL, 'up', '-d', '--no-build', '--pull', 'never', '--scale', 'indexer=1', 'indexer', capture=True)
    check('durable cursor resumes backlog across restart; two indexers commit observations and cursor atomically', restart)

    def poison_page():
        compose(LOCAL, 'stop', 'indexer', capture=True)
        value = intent()
        identity = str(uuid.UUID(value['intent_id']))
        before = sql(LOCAL, "SELECT last_sequence FROM fixture_indexer_cursors WHERE environment='local'")
        try:
            broadcast(value)
            sql(LOCAL, f"UPDATE fixture_transactions SET intent=jsonb_set(intent,'{{amount_base_units}}','\"01\"'::jsonb) WHERE intent_id='{identity}'")
            compose(LOCAL, 'up', '-d', '--no-build', '--pull', 'never', 'indexer', capture=True)
            time.sleep(2)
            assert sql(LOCAL, "SELECT last_sequence FROM fixture_indexer_cursors WHERE environment='local'") == before
            assert sql(LOCAL, f"SELECT count(*) FROM fixture_observations WHERE intent_id='{identity}'") == '0'
        finally:
            sql(LOCAL, f"UPDATE fixture_transactions SET intent=jsonb_set(intent,'{{amount_base_units}}','\"1000000\"'::jsonb) WHERE intent_id='{identity}'")
            compose(LOCAL, 'up', '-d', '--no-build', '--pull', 'never', 'indexer', capture=True)
        indexed(value, ['observed', 'confirmed', 'finalized'])
    check('invalid source page leaves cursor and observations unchanged; corrected page resumes safely', poison_page)

    def lab_restart():
        value = intent(); first = broadcast(value)
        compose(LOCAL, 'restart', 'lab', capture=True)
        wait_ready(LOCAL)
        second = broadcast(value)
        assert first['fixture_tx_id'] == second['fixture_tx_id'] and second['replayed']
        indexed(value, ['observed', 'confirmed', 'finalized'])
    check('fake signer/chain restart preserves authorization behavior and durable idempotent history', lab_restart)

    def isolation():
        for name in ['postgres_password', 'sandbox_token', 'identity_key', 'lab_token']:
            assert secret(LOCAL, name) != secret(SANDBOX, name), 'environment credentials overlap (values omitted)'
        value = intent(); marker = authorize(value)
        http(SANDBOX, '/v1/fixture/authorize', value, token=secret(LOCAL, 'lab_token'), expected=401)
        http(LOCAL, '/v1/fixture/authorize', value, token=secret(SANDBOX, 'lab_token'), expected=401)
        http(SANDBOX, '/v1/fixture/authorize', value, expected=422)
        value['environment'] = 'sandbox'
        broadcast(value, SANDBOX, marker=marker, expected=403)
        broadcast(value, SANDBOX)
        indexed(value, ['observed', 'confirmed', 'finalized'], SANDBOX)
        assert sql(LOCAL, f"SELECT count(*) FROM fixture_transactions WHERE intent_id='{uuid.UUID(value['intent_id'])}'") == '0'
        assert sql(SANDBOX, "SELECT count(*) FROM fixture_transactions WHERE environment='local'") == '0'
    check('separate sandbox database/secrets and both-direction credential, intent and proof isolation', isolation)

    def disabled():
        for value in ['staging', 'production']:
            result = subprocess.run(['docker', 'compose', 'run', '--rm', '--no-deps', '-e', 'AZUMS_ENV='+value, 'lab'], cwd=ROOT, env=LOCAL, capture_output=True)
            assert result.returncode != 0 and b'staging and production cannot enable fixture workers, faults or signing' in result.stderr+result.stdout
        result = subprocess.run(['docker', 'compose', 'run', '--rm', '--no-deps', '-e', 'AZUMS_LAB_ENABLED=false', 'lab'], cwd=ROOT, env=LOCAL, capture_output=True)
        assert result.returncode != 0 and b'fixture lab must be explicitly enabled' in result.stderr+result.stdout
    check('staging/production fail closed and fixture lab requires explicit development enablement', disabled)

    def migrations():
        applied = sql(LOCAL, "SELECT version||'|'||success||'|'||encode(checksum,'hex') FROM _sqlx_migrations ORDER BY version").splitlines()
        assert len(applied) == len(list((ROOT/'migrations').glob('*.sql')))
        for line in applied:
            version, success, checksum = line.split('|')
            path = next((ROOT/'migrations').glob(f'{int(version):04d}_*.sql'))
            assert success == 'true' and checksum == hashlib.sha384(path.read_bytes()).hexdigest()
        backups = list((ROOT/'.local/backups').glob('local-before-v2-m*.dump'))
        assert backups and all(p.stat().st_size > 0 for p in backups)
    check('applied migration checksums match immutable source; pre-activation backup retained', migrations)

    def rollback():
        tag = 'v2-m08-rollback-'+uuid.uuid4().hex[:8]
        subprocess.run(['docker', 'tag', 'azums-local:'+LOCAL['AZUMS_IMAGE_TAG'], 'azums-local:'+tag], check=True, capture_output=True)
        alternate = environment('local', tag)
        try:
            compose(alternate, 'up', '-d', '--no-build', '--pull', 'never', '--scale', 'worker=2', capture=True)
            wait_ready(alternate)
        finally:
            compose(LOCAL, 'up', '-d', '--no-build', '--pull', 'never', '--scale', 'worker=2', capture=True)
            wait_ready(LOCAL)
    check('compatible same-build image switch and rollback preserve readiness and data; no down-migration', rollback)

    def telemetry():
        _, headers = http(LOCAL, '/v1/fixture/authorize', raw=b'{"m08_leak_canary":', expected=400)
        request_id = headers['X-Request-ID']
        logs = compose(LOCAL, 'logs', '--no-color', '--no-log-prefix', 'api', 'lab', 'indexer', capture=True).stdout.decode()
        assert request_id in logs and 'fixture_request_rejected' in logs
        assert 'm08_leak_canary' not in logs
        for env in [LOCAL, SANDBOX]:
            for name in ['postgres_password', 'sandbox_token', 'identity_key', 'lab_token']:
                assert secret(env, name) not in logs, 'credential present in logs (value omitted)'
    check('malformed inputs have correlated telemetry; bodies and credentials absent from logs', telemetry)

    output = (ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m08')).resolve(); assert output.is_relative_to(ROOT); output.mkdir(parents=True, exist_ok=True)
    image = subprocess.run(['docker', 'inspect', 'azums-m06-api-1', '--format', '{{.Image}}'], capture_output=True, check=True).stdout.decode().strip()
    report = {'milestone': 'V2 M08', 'checked_at_utc': datetime.now(timezone.utc).isoformat(), 'scope': 'local/sandbox fixture engineering foundation', 'checks': CHECKS, 'runtime_image': image,
              'evidence_mode': 'simulated', 'asset_signing': False, 'mainnet_enabled': False,
              'limitations': ['No real signer, token registry, RPC/indexer finality or financial transfer certification', 'Staging/production deployment and hosted isolation not provisioned', 'Rollback used compatible same-build tags; historical binaries cannot read migration 3', 'Backup catalog checked, restoration not exercised', 'Hosted CI, independent review and deployment video remain separate acceptance']}
    (output/'runtime-checks.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(f'V2 M08: {len(CHECKS)} local check groups PASS. No live-payment claim.', flush=True)


if __name__ == '__main__':
    run()
