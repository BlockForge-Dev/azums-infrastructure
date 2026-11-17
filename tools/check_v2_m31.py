"""Reproduce M31 attacks against loopback development fixtures, never a live chain.

Creates fresh synthetic tenants and retained evidence. Does not stop services, edit
financial tables, load customer production keys, or enable a production route.
"""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
import copy
import hashlib
import json
import os
import subprocess
import uuid

import check_v2_m30 as dx
import check_v2_m20 as financial
import check_v2_m21 as sol_gas
import check_v2_m22 as base_gas
from check_v2_m09 import iam, sql, LOCAL, SANDBOX
from dev_stack import wait_ready

ROOT = Path(__file__).resolve().parents[1]
pay = dx.pay
billing = dx.billing
outcomes = dx.outcomes
sweep = dx.sweep
CHECKS = []


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def check(attack, name, work):
    observations = work()
    CHECKS.append({'attack': attack, 'name': name, 'status': 'PASS', 'observations': observations})
    print('PASS ' + attack + ': ' + name, flush=True)


def main():
    baseline = json.loads((ROOT / 'evidence/v2/m30/release.json').read_text())
    for env in [LOCAL, SANDBOX]:
        assert env['AZUMS_BROWSER_ORIGIN'] in ['http://127.0.0.1:18080', 'http://127.0.0.1:18090']
        wait_ready(env)
    for project in ['azums-m06', 'azums-v2-sandbox']:
        for service in ['api-1', 'worker-1', 'worker-2', 'lab-1', 'indexer-1', 'signer-fixture-1']:
            info = json.loads(subprocess.run(['docker', 'inspect', project + '-' + service], capture_output=True, check=True).stdout)[0]
            assert info['Image'] == baseline['runtime_image_id'], 'Unexpected runtime; assess it separately'
    f = outcomes.setup('m31-review')
    c, o = f['client'], f['org']
    r = pay.root(o)
    other = outcomes.setup('m31-foreign')
    sandbox = outcomes.setup('m31-isolated', SANDBOX)
    finished = []

    def boundaries():
        assert c.call('/v1/system')['milestone'] == 'V2 M30'
        for env in [LOCAL, SANDBOX]:
            project = env['AZUMS_PROJECT_NAME']
            for service in ['api-1', 'worker-1', 'worker-2', 'lab-1', 'indexer-1']:
                info = json.loads(subprocess.run(['docker', 'inspect', project + '-' + service], capture_output=True, check=True).stdout)[0]
                assert all(not any(x in m['Source'] for x in ['private.pk8', 'customer_private', 'sponsor_private']) for m in info['Mounts'])
            info = json.loads(subprocess.run(['docker', 'inspect', project + '-signer-fixture-1'], capture_output=True, check=True).stdout)[0]
            assert all(m['Destination'] != '/run/secrets/database_url' and 'customer_private' not in m['Source'] for m in info['Mounts'])
            caps = (c if env is LOCAL else sandbox['client']).call(pay.root(o if env is LOCAL else sandbox['org']) + '/payouts/capabilities')
            assert not caps['live_signing'] and not caps['live_broadcast']
        return {'runtime_milestone': 'V2 M30', 'environments': 2, 'non_signer_mounts_checked': 10, 'live_signing': False, 'live_broadcast': False}
    check('key_boundary', 'non-signer services lack protocol key mounts; signer lacks database credentials', boundaries)

    for asset, network in [('USDC_SOL', 'solana-mainnet'), ('USDT_SOL', 'solana-mainnet'), ('USDC_BASE', 'base-mainnet')]:
        wallet = f['wallets'][network]

        def wrong_token(asset=asset, wallet=wallet):
            wrong = 'USDT_BASE' if asset == 'USDC_BASE' else 'USDC_BASE'
            pay.create(c, o, wallet, wrong, expected=400)
            p = pay.approve(c, o, pay.create(c, o, wallet, asset)['payout'])['payout']
            packet = pay.signer.complete(LOCAL, f['customer'], p['template'], payout=True)
            for field, value in [('asset_id', wrong), ('token_identifier', 'attacker_token'), ('asset_version', 'attacker_version')]:
                bad = copy.deepcopy(packet)
                bad['proof']['template'][field] = value
                pay.independent(bad, ok=False)
                c.call(r + '/payouts/' + p['id'] + '/signed', bad, expected=400)
                pay.signer.provider(LOCAL, '/v1/payouts/sign', bad['proof'], expected=400)
            v = pay.payout(c, o, p['id'])
            assert v['dispatch_attempts'] == 0 and v['signed_sha256'] is None
            finished.append((asset, p, packet))
            return {'asset': asset, 'payout_id': p['id'], 'mutations_rejected_at_api_and_signer': 3, 'dispatch_attempts': 0}
        check('wrong_token', asset + ' wrong asset, token identifier and version cannot become a dispatch', wrong_token)

        def signer_bypass():
            _, p, packet = finished[-1]
            for field in ['customer_signature', 'provider_signature']:
                bad = copy.deepcopy(packet)
                if field == 'customer_signature':
                    bad['proof'][field] = '00' * 64
                    pay.signer.provider(LOCAL, '/v1/payouts/sign', bad['proof'], expected=400)
                else:
                    bad[field] = '00' * 64
                c.call(r + '/payouts/' + p['id'] + '/signed', bad, expected=400)
            for field, value in [('recipient_reference', 'fixture_wallet_attacker'), ('amount_raw', '1'), ('environment', 'sandbox')]:
                bad = copy.deepcopy(packet)
                bad['proof']['template'][field] = value
                c.call(r + '/payouts/' + p['id'] + '/signed', bad, expected=400)
                pay.signer.provider(LOCAL, '/v1/payouts/sign', bad['proof'], expected=400)
            other['client'].call(pay.root(other['org']) + '/payouts/' + p['id'] + '/signed', packet, expected=404)
            sandbox['client'].call(pay.root(sandbox['org']) + '/payouts/' + p['id'] + '/signed', packet, expected=404)
            assert pay.payout(c, o, p['id'])['dispatch_attempts'] == 0
            return {'asset': asset, 'payout_id': p['id'], 'invalid_signatures': 2, 'economic_authority_mutations': 3, 'foreign_tenant_and_environment_denied': True, 'dispatch_attempts': 0}
        check('signer_bypass', asset + ' forged signatures and substituted authority fail before dispatch', signer_bypass)

        def double_payout():
            _, p, packet = finished[-1]
            c.fixture_budget(20, True)

            def submit(_):
                client = iam.Client(base=c.base)
                for cookie in c.jar:
                    client.jar.set_cookie(copy.copy(cookie))
                return client.call(r + '/payouts/' + p['id'] + '/signed', packet)

            with ThreadPoolExecutor(max_workers=12) as pool:
                replies = list(pool.map(submit, range(12)))
            assert len({v['payout']['id'] for v in replies}) == 1
            final = pay.wait(c, o, p['id'], 'chain_finalized_fixture')
            rows = sql(f"SELECT count(*) FROM fixture_payout_chain WHERE payout_id='{p['id']}'")
            assert rows == '1' and final['dispatch_attempts'] == 1
            assert sql(f"SELECT count(*) FROM payout_dispatches WHERE payout_id='{p['id']}'") == '1'
            pay.independent(packet)
            return {'asset': asset, 'payout_id': p['id'], 'concurrent_signed_http_requests': 12, 'dispatches': 1, 'modeled_chain_records': 1, 'actual_payout_verified': False}
        check('double_payout', asset + ' twelve concurrent signed deliveries produce one retained effect', double_payout)

    def treasury():
        treasuries = {}
        for network, wallet in f['wallets'].items():
            t = c.call(sweep.root(o), {'wallet_id': wallet}, expected=201)['treasury']
            proof = sweep.treasury_proof(LOCAL, f['customer'], t['challenge'])
            c.call(sweep.root(o) + '/accounts/' + t['id'] + '/confirm', {'expected_revision': 0, 'customer_signature': '00' * 64}, expected=400)
            altered = copy.deepcopy(t)
            altered['challenge']['recipient_reference'] = 'fixture_wallet_attacker'
            sweep.independent(altered, proof['customer_signature'], False)
            other['client'].call(sweep.root(other['org']) + '/accounts/' + t['id'] + '/confirm', {'expected_revision': 0, **proof}, expected=404)
            treasuries[network] = c.call(sweep.root(o) + '/accounts/' + t['id'] + '/confirm', {'expected_revision': 0, **proof})['treasury']
        results = []
        for asset in ['USDC_SOL', 'USDT_SOL', 'USDC_BASE']:
            collection = outcomes.fresh_collection(f, 'm31-sweep', asset)
            dx.checkout.feed(c, o, collection)
            outcomes.movement(f, collection)
            net = 'base-mainnet' if asset == 'USDC_BASE' else 'solana-mainnet'
            t = treasuries[net]
            rule = sweep.newrule(c, o, collection, t)
            forged = json.loads(rule['document'])
            forged['destination'] = 'fixture_wallet_attacker'
            c.call(sweep.root(o) + '/rules', forged, expected=400)
            proposal = sweep.evaluate(c, o, rule)['proposal']
            assert proposal is not None
            c.call(sweep.root(o) + '/proposals/' + proposal['id'] + '/attach', {'scenario': 'success', 'recipient_reference': 'fixture_wallet_attacker'}, expected=400)
            other['client'].call(sweep.root(other['org']) + '/proposals/' + proposal['id'] + '/attach', {'scenario': 'success'}, expected=404)
            original = sweep.proposal(c, o, proposal['id'])
            assert original['payout_id'] is None and original['plan'] == proposal['plan']
            assert sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND recipient_reference='fixture_wallet_attacker'") == '0'
            sweep.release(c, o, proposal)
            results.append({'asset': asset, 'proposal_id': proposal['id'], 'original_plan_sha256': hashlib.sha256(proposal['plan'].encode()).hexdigest(), 'attacker_payouts': 0})
        return {'ownership_networks': 2, 'rejected_forged_signatures': 2, 'source_bound_proposals': results, 'automatic_execution': False}
    check('attacker_sweep', 'three-asset sweep proposals retain proven destinations and reject attacker substitution', treasury)

    def invoice_overcharge():
        billing.change(f, 'fixture_standard_v2')
        outcomes.payout(f)
        usage = billing.reconcile(f)
        event = next(v for v in usage if json.loads(v['document'])['meter'] == 'payout')
        before = digest(usage)
        result = billing.api(f, 'replay', {'usage_event_id': event['id'], 'replay_count': 10000})
        assert result['inserted'] == 0 and digest(billing.api(f, 'usage')['usage']) == before
        invoice = billing.close(f)['invoice']
        doc = billing.independent(invoice)
        for body in [ {'amount_minor': '999999999999999'}, {'total_minor': '999999999999999'}, {'production_invoice': True} ]:
            billing.close(f, body={**{'expected_revision': billing.sub(f)['revision'], 'month_start_ms': billing.sub(f)['month_start_ms']}, **body}, expected=400)
        billing.credit(f, invoice, amount=str(int(invoice['outstanding_minor']) + 1), expected=400)
        assert billing.invoice(f, invoice['id'])['document'] == invoice['document']
        billing.balanced(f)
        assert not doc['production_invoice'] and not doc['customer_principal_used']
        return {'invoice_id': invoice['id'], 'document_sha256': invoice['document_sha256'], 'repeated_canonical_events': 10000, 'extra_usage_inserted': 0, 'amount_overrides_rejected': 3, 'oversized_credit_denied': True, 'exact_minor_units_recomputed': True, 'journals_balanced': True, 'customer_principal_used': False}
    check('invoice_overcharge', 'canonical replay and amount overrides cannot inflate an immutable infrastructure invoice', invoice_overcharge)

    def gas_draining(module, asset, network, budget_field, fee_field, fee):
        # Fresh wallets avoid the ordinary source reservation obscuring fee-cap admission.
        wallets = [pay.provision(c, o, f['bindings'][network]) for _ in range(8)]
        financial.policy(c, o, wallets, asset)
        financial.control(c, o)
        if asset == 'USDC_BASE':
            module.ACCOUNTS[o] = [c.call(module.root(o) + '/accounts', {'wallet_id': w, 'account_model': 'fixture_erc4337_v0_7_transfer_only'}, expected=201)['account_id'] for w in wallets]
        module.policy(c, o, **{budget_field: str(fee * 2), fee_field: fee if asset != 'USDC_BASE' else str(fee)})
        module.control(c, o)
        items = []
        for i, wallet in enumerate(wallets):
            a = ('USDC_SOL' if i % 2 == 0 else 'USDT_SOL') if asset != 'USDC_BASE' else asset
            if asset != 'USDC_BASE' and i == 0:
                financial.policy(c, o, wallets, 'USDT_SOL')
            p = pay.create(c, o, wallet, a)['payout']
            module.request(c, o, p)
            items.append(p)
        c.fixture_budget(12, True)
        with ThreadPoolExecutor(max_workers=8) as pool:
            replies = list(pool.map(lambda p: module.raw_approval(c, o, p) if asset == 'USDC_BASE' else financial.raw_approval(c, o, p), items))
        assert sum(code == 200 for code, _ in replies) == 2
        assert sum(code == 403 for code, _ in replies) == 6
        reservations = module.reservations(c, o)
        held = 'held_wei' if asset == 'USDC_BASE' else 'held_lamports'
        assert module.usage(c, o)['usage'][held] == str(fee * 2) and len(reservations) == 2
        for p in items:
            assert pay.payout(c, o, p['id'])['dispatch_attempts'] == 0
        # Replacing a policy does not erase the canonical day's retained liability.
        module.policy(c, o, **{budget_field: str(fee * 2), fee_field: fee if asset != 'USDC_BASE' else str(fee)})
        assert module.usage(c, o)['usage'][held] == str(fee * 2)
        return {'assets': ['USDC_BASE'] if asset == 'USDC_BASE' else ['USDC_SOL', 'USDT_SOL'], 'concurrent_approvals': 8, 'admitted': 2, 'denied': 6, 'retained_fee_ceiling_raw': str(fee * 2), 'unit': 'wei' if asset == 'USDC_BASE' else 'lamports', 'reservations': 2, 'dispatches_without_customer_signature': 0, 'policy_replacement_refunds_budget': False, 'actual_network_spend_verified': False}
    check('gas_draining', 'Solana USDC/USDT share an atomic company fee cap', lambda: gas_draining(sol_gas, 'USDC_SOL', 'solana-mainnet', 'daily_fee_budget_lamports', 'fee_ceiling_lamports', 5000))
    check('gas_draining', 'Base smart-account modeled gas cannot exceed retained tenant cap', lambda: gas_draining(base_gas, 'USDC_BASE', 'base-mainnet', 'daily_fee_budget_wei', 'fee_ceiling_wei', 42000000000000))

    evidence = {'milestone': 'V2 M31', 'checked_at_utc': datetime.now(timezone.utc).isoformat(), 'mode': 'internal_loopback_adversarial_fixtures', 'reviewed_source_commit': baseline['source_commit'], 'runtime_image_id': baseline['runtime_image_id'], 'harness_git_text_sha256': hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n', b'\n')).hexdigest(), 'baseline_release_sha256': hashlib.sha256((ROOT / 'evidence/v2/m30/release.json').read_bytes()).hexdigest(), 'checks': CHECKS, 'required_attack_classes': ['attacker_sweep', 'wrong_token', 'gas_draining', 'signer_bypass', 'double_payout', 'invoice_overcharge'], 'independent_security_review': False, 'signed_external_report': False, 'actual_chain_execution': False, 'full_m31_done': False, 'production_enabled': False}
    target = ROOT / os.environ.get('AZUMS_EVIDENCE_DIRECTORY', 'evidence/v2/m31')
    assert target.resolve().is_relative_to(ROOT) and '.local' not in target.relative_to(ROOT).parts
    target.mkdir(parents=True, exist_ok=True)
    (target / 'attack-checks.json').write_text(json.dumps(evidence, indent=2) + '\n', encoding='utf-8')
    print(f'PASS {len(CHECKS)} M31 internal attack groups; independent report and live certification remain open.', flush=True)


if __name__ == '__main__':
    try:
        main()
    finally:
        # Collect private fixture credentials for literal scans even on a failed run.
        folder = ROOT / '.local'
        folder.mkdir(exist_ok=True)
        secret_file = folder / 'm31-secret-values.json'
        secret_file.write_text(json.dumps({'secret': iam.SECRETS}) + '\n', encoding='utf-8')
        secret_file.chmod(0o600)
