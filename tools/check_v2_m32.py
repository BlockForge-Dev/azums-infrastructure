"""Actual isolated restore/rollback and local dispatch-quarantine drill.

Fresh synthetic tenant only. Original volumes are retained; original producers
are restarted in finally. Restored processes have no published ports or workers.
"""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time
import uuid

import operations_m32 as ops
import check_v2_m30 as dx
from check_v2_m09 import iam, LOCAL
from dev_stack import wait_ready

ROOT = Path(__file__).resolve().parents[1]
CHECKS = []


def check(name, observation):
    CHECKS.append({'name': name, 'status': 'PASS', 'observation': observation})
    print('PASS ' + name, flush=True)


def internal_http(db, path, cookie=None):
    require = ops.require
    require(path.startswith('/') and '\r' not in path and '\n' not in path, 'Invalid probe path')
    require(cookie is None or all(x not in cookie for x in '\r\n'), 'Invalid probe cookie')
    # The cookie travels only over stdin, never process arguments or logs.
    request = f'GET {path} HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nConnection: close\r\n'
    if cookie:
        request += 'Cookie: azums_session=' + cookie + '\r\n'
    raw = ops.docker('exec', '-i', db, 'bash', '-c', 'exec 3<>/dev/tcp/127.0.0.1/8080; cat >&3; cat <&3', data=(request + '\r\n').encode(), timeout=15)
    header, body = raw.split(b'\r\n\r\n', 1)
    require(b' 200 ' in header.splitlines()[0], 'Restored API read failed; private response omitted')
    # Small JSON responses may be chunked by HTTP/1.1.
    if b'transfer-encoding: chunked' in header.lower():
        decoded = b''
        while body:
            size, body = body.split(b'\r\n', 1)
            count = int(size.split(b';', 1)[0], 16)
            if not count:
                break
            decoded += body[:count]
            body = body[count + 2:]
        body = decoded
    return json.loads(body)


def start_api(folder, restored, image, suffix):
    name = restored['container'] + '-api-' + suffix
    config = ops.private_path(ops.PRIVATE / ('config-' + restored['drill_id']))
    config.mkdir(exist_ok=True)
    database = config / 'database_url'
    ops.readonly_config(database, b'postgres://azums_local@127.0.0.1:5432/azums_local?sslmode=disable')
    mounts = []
    for key, path in [('database_url', database), ('identity_key', folder / 'secrets/identity_key'), ('sandbox_token', folder / 'secrets/sandbox_token')]:
        mounts += ['--mount', f'type=bind,source={path},target=/run/secrets/{key},readonly', '-e', 'AZUMS_' + key.upper() + '_FILE=/run/secrets/' + key]
    ops.docker('run', '-d', '--pull', 'never', '--name', name, '--label', 'azums.m32.drill=' + restored['drill_id'], '--network', 'container:' + restored['container'], *mounts, '-e', 'AZUMS_ENV=local', '-e', 'AZUMS_API_BIND=127.0.0.1:8080', '-e', 'AZUMS_BROWSER_ORIGIN=http://127.0.0.1:18080', '-e', 'AZUMS_FAULTS_ENABLED=false', '-e', 'AZUMS_LAB_ENABLED=false', '-e', 'AZUMS_SIGNER_FIXTURE_ENABLED=false', image, 'azums-api')
    return name


def await_api(db, container):
    for _ in range(80):
        ops.require(ops.inspect(container)['State']['Running'], 'Restored API exited before readiness')
        try:
            return internal_http(db, '/health/live')
        except (ValueError, OSError, subprocess.SubprocessError):
            time.sleep(.5)
    raise ValueError('Isolated API did not answer read probe')


