"""Read-only reconstruction of each M33 trial from canonical retained tables."""
from pathlib import Path
from datetime import datetime, timezone
import json

import benchmark_m33 as b
from operations_m32 import psql, docker

ROOT = Path(__file__).resolve().parents[1]


def main():
    observations = b.load(ROOT / 'evidence/v2/m33/observations.json')
    w = b.validate(observations)
    image = docker('inspect', 'azums-m06-api-1', '--format', '{{.Image}}').decode().strip()
    b.require(image == observations['runtime_image_id'], 'Runtime image differs from observations')
    org = observations['organization_id']
    checks = []
    for trial in observations['trials']:
        b.require(trial['status'] == 'SUCCEEDED', 'Release evidence requires completed trials')
        ids = trial['identifiers']
        asset = trial['asset_id']
        no_payment_due = b.integer(trial['invoice']['total_minor']) == 0
        invoice_state = 'NO_PAYMENT_DUE' if no_payment_due else 'PAID_FIXTURE'
        effects = 0 if no_payment_due else 1
        query = f"""BEGIN READ ONLY;
SELECT json_build_object(
 'wallet',EXISTS(SELECT 1 FROM customer_wallets WHERE organization_id='{org}' AND id='{ids['wallet_id']}' AND state='provisioned_fixture'),
 'order',EXISTS(SELECT 1 FROM payment_orders WHERE organization_id='{org}' AND id='{ids['order_id']}' AND collection_id='{ids['collection_id']}' AND asset_id='{asset}' AND state='paid_fixture'),
 'payout',EXISTS(SELECT 1 FROM payouts WHERE organization_id='{org}' AND id='{ids['payout_id']}' AND wallet_id='{ids['wallet_id']}' AND asset_id='{asset}' AND amount_raw='{w['payout_raw']}' AND state='chain_finalized_fixture' AND dispatch_attempts=1),
 'sweep',EXISTS(SELECT 1 FROM fixture_sweep_proposals s JOIN payouts p ON p.organization_id=s.organization_id AND p.id=s.payout_id WHERE s.organization_id='{org}' AND s.id='{ids['sweep_proposal_id']}' AND s.payout_id='{ids['sweep_payout_id']}' AND s.wallet_id='{ids['wallet_id']}' AND s.asset_id='{asset}' AND s.state='settled' AND p.state='chain_finalized_fixture' AND p.dispatch_attempts=1),
 'receipt',EXISTS(SELECT 1 FROM proof_receipts WHERE organization_id='{org}' AND id='{ids['receipt_id']}' AND state='ISSUED' AND dispatches=1 AND signed_receipt IS NOT NULL),
 'invoice',EXISTS(SELECT 1 FROM billing_invoices i WHERE i.organization_id='{org}' AND i.id='{ids['invoice_id']}' AND i.state='{invoice_state}' AND i.total_minor='{trial['invoice']['total_minor']}' AND i.document_sha256='{trial['invoice']['document_sha256']}' AND (SELECT coalesce(sum(r.effect_count),0) FROM billing_fixture_receipts r JOIN billing_collection_attempts a ON a.organization_id=r.organization_id AND a.id=r.attempt_id WHERE a.organization_id=i.organization_id AND a.invoice_id=i.id)={effects}),
 'recovery',EXISTS(SELECT 1 FROM recovery_cases c JOIN payouts p ON p.organization_id=c.organization_id AND p.id=c.subject_id WHERE c.organization_id='{org}' AND c.id='{ids['recovery_case_id']}' AND c.subject_kind='payout' AND c.subject_id='{ids['recovery_payout_id']}' AND p.state='chain_finalized_fixture' AND p.dispatch_attempts=1),
 'dispatches',(SELECT count(*) FROM payout_dispatches WHERE organization_id='{org}' AND payout_id IN ('{ids['payout_id']}','{ids['sweep_payout_id']}','{ids['recovery_payout_id']}')),
 'costs',(SELECT json_agg(document::jsonb) FROM billing_cost_events WHERE organization_id='{org}' AND document::jsonb->>'payout_id' IN ('{ids['payout_id']}','{ids['sweep_payout_id']}'))
); COMMIT;"""
        state = json.loads(psql('azums-m06-postgres-1', query))
        if not all(state[key] is True for key in ['wallet', 'order', 'payout', 'sweep', 'receipt', 'invoice', 'recovery']) or state['dispatches'] != 3:
            print(json.dumps({'asset_id': asset, 'repetition': trial['repetition'], 'reconstruction': {k: v for k, v in state.items() if k != 'costs'}}))
        b.require(all(state[key] is True for key in ['wallet', 'order', 'payout', 'sweep', 'receipt', 'invoice', 'recovery']) and state['dispatches'] == 3, 'Canonical trial state/dispatch reconstruction failed')
        b.require(len(state['costs']) == 2, 'Missing or duplicate retained company cost')
        for cost in trial['gas_samples']:
            stored = next(x for x in state['costs'] if x['payout_id'] == cost['payout_id'])
            b.require(all(stored[key] == cost[key] for key in ['unit', 'modeled_cost_raw', 'actual_native_cost_verified', 'invoice_pass_through_minor', 'conversion_approved']), 'Retained native-cost metadata mismatch')
        checks.append({'asset_id': asset, 'repetition': trial['repetition'], 'status': 'PASS', 'canonical_workflow_states': 7, 'original_payout_dispatches': 3, 'company_modeled_costs': 2, 'invoice_state': invoice_state, 'fixture_collection_effects': effects, 'actual_payment_verified': False})
    b.require(len(checks) == 6, 'Missing canonical trial reconstruction')
    record = {'milestone': 'V2 M33', 'checked_at_utc': datetime.now(timezone.utc).isoformat(), 'status': 'PASS', 'observations_sha256': b.sha(b.canonical(observations)), 'checks': checks, 'source_git_text_sha256': b.sha(Path(__file__).read_bytes().replace(b'\r\n', b'\n')), 'actual_companies': 0, 'independent_verification': False, 'full_m33_done': False}
    (ROOT / 'evidence/v2/m33/retained-state-checks.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    print('PASS six canonical trial reconstructions: 18 original dispatches, 12 modeled fee records and six reconciled illustrative invoices.')


if __name__ == '__main__':
    main()
