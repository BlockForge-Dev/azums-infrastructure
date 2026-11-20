"""Financial lifecycle acceptance against an isolated, pinned engineering runtime.

Creates 100 fixture wallets, then joins selected wallets to collections, partial
checkout, sponsored payout, treasury, outcome, recovery and billing records. This
is a software fault experiment, never provider, native-chain or pilot acceptance.
No staging/production endpoint or credential is accepted. Volumes are retained.
"""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
import contextlib
import hashlib
import json
import os
import secrets
import socket
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]


def now():
    return datetime.now(timezone.utc).isoformat()


def main():
    import dev_stack
    baseline = json.loads((ROOT / 'evidence/v2/m30/release.json').read_text())
    image = 'azums-local:v2-m30'
    image_id = subprocess.check_output(['docker', 'image', 'inspect', image, '--format', '{{.Id}}'], text=True).strip()
    assert image_id == baseline['runtime_image_id'], 'Frozen engineering runtime differs; do not substitute a hosted runtime'
    run = uuid.uuid4().hex[:12]
    folder = ROOT / '.local/platform-reliability' / run
    folder.mkdir(parents=True)
    if os.name == 'nt':
        owner = subprocess.check_output(['whoami'], text=True).strip()
        subprocess.run(['icacls', str(folder), '/inheritance:r', '/grant:r', owner + ':(OI)(CI)F', 'SYSTEM:(OI)(CI)F'], check=True, stdout=subprocess.DEVNULL)
    env = dev_stack.environment('local', 'v2-m30')
    env['AZUMS_PROJECT_NAME'] = 'azums-platform-proof-' + run
    for name in ['API', 'LAB', 'SIGNER', 'DATABASE']:
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            env[f'AZUMS_{name}_PORT'] = str(sock.getsockname()[1])
    env['AZUMS_BROWSER_ORIGIN'] = 'http://127.0.0.1:' + env['AZUMS_API_PORT']
    env['AZUMS_SECRET_DIRECTORY'] = (folder / 'secrets').relative_to(ROOT).as_posix()
    env['AZUMS_SIGNER_KEY_DIRECTORY'] = (folder / 'signer').relative_to(ROOT).as_posix()
    # Replace the shared dictionary before importing helper modules. No default
    # azums-m06 project or hosted environment is started or stopped.
    def isolated_environment(name, image=None):
        if name == 'local':
            return dict(env)
        # Imported legacy helpers declare this constant but selected scenarios
        # never use it. Make any accidental use fail locally, never fall back.
        return {**env, 'AZUMS_PROJECT_NAME': env['AZUMS_PROJECT_NAME'] + '-not-started', 'AZUMS_API_PORT': '0', 'AZUMS_LAB_PORT': '0', 'AZUMS_SIGNER_PORT': '0', 'AZUMS_SECRET_DIRECTORY': '.local/nonexistent-platform-proof-' + run}
    dev_stack.environment = isolated_environment
    import check_v2_m29 as billing
    from check_v2_m09 import LOCAL, iam
    assert LOCAL['AZUMS_PROJECT_NAME'] == env['AZUMS_PROJECT_NAME']
    pay, checkout, sweep = billing.pay, billing.checkout, billing.sweep
    financial = billing.sponsor.financial
    report = {'format': 'azums-platform-financial-proof-v1', 'started_at': now(), 'status': 'INCOMPLETE', 'scope': 'ISOLATED_FROZEN_ENGINEERING_RUNTIME', 'runtime_image_id': image_id, 'runtime_source_commit': baseline['source_commit'], 'current_source_commit': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(), 'current_source_uncommitted': bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT, text=True).strip()), 'real_provider_requests': 0, 'hosted_databases_touched': False, 'native_chain_verified': False, 'production_pilot_passed': False, 'checks': []}
    (folder / 'context.json').write_text(json.dumps({'project': env['AZUMS_PROJECT_NAME'], 'ports': {k: v for k, v in env.items() if k.endswith('_PORT')}, 'image_id': image_id}, indent=2))

    def check(name, work):
        started = time.monotonic()
        result = work()
        report['checks'].append({'name': name, 'status': 'PASS', 'elapsed_seconds': round(time.monotonic() - started, 3), 'evidence': result})
        (folder / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
        print('PASS ' + name, flush=True)
        return result

    try:
        secret = folder / 'secrets'
        secret.mkdir()
        password = secrets.token_hex(32)
        values = {key: secrets.token_hex(32) for key in ['sandbox_token', 'identity_key', 'lab_token', 'billing_psp_key', 'signer_transport_token']}
        values.update(postgres_password=password, database_url=f'postgres://azums_local:{password}@postgres:5432/azums_local', database_url_host=f'postgres://azums_local:{password}@127.0.0.1:' + env['AZUMS_DATABASE_PORT'] + '/azums_local')
        for name, value in values.items():
            (secret / name).write_text(value)
        signer = folder / 'signer'
        signer.mkdir()
        with (folder / 'runtime.log').open('w') as log:
            for operation in ['init-provider', 'init-sponsor', 'init-base-sponsor', 'init-receipt']:
                subprocess.run(['docker', 'run', '--rm', '--network', 'none', '--user', '0', '--mount', f'type=bind,source={signer},target=/setup', image_id, 'azums-signer-fixture', operation, '/setup'], check=True, stdout=log, stderr=log)
            subprocess.run(['docker', 'compose', 'up', '-d', '--no-build', '--pull', 'never', '--scale', 'worker=2'], cwd=ROOT, env=env, check=True, stdout=log, stderr=log)
        dev_stack.wait_ready(env)
        os.environ.update(env)
        with (folder / 'private-operations.log').open('w', encoding='utf-8') as log, contextlib.redirect_stdout(log), contextlib.redirect_stderr(log):
            f = billing.outcomes.setup('platform-proof-' + run)
            c, org = f['client'], f['org']
            report['organization_id'] = org
            (folder / 'account.json').write_text(json.dumps(pay.private(f['actor'])))
            root = pay.root(org)

            def wallets():
                network = ['solana-mainnet'] * 49 + ['base-mainnet'] * 49
                c.fixture_budget(110)
                with ThreadPoolExecutor(max_workers=6) as pool:
                    ids = list(pool.map(lambda item: pay.wallets.create(c, org, f['bindings'][item[1]], customer=f'proof_customer_{item[0]}')['wallet_id'], enumerate(network)))
                rows = checkout.until(lambda: (v if len(v := c.call(root + '/wallets')['wallets']) == 100 and all(w['state'] == 'provisioned_fixture' for w in v) else None))
                assert len({w['id'] for w in rows}) == 100
                assert len({w['receipt']['provider_wallet_reference'] for w in rows}) == 100
                assert all(w['dispatch_attempts'] == 1 and w['address'] is None and not w['live_deposits_enabled'] for w in rows)
                assert len(ids) == 98
                public = (signer / 'provider_public.hex').read_text().strip()
                for network_id in ['solana-mainnet', 'base-mainnet']:
                    receipt = next(w['receipt'] for w in rows if w['network_id'] == network_id)
                    subprocess.run(['node', 'tools/verify_wallet_fixture.cjs'], cwd=ROOT, input=json.dumps({'receipt': receipt, 'provider_public_key': public}).encode(), check=True, stdout=subprocess.DEVNULL)
                return {'wallet_ids': [w['id'] for w in rows], 'distinct_provider_receipts': 100, 'real_addresses_created': 0, 'independent_protocol_verifiers': 2}
            wallet_proof = check('100 customer fixture wallets retain unique original mappings', wallets)
            financial.control(c, org)
            billing.change(f)
            cases = []
            for asset in ['USDC_SOL', 'USDT_SOL', 'USDC_BASE']:
                network = 'base-mainnet' if asset == 'USDC_BASE' else 'solana-mainnet'
                wallet = f['wallets'][network]
                label = 'platform_' + asset + '_' + run
                account = '0x' + hashlib.sha256(label.encode()).hexdigest()[:40] if asset == 'USDC_BASE' else checkout.public_id(label)
                kind = 'base_fixture' if asset == 'USDC_BASE' else 'solana_fixture'
                pack = checkout.base.PACK if asset == 'USDC_BASE' else checkout.sol.PACK
                destination = checkout.destinations.assign(c, org, wallet, f['assets'][asset])['destination_id']
                stream = c.call(root + ('/base-indexer' if asset == 'USDC_BASE' else '/solana-indexer') + '/streams', {'name': label, 'anchor_hash': pack['anchor_hash'], ('anchor_block' if asset == 'USDC_BASE' else 'anchor_slot'): 100, ('watch_addresses' if asset == 'USDC_BASE' else 'watch_token_accounts'): [account]}, expected=201)['stream_id']
                collection = checkout.collections.register(c, org, destination, kind, stream, account)['collection_id']
                case = {'label': label, 'asset': asset, 'raw': '2000000', 'kind': kind, 'network': network, 'wallet_id': wallet, 'account': account, 'stream': stream, 'collection_id': collection, 'destination_id': destination, 'token_identifier': f['assets'][asset]['token_identifier']}
                cases.append(case)
                def deposit(case=case, asset=asset):
                    order = checkout.create(c, org, case, amount='2')['order']
                    page = checkout.feed(c, org, case, raw='1000000')
                    partial = checkout.await_order(c, org, order['id'], 'partially_paid_fixture')
                    assert partial['summary']['remaining_raw'] == '1000000'
                    block = page['blocks'][0]['primary']['block']['result']
                    parent = block['blockhash'] if case['kind'] == 'solana_fixture' else block['hash']
                    revision = 2 if case['kind'] == 'solana_fixture' else 3
                    checkout.feed(c, org, case, raw='1000000', number=102, parent=parent, revision=revision)
                    paid = checkout.await_order(c, org, order['id'], 'paid_fixture')
                    allocations = c.call(root + '/payment-orders/' + order['id'] + '/allocations')['allocations']
                    assert len(allocations) == 2 and paid['summary']['finalized_on_time_raw'] == '2000000'
                    assert not paid['financial_credit_created'] and not paid['merchant_invoice_settled']
                    return {'asset': asset, 'order_id': order['id'], 'collection_id': case['collection_id'], 'finalized_raw': '2000000', 'allocations': len(allocations), 'customer_ledger_credit_asserted': False}
                check(asset + ' partial checkout completes only after both finalized deposits', deposit)
            source = cases[0]
            financial.policy(c, org, [source['wallet_id']], 'USDC_SOL')
            billing.sponsor.policy(c, org)
            billing.sponsor.control(c, org)
            def payout():
                p = pay.create(c, org, source['wallet_id'], amount='500001')['payout']
                billing.sponsor.request(c, org, p)
                p = pay.approve(c, org, p)['payout']
                packet, _ = pay.signed(c, org, p, f['customer'])
                pay.independent(packet)
                done = pay.wait(c, org, p['id'], 'chain_finalized_fixture')
                assert done['dispatch_attempts'] == 1 and not done['actual_payout_verified']
                obligation = billing.outcomes.create(f, '500001')
                obligation = billing.outcomes.ack(f, billing.outcomes.allocation(f, obligation, [('payout', done['id'], '500001')]))
                receipt = billing.receipts.create(f, obligation)
                billing.receipts.wait(f, receipt['id'])
                verified = billing.receipts.independent(billing.receipts.get(f, receipt['id'], True))
                assert not verified['native_chain_verified']
                return {'payout_id': done['id'], 'receipt_id': receipt['id'], 'amount_raw': '500001', 'dispatch_attempts': 1, 'native_chain_verified': False}
            check('customer-authorized sponsored payout joins an independently verified protocol receipt', payout)
            def treasury():
                rows = c.call(root + '/wallets')['wallets']
                treasury_wallet = next(w['id'] for w in rows if w['network_id'] == 'solana-mainnet' and w['id'] != source['wallet_id'])
                assert treasury_wallet in wallet_proof['wallet_ids']
                t = c.call(sweep.root(org), {'wallet_id': treasury_wallet}, expected=201)['treasury']
                proof = sweep.treasury_proof(LOCAL, f['customer'], t['challenge'])
                sweep.independent(t, proof['customer_signature'])
                t = c.call(sweep.root(org) + '/accounts/' + t['id'] + '/confirm', {'expected_revision': 0, **proof})['treasury']
                financial.policy(c, org, [source['wallet_id']], recipients=['fixture_wallet_vendor', t['recipient_reference']])
                proposal = sweep.evaluate(c, org, sweep.newrule(c, org, source, t))['proposal']
                p, _ = sweep.execute(c, org, proposal, f['customer'])
                pay.wait(c, org, p['id'], 'chain_finalized_fixture')
                checkout.until(lambda: sweep.proposal(c, org, proposal['id'])['state'] == 'settled')
                return {'proposal_id': proposal['id'], 'payout_id': p['id'], 'treasury_id': t['id'], 'customer_destination_proof_verified': True}
            check('manual treasury sweep preserves customer destination authority', treasury)
            def invoice():
                billing.reconcile(f)
                value = billing.close(f)['invoice']
                billing.independent(value)
                billing.balanced(f)
                doc = json.loads(value['document'])
                assert not doc['customer_principal_used'] and not doc['production_invoice']
                return {'invoice_id': value['id'], 'document_sha256': value['document_sha256'], 'total_minor': doc['total_minor'], 'customer_principal_used': False}
            check('canonical usage produces a balanced exact infrastructure invoice', invoice)
        # Existing adversarial harnesses exercise actual local APIs and preserve
        # original identities; each writes only into this run's private folder.
        for scenario in ['payout_ack_loss', 'rpc_outage', 'signer_rejection', 'webhook_ack_loss']:
            # Each existing harness registers the same synthetic label by
            # default. Isolate identities across scenarios in this shared DB.
            original_signup = iam.signup
            iam.signup = lambda label, original=original_signup, suffix=scenario: original(label + '-' + suffix)
            os.environ['AZUMS_EVIDENCE_DIRECTORY'] = str(folder / 'faults' / scenario)
            with (folder / (scenario + '.log')).open('w', encoding='utf-8') as log, contextlib.redirect_stdout(log), contextlib.redirect_stderr(log):
                before = len(billing.recovery.SAMPLES['scenarios'])
                billing.recovery.main(scenario)
                observations = billing.recovery.SAMPLES['scenarios'][before:]
                report['checks'].append({'name': scenario, 'status': 'PASS', 'observations': observations})
            iam.signup = original_signup
            print('PASS ' + scenario, flush=True)
        report['status'] = 'PASS'
    finally:
        assert env['AZUMS_PROJECT_NAME'] == 'azums-platform-proof-' + run
        cleanup = subprocess.run(['docker', 'compose', 'down'], cwd=ROOT, env=env, capture_output=True)
        report.update(finished_at=now(), containers_stopped=cleanup.returncode == 0, volumes_retained=True)
        (folder / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
        # Only the explicit redacted report is suitable for checked-in evidence.
        print(json.dumps({'status': report['status'], 'report': str(folder / 'report.json'), 'scope': report['scope'], 'checks': len(report['checks'])}), flush=True)


if __name__ == '__main__':
    main()