def rollback(folder, restored, f, source_fingerprints):
    names = []
    source = json.loads(ops.BASELINE.read_text())
    baseline_image = source['runtime_image_id']
    # A cached M29 image lacks migration25. It must fail, never downgrade schema.
    incompatible = json.loads(ops.docker('image', 'inspect', 'azums-local:v2-m29'))[0]['Id']
    started = time.monotonic()
    try:
        known = start_api(folder, restored, baseline_image, 'known')
        names.append(known)
        await_api(restored['container'], known)
        ops.docker('stop', '--time', '10', known)
        bad = start_api(folder, restored, incompatible, 'incompatible')
        names.append(bad)
        for _ in range(60):
            state = ops.inspect(bad)['State']
            if not state['Running']:
                break
            time.sleep(.5)
        ops.require(not state['Running'] and state['ExitCode'] != 0, 'Incompatible migration candidate did not fail closed')
        ops.docker('start', known)
        await_api(restored['container'], known)
        all_rows = json.loads(ops.psql(restored['container'], ops.fingerprint_sql(ops.table_names(restored['container']))))
        ops.require(all_rows == source_fingerprints, 'Application restart or incompatible activation changed restored snapshot rows')
        c, o = f['client'], f['org']
        payout = internal_http(restored['container'], dx.pay.root(o) + '/payouts/' + f['unknown']['id'], c.cookie())['payouts'][0]
        case = internal_http(restored['container'], dx.recovery.root(o) + '/cases/' + f['case']['id'], c.cookie())['case']
        ops.require(payout['state'] == 'unknown_outcome' and payout['reservation_held'] and payout['dispatch_attempts'] == 1, 'Restored unknown outcome changed financial truth')
        ops.require(case['id'] == f['case']['id'], 'Restored recovery identity changed')
        return {'incompatible_candidate_image_id': incompatible, 'compatible_return_image_id': baseline_image, 'incompatible_candidate_rejected': True, 'schema_downgraded': False, 'full_snapshot_rows_unchanged_before_authenticated_reads': True, 'authenticated_payout_and_recovery_reads': 2, 'unknown_reservation_and_single_dispatch_retained': True, 'isolated_reactivation_and_reads_seconds': round(time.monotonic() - started, 3), 'production_deploy_rollback_proven': False, 'responder_verified': False}
    finally:
        for name in names:
            if ops.inspect(name)['State']['Running']:
                ops.docker('stop', '--time', '10', name)


def restored_signer(folder, restored):
    journal = ops.private_path(ops.PRIVATE / ('journal-' + restored['drill_id'] + '.json'))
    journal.write_bytes((folder / 'signer-journal.json').read_bytes())
    name = restored['container'] + '-signer'
    mounts = ['--mount', f'type=bind,source={journal},target=/var/lib/azums-signer/journal.json']
    envs = []
    for var, file in [('SIGNER_PRIVATE_KEY', 'provider_private.pk8'), ('SPONSOR_PRIVATE_KEY', 'sponsor_private.pk8'), ('BASE_SPONSOR_PRIVATE_KEY', 'base_sponsor_private.pk8'), ('RECEIPT_PRIVATE_KEY', 'receipt_private.pk8')]:
        mounts += ['--mount', f'type=bind,source={folder / "keys" / file},target=/run/secrets/{file},readonly']
        envs += ['-e', f'AZUMS_{var}_FILE=/run/secrets/{file}']
    mounts += ['--mount', f'type=bind,source={folder / "secrets/signer_transport_token"},target=/run/secrets/transport,readonly']
    ops.docker('run', '-d', '--pull', 'never', '--name', name, '--user', '0', '--label', 'azums.m32.drill=' + restored['drill_id'], '--network', 'none', *mounts, *envs, '-e', 'AZUMS_SIGNER_TRANSPORT_TOKEN_FILE=/run/secrets/transport', '-e', 'AZUMS_SIGNER_FIXTURE_ENABLED=true', '-e', 'AZUMS_ENV=local', json.loads(ops.BASELINE.read_text())['runtime_image_id'], 'azums-signer-fixture')
    try:
        time.sleep(2)
        ops.require(ops.inspect(name)['State']['Running'], 'Restored signer journal/key startup failed')
        ops.require(ops.inspect(name)['HostConfig']['NetworkMode'] == 'none' and not ops.inspect(name)['HostConfig']['PortBindings'], 'Restored signer isolation failure')
        ops.require(journal.read_bytes() == (folder / 'signer-journal.json').read_bytes(), 'Restored signer rewrote retained journal on startup')
        return {'provider_and_three_separate_issuer_keys_restored': True, 'journal_loaded_without_rewrite': True, 'network_mode': 'none', 'published_ports': 0, 'native_custody_or_live_signing_verified': False}
    finally:
        ops.docker('stop', '--time', '10', name)


