"""Fresh synthetic tenants for the React/Rust browser integration gate.

Uses existing fixture helpers and customer signer helper, never live credentials.
Credentials and public capability tokens stay exclusively in ignored .local.
"""
from pathlib import Path
import json
import uuid
import check_v2_m30 as suite


def prepare():
    root = Path(__file__).resolve().parents[1]
    f = suite.outcomes.setup('frontend-integration-' + uuid.uuid4().hex[:6])
    c, org = f['client'], f['org']
    sources, orders = {}, {}
    for asset in ['USDC_SOL', 'USDT_SOL', 'USDC_BASE']:
        source = suite.outcomes.fresh_collection(f, 'frontend-' + asset, asset)
        sources[asset] = source
        order = suite.checkout.create(c, org, source)['order']
        suite.checkout.feed(c, org, source, raw='500000')
        order = suite.checkout.await_order(c, org, order['id'], 'partially_paid_fixture')
        orders[asset] = order
    payout = suite.outcomes.payout(f, scenario='commit_then_timeout')
    assert payout['state'] == 'unknown_outcome' and payout['dispatch_attempts'] == 1
    case = suite.recovery.create(f, 'payout', payout['id'])
    suite.billing.reconcile(f)
    invoice = suite.billing.close(f)['invoice']
    auditor = suite.signup('frontend-auditor-' + uuid.uuid4().hex[:6])
    c.call(suite.root(org)+'/invitations', {'email': auditor['email'], 'role': 'auditor'}, expected=201)
    auditor['client'].call('/v1/invitations/accept', {'token': suite.iam.mailbox(auditor['email'])['token']})
    stranger = suite.signup('frontend-foreign-' + uuid.uuid4().hex[:6])
    foreign = stranger['client'].call('/v1/organizations', {'name': 'Frontend isolated foreign tenant'}, expected=201)['organization']['id']
    empty = c.call('/v1/organizations', {'name': 'Frontend empty tenant'}, expected=201)['organization']['id']
    data = {'owner': suite.pay.private(f['actor']), 'auditor': suite.pay.private(auditor), 'stranger': suite.pay.private(stranger), 'org': org, 'foreign_org': foreign, 'empty_org': empty, 'bindings': f['bindings'], 'wallets': f['wallets'], 'assets': f['assets'], 'sources': sources, 'orders': orders, 'payout': payout, 'recovery': case, 'invoice': invoice}
    (root/'.local/frontend-integration-fixtures.json').write_text(json.dumps(data, indent=2)+'\n')
    print('PASS fresh frontend tenants, three partial-payment assets, original unknown payout and invoice; private values retained only in .local.', flush=True)


if __name__ == '__main__':
    prepare()
