"""Two scripted wallet-to-treasury trials per asset on the frozen M30 runtime.

Measures local helpers/polling, never human setup or real payment performance.
Fresh synthetic tenant only; no service stop, migration or deployment.
"""
from datetime import datetime, timezone
from pathlib import Path
import json
import time
import uuid

import benchmark_m33 as benchmark
import check_v2_m30 as dx
from check_v2_m09 import iam, LOCAL
from dev_stack import wait_ready

ROOT = Path(__file__).resolve().parents[1]
pay = dx.pay
billing = dx.billing
financial = billing.sponsor.financial


def now():
    return datetime.now(timezone.utc).isoformat()


def main():
    assert not (ROOT / 'evidence/v2/m33/observations.json').exists() and not (ROOT / 'evidence/v2/m33/report').exists(), 'Canonical release evidence already exists; preserve it and use a separate checkout for a new run'
    wait_ready(LOCAL)
    w = benchmark.load(benchmark.WORKLOAD)
    baseline = benchmark.load(ROOT / 'evidence/v2/m30/release.json')
    import subprocess
    image = subprocess.run(['docker', 'inspect', 'azums-m06-api-1', '--format', '{{.Image}}'], capture_output=True, check=True).stdout.decode().strip()
    assert image == baseline['runtime_image_id'], 'Record a distinct runtime instead of reusing this target'
    hashes = {name: benchmark.sha((ROOT / name).read_bytes().replace(b'\r\n', b'\n')) for name in ['tools/check_v2_m33.py', 'tools/benchmark_m33.py']}
    started = now()
    setup_at = time.perf_counter_ns()
    f = dx.outcomes.setup('m33-scripted-demo')
    c, o = f['client'], f['org']
    root = pay.root(o)
    bootstrap_ns = str(time.perf_counter_ns() - setup_at)
    private = {'owner': pay.private(f['actor']), 'org': o, 'trials': []}
    (ROOT / '.local/m33-browser-fixtures.json').write_text(json.dumps(private, indent=2) + '\n', encoding='utf-8')
    treasuries = {}
    for net, wallet in f['wallets'].items():
        t = c.call(dx.sweep.root(o), {'wallet_id': wallet}, expected=201)['treasury']
        proof = dx.sweep.treasury_proof(LOCAL, f['customer'], t['challenge'])
        dx.sweep.independent(t, proof['customer_signature'])
        treasuries[net] = c.call(dx.sweep.root(o) + '/accounts/' + t['id'] + '/confirm', {'expected_revision': 0, **proof})['treasury']
    financial.control(c, o)
    billing.change(f, 'fixture_standard_v2')
    wallet_sets = {a['asset_id']: [f['wallets'][a['network_id']]] for a in w['assets']}
    billing.base_sponsor.ACCOUNTS[o] = []
    trials, invoices = [], []
    run_id = str(uuid.uuid4())

    def sponsored(p, module):
        module.request(c, o, p)
        p = pay.approve(c, o, p)['payout']
        packet, _ = pay.signed(c, o, p, f['customer'])
        pay.independent(packet)
        p = pay.wait(c, o, p['id'], 'chain_finalized_fixture')
        assert p['dispatch_attempts'] == 1 and not p['actual_payout_verified']
        billing.reconcile(f)
        def cost_view():
            value = dx.api(f, '/developer/transactions/' + p['id'])
            return value if len(value['native_costs']) == 1 else None
        view = dx.checkout.until(cost_view)
        cost = view['native_costs'][0]
        assert cost['actual_native_cost_verified'] is False
        return p, {'payout_id': p['id'], 'unit': cost['unit'], 'modeled_cost_raw': cost['modeled_cost_raw'], 'actual_native_cost_verified': False, 'invoice_pass_through_minor': cost['invoice_pass_through_minor'], 'conversion_approved': cost['conversion_approved']}

    for asset in w['assets']:
        aid, net = asset['asset_id'], asset['network_id']
        for repetition in range(1, w['repetitions_per_asset'] + 1):
            stages, ids, costs = [], {}, []
            trial = {'asset_id': aid, 'repetition': repetition, 'status': 'SUCCEEDED', 'stages': stages, 'gas_samples': costs, 'invoice': None, 'identifiers': ids}
            def stage(name, work):
                assert name == w['stages'][len(stages)]
                before = time.perf_counter_ns()
                try:
                    result = work()
                except BaseException:
                    stages.append({'stage': name, 'elapsed_ns': str(time.perf_counter_ns() - before), 'status': 'FAILED'})
                    trial['status'] = 'FAILED'
                    raise
                stages.append({'stage': name, 'elapsed_ns': str(time.perf_counter_ns() - before), 'status': 'SUCCEEDED'})
                print(f'PASS {aid} trial {repetition}: {name}', flush=True)
                return result

            wallet = stage('wallet_provision', lambda: pay.provision(c, o, f['bindings'][net]))
            ids['wallet_id'] = wallet
            wallet_sets[aid].append(wallet)
            financial.policy(c, o, wallet_sets[aid], aid, recipients=['fixture_wallet_vendor', treasuries[net]['recipient_reference']])
            module = billing.base_sponsor if aid == 'USDC_BASE' else billing.sponsor
            if aid == 'USDC_BASE':
                account = c.call(module.root(o) + '/accounts', {'wallet_id': wallet, 'account_model': 'fixture_erc4337_v0_7_transfer_only'}, expected=201)['account_id']
                module.ACCOUNTS[o].append(account)
            module.policy(c, o)
            module.control(c, o)
            dest = stage('deposit_destination', lambda: dx.checkout.destinations.assign(c, o, wallet, f['assets'][aid])['destination_id'])
            ids['destination_id'] = dest
            case = {}
            def order_create():
                label = 'm33_' + uuid.uuid4().hex[:12]
                kind = 'base_fixture' if aid == 'USDC_BASE' else 'solana_fixture'
                account = '0x' + benchmark.sha(label.encode())[:40] if aid == 'USDC_BASE' else dx.checkout.public_id(label)
                pack = dx.checkout.base.PACK if aid == 'USDC_BASE' else dx.checkout.sol.PACK
                stream = c.call(root + ('/base-indexer' if aid == 'USDC_BASE' else '/solana-indexer') + '/streams', {'name': 'M33 scripted observations', 'anchor_hash': pack['anchor_hash'], ('anchor_block' if aid == 'USDC_BASE' else 'anchor_slot'): 100, ('watch_addresses' if aid == 'USDC_BASE' else 'watch_token_accounts'): [account]}, expected=201)['stream_id']
                collection = dx.checkout.collections.register(c, o, dest, kind, stream, account)['collection_id']
                case.update(label=label, asset=aid, raw=w['deposit_raw'], kind=kind, account=account, stream=stream, collection_id=collection, destination_id=dest, token_identifier=asset['token_identifier'], wallet_id=wallet, network=net)
                ids['collection_id'] = collection
                return dx.checkout.create(c, o, case)['order']
            order = stage('order_and_collection', order_create)
            ids['order_id'] = order['id']
            def deposit():
                dx.checkout.feed(c, o, case)
                return dx.checkout.await_order(c, o, order['id'], 'paid_fixture')
            stage('deposit_detection', deposit)
            def payout():
                p, cost = sponsored(pay.create(c, o, wallet, aid, amount=w['payout_raw'])['payout'], module)
                ids['payout_id'] = p['id']
                costs.append({'stage': 'sponsored_payout', **cost})
                return p
            p = stage('sponsored_payout', payout)
            def sweep():
                rule = dx.sweep.newrule(c, o, case, treasuries[net])
                proposal = dx.sweep.evaluate(c, o, rule)['proposal']
                assert proposal is not None
                ids['sweep_proposal_id'] = proposal['id']
                attached = dx.sweep.attach(c, o, proposal)
                p2, cost = sponsored(pay.payout(c, o, attached['payout_id']), module)
                dx.checkout.until(lambda: dx.sweep.proposal(c, o, proposal['id'])['state'] == 'settled')
                assert p2['recipient_reference'] == treasuries[net]['recipient_reference']
                ids['sweep_payout_id'] = p2['id']
                costs.append({'stage': 'manual_sweep', **cost})
            stage('manual_sweep', sweep)
            def receipt():
                obligation = dx.outcomes.create(f, w['payout_raw'], asset_id=aid)
                obligation = dx.outcomes.ack(f, dx.outcomes.allocation(f, obligation, [('payout', p['id'], w['payout_raw'])]))
                issued = dx.receipts.create(f, obligation)
                dx.receipts.wait(f, issued['id'])
                packet = dx.receipts.get(f, issued['id'], True)
                verified = dx.receipts.independent(packet)
                assert not verified['native_chain_verified'] and verified['payout_protocol_signatures_verified'] == 1
                ids['receipt_id'] = issued['id']
            stage('receipt_and_export', receipt)
            def recovery():
                fault = pay.create(c, o, f['wallets'][net], aid, scenario='commit_then_timeout')['payout']
                fault = pay.approve(c, o, fault)['payout']
                pay.signed(c, o, fault, f['customer'])
                before = pay.wait(c, o, fault['id'], 'unknown_outcome')
                assert before['reservation_held'] and before['dispatch_attempts'] == 1
                recovery_case = dx.recovery.create(f, 'payout', fault['id'])
                dx.recovery.action(f, recovery_case, 'lookup')
                after = pay.wait(c, o, fault['id'], 'chain_finalized_fixture')
                assert before['fixture_tx_id'] == after['fixture_tx_id'] and before['signed_sha256'] == after['signed_sha256'] and after['dispatch_attempts'] == 1
                ids.update(recovery_case_id=recovery_case['id'], recovery_payout_id=fault['id'])
            stage('recovery_lookup', recovery)
            def invoice():
                billing.reconcile(f)
                t = billing.close(f)['invoice']
                billing.independent(t, invoices)
                invoices.append(t)
                billing.balanced(f)
                doc = json.loads(t['document'])
                if int(t['outstanding_minor']) > 0:
                    billing.collect(f, t)
                    settled = billing.wait_attempt(f, t['id'], 'CONFIRMED_FIXTURE')
                    assert settled['outstanding_minor'] == '0' and settled['document'] == t['document']
                ids['invoice_id'] = t['id']
                trial['invoice'] = {'id': t['id'], 'document_sha256': t['document_sha256'], 'currency': 'USD', 'total_minor': doc['total_minor'], 'production_invoice': False, 'commercial_prices_approved': False, 'customer_principal_used': False}
            stage('infrastructure_invoice', invoice)
            trials.append(trial)
            private['trials'] = [t['identifiers'] for t in trials]
            (ROOT / '.local/m33-browser-fixtures.json').write_text(json.dumps(private, indent=2) + '\n', encoding='utf-8')
    assert hashes == {name: benchmark.sha((ROOT / name).read_bytes().replace(b'\r\n', b'\n')) for name in hashes}, 'Source changed during run'
    observations = {'format': 'azums-m33-observations-v1', 'run_id': run_id, 'organization_id': o, 'workload_sha256': benchmark.sha(benchmark.canonical(w)), 'runtime_source_commit': baseline['source_commit'], 'runtime_image_id': image, 'started_at_utc': started, 'finished_at_utc': now(), 'scripted_bootstrap_ns': bootstrap_ns, 'trials': trials, 'source_hashes': hashes, 'live_enabled': False, **dict.fromkeys(benchmark.ZERO_FLAGS, 0)}
    benchmark.validate(observations)
    output = ROOT / 'evidence/v2/m33'
    output.mkdir(parents=True, exist_ok=True)
    (output / 'observations.json').write_text(json.dumps(observations, indent=2) + '\n', encoding='utf-8')
    report = benchmark.write_reports(observations, output / 'report')
    print(f'PASS {len(trials)} scripted three-asset trials, {len(trials) * len(w["stages"])} stages; comparator/customer acceptance remains open.', flush=True)


if __name__ == '__main__':
    try:
        main()
    finally:
        (ROOT / '.local/m33-secret-values.json').write_text(json.dumps({'secret': iam.SECRETS}) + '\n', encoding='utf-8')