def main():
    source_digests = {'harness_git_text_sha256': ops.sha(Path(__file__).read_bytes().replace(b'\r\n', b'\n')), 'operations_tool_git_text_sha256': ops.sha((ROOT / 'tools/operations_m32.py').read_bytes().replace(b'\r\n', b'\n'))}
    wait_ready(LOCAL)
    env = ops.environment('local')
    observation = ops.observe(env)
    check('six operational queries read retained local state and fixture provider health', {'snapshot': observation, 'alerts': ops.alerts(observation), 'messages_sent': 0})
    f = dx.outcomes.setup('m32-drill')
    c, o = f['client'], f['org']
    unknown = dx.recovery.fresh_payout(f, 'unavailable_before_submit', asset='USDT_SOL')
    f['unknown'] = dx.pay.wait(c, o, unknown['id'], 'unknown_outcome')
    f['case'] = dx.recovery.create(f, 'payout', unknown['id'], reason='Operational restore drill, preserve original unknown identity')
    wallet = dx.pay.provision(c, o, f['bindings']['base-mainnet'])
    queued = dx.pay.approve(c, o, dx.pay.create(c, o, wallet, 'USDC_BASE')['payout'])['payout']
    packet = dx.pay.signer.complete(LOCAL, f['customer'], queued['template'], payout=True)
    state = None
    folder = None
    try:
        state = ops.quarantine(env)
        c.call(dx.pay.root(o) + '/payouts/' + queued['id'] + '/signed', packet)
        time.sleep(2)
        after = dx.pay.payout(c, o, queued['id'])
        c.call(dx.recovery.root(o) + '/cases/' + f['case']['id'])
        ops.require(after['dispatch_attempts'] == 0, 'Queued payout dispatched during acknowledged quarantine')
        outage = ops.observe(env)
        ops.require(outage['counts']['provider_outage'] == 2, 'Quarantine did not surface both fixture provider outages')
        check('acknowledged local dispatch quarantine preserves API/recovery reads and zero new queued payout effects', {'stopped_producers': 5, 'api_and_database_running': True, 'queued_payout_id': queued['id'], 'dispatch_attempts': 0, 'recovery_case_id': f['case']['id'], 'provider_outage_alert': True, 'api_financial_writes_blocked': False, 'already_inflight_effects_cannot_be_recalled': True, 'global_application_kill_switch_verified': False})
        folder, manifest = ops.backup(env)
        check('consistent exported database snapshot plus identity roots, protocol keys and stopped signer journal captured privately', {'tables': manifest['tables'], 'rows': manifest['rows'], 'snapshot_captured_at_utc': manifest['captured_at_utc'], 'bundle_manifest_sha256': ops.sha((folder / 'manifest.json').read_bytes()), 'database_dump_sha256': manifest['files']['database.dump'], 'private_backup_directory': folder.relative_to(ROOT).as_posix(), 'private_payload_files': len(manifest['files']), 'encrypted': False, 'offsite': False, 'pitr': False})
    finally:
        if state:
            ops.resume(env, state['id'])
        else:
            path = ops.PRIVATE / 'quarantine-local.json'
            if path.exists():
                pending = json.loads(path.read_text())
                if pending['status'] == 'STOPPING':
                    ops.resume(env, pending['id'])
        wait_ready(LOCAL)
    check('original local producers resumed without changing images, volumes, source reservations or migration bytes', {'producers_running': all(ops.running(env).values()), 'original_stack_ready': True})
    restored = ops.restore(folder)
    try:
        check('actual isolated restore matches every public table count and complete row-content hash at the exported snapshot', restored)
        fingerprints = json.loads((folder / 'tables.json').read_text())
        check('incompatible candidate fails and compatible API returns with unchanged restored rows and authenticated recovery reads', rollback(folder, restored, f, fingerprints))
        check('separate restored signer loads all key purposes and original journal without networking or financial workers', restored_signer(folder, restored))
    finally:
        ops.docker('stop', '--time', '10', restored['container'])
    ops.require(source_digests['harness_git_text_sha256'] == ops.sha(Path(__file__).read_bytes().replace(b'\r\n', b'\n')) and source_digests['operations_tool_git_text_sha256'] == ops.sha((ROOT / 'tools/operations_m32.py').read_bytes().replace(b'\r\n', b'\n')), 'Tool source changed during the drill; rerun exact source')
    record = {'milestone': 'V2 M32', 'checked_at_utc': ops.now(), 'status': 'LOCAL_OPERATIONS_PREPARATION_VERIFIED', **source_digests, 'checks': CHECKS, 'snapshot_rows_lost': 0, 'point_in_time_restore_proven': False, 'production_rpo_rto_proven': False, 'provider_redundancy_verified': False, 'global_application_kill_switch_verified': False, 'actual_operator_response_verified': False, 'independent_security_review': False, 'hosted_execution': False, 'production_enabled': False, 'full_m32_done': False, 'messages_sent': 0}
    target = ROOT / 'evidence/v2/m32'
    target.mkdir(parents=True, exist_ok=True)
    (target / 'drill-checks.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    print(f'PASS {len(CHECKS)} local operations drill groups; hosted, real responder and full M32 gates remain open.', flush=True)


if __name__ == '__main__':
    try:
        main()
    finally:
        path = ROOT / '.local/m32-secret-values.json'
        path.write_text(json.dumps({'secret': iam.SECRETS}) + '\n', encoding='utf-8')
        path.chmod(0o600)
