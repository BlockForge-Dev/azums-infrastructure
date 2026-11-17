"""Independent integer reconstruction of retained illustrative infrastructure books.

This checks local fixture arithmetic and provenance, not financial policy, tax,
real cash, native balances, vendor liabilities or specialist approval.
"""
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path
import csv
import hashlib
import json
import re
import uuid

ROOT = Path(__file__).resolve().parents[1]
ACCOUNTS = ['accounts_receivable', 'product_revenue', 'tax_payable', 'fixture_cash']


def require(test, message):
    if not test:
        raise ValueError(message)


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def money(value):
    require(isinstance(value, str) and bool(re.fullmatch(r'0|[1-9][0-9]{0,77}', value)), 'Money must be an exact canonical unsigned integer string')
    return int(value)


def number(value):
    if type(value) is int:
        require(value >= 0, 'Negative integer')
        return value
    return money(value)


def digest_document(row, name='document', digest='document_sha256'):
    require(isinstance(row[name], str) and sha(row[name].encode()) == row[digest], 'Original document digest mismatch')
    return json.loads(row[name])


def unique(rows, key='id'):
    result = {}
    for row in rows:
        require(row[key] not in result and str(uuid.UUID(row[key])) == row[key], 'Duplicate/invalid resource identity')
        result[row[key]] = row
    return result


def round_half_up(n, denominator):
    require(type(n) is int and n >= 0 and type(denominator) is int and denominator > 0, 'Invalid exact rounding inputs')
    return (2 * n + denominator) // (2 * denominator)


def close(data):
    require(data['format'] == 'azums-m34-close-input-v1' and data['scope'] == 'INTERNAL_FIXTURE_BILLING', 'Unsupported close trust scope')
    require(data['actual_psp_verified'] is False and data['actual_sponsor_wallets_funded'] is False and data['real_vendor_liabilities_minor'] is None, 'Fixture books cannot establish real funding or vendor liabilities')
    org = data['organization_id']
    require(str(uuid.UUID(org)) == org, 'Invalid organization identity')
    invoices = unique(data['invoices'])
    usage = unique(data['usage'])
    credits = unique(data['credits'])
    attempts = unique(data['attempts'])
    receipts = unique(data['receipts'], 'attempt_id')
    events = unique(data['provider_events'])
    journals = unique(data['journals'])
    entries = unique(data['entries'])
    costs = unique(data['costs'])
    reservations = unique(data['reservations'])
    require(invoices and usage and journals, 'Missing close population')
    usage_docs, source_keys = {}, set()
    for id, row in usage.items():
        doc = digest_document(row)
        require(doc['source_provenance'] == 'INTERNAL_SIMULATION' and doc['actual_operation_verified'] is False and doc['customer_principal_used'] is False, 'Unsupported usage provenance')
        require((row['meter'], row['source_kind'], row['source_id']) not in source_keys, 'Duplicate canonical billable source')
        source_keys.add((row['meter'], row['source_kind'], row['source_id']))
        require(all(doc[k] == row[k] for k in ['meter', 'source_kind', 'source_id']), 'Usage identity mismatch')
        usage_docs[id] = doc
    prior = defaultdict(lambda: [0, 0, 0])
    expected_journals = {}
    invoice_totals, credited, paid = {}, defaultdict(int), defaultdict(int)
    allocations = set()
    invoice_checks = []
    for id, row in invoices.items():
        require(row['state'] in {'OPEN_FIXTURE', 'NO_PAYMENT_DUE', 'PAID_FIXTURE', 'CREDITED_FIXTURE'}, 'Unknown fixture invoice state')
        require(datetime.fromisoformat(row['created_at']) <= datetime.fromisoformat(data['snapshot_at_utc']), 'Invoice is after the declared cutoff')
        doc = digest_document(row)
        require(row['currency'] == doc['currency'] == 'USD' and doc['production_invoice'] is False and doc['finance_approved'] is False and doc['customer_principal_used'] is False, 'Unsupported invoice/finance assertion')
        totals = [0, 0, 0, 0]
        current = defaultdict(lambda: [0, 0, 0])
        for line in doc['lines']:
            policy = line['policy']
            require(policy['currency'] == 'USD' and policy['commercial_approval'] is False and line['price_version'] == policy['price_version'] and line['tax_version'] == policy['tax_version'], 'Price/tax policy drift')
            discount_bps, tax_bps = number(policy['discount_bps']), number(policy['tax_bps'])
            require(discount_bps <= 10000 and tax_bps <= 10000, 'Invalid basis points')
            if line['kind'] == 'usage':
                uid = line['usage_event_id']
                require(uid in usage_docs and uid not in allocations and line['usage_sha256'] == usage[uid]['document_sha256'], 'Missing or reused invoice usage')
                u = usage_docs[uid]
                require(all(line[k] == u[k] for k in ['source_kind', 'source_id', 'source', 'policy', 'unit_minor', 'included_quantity', 'subscription_id']), 'Invoice line differs from canonical usage')
                quantity, included = number(line['quantity']), number(line['included_quantity'])
                require(quantity == number(u['quantity']) == 1 and included <= quantity, 'Invalid usage allowance')
                gross = money(line['unit_minor']) * (quantity - included)
                discount = round_half_up(gross * discount_bps, 10000)
                tax = round_half_up((gross - discount) * tax_bps, 10000)
                allocations.add(uid)
            else:
                require(line['kind'] == 'subscription', 'Unknown invoice line kind')
                p = line['proration']
                duration, month = number(p['duration_ms']), number(p['month_duration_ms'])
                require(0 < month and duration <= month and number(p['end_ms']) >= number(p['start_ms']), 'Invalid proration window')
                accrued_gross = round_half_up(money(policy['base_minor']) * duration, month)
                accrued_discount = round_half_up(accrued_gross * discount_bps, 10000)
                accrued_tax = round_half_up((accrued_gross - accrued_discount) * tax_bps, 10000)
                old = prior[line['subscription_id']]
                require(line['subscription_id'] not in current, 'Duplicate subscription accrual in an invoice')
                gross, discount, tax = accrued_gross - old[0], accrued_discount - old[1], accrued_tax - old[2]
                require(min(gross, discount, tax) >= 0, 'Cumulative accrual moved backwards')
                current[line['subscription_id']] = [accrued_gross, accrued_discount, accrued_tax]
            values = [gross, discount, tax, gross - discount + tax]
            require(values == [money(line[k]) for k in ['gross_minor', 'discount_minor', 'tax_minor', 'total_minor']], 'Invoice line arithmetic mismatch')
            totals = [a + b for a, b in zip(totals, values)]
        prior.update(current)
        require(totals == [money(doc[k]) for k in ['gross_minor', 'discount_minor', 'tax_minor', 'total_minor']] and money(doc['pass_through_minor']) == 0, 'Invoice total or unapproved pass-through mismatch')
        total, tax = totals[3], totals[2]
        require(total == money(row['total_minor']) and tax == money(row['tax_minor']), 'Stored invoice totals differ')
        invoice_totals[id] = total
        expected_journals[('invoice', id)] = (id, [('accounts_receivable', 'DEBIT', total), ('product_revenue', 'CREDIT', total - tax), ('tax_payable', 'CREDIT', tax)])
        invoice_checks.append({'invoice_id': id, 'total_minor': str(total), 'tax_minor': str(tax), 'state': row['state'], 'original_sha256': row['document_sha256'], 'status': 'RECOMPUTED'})
    observed_allocations = [(a['usage_id'], a['invoice_id']) for a in data['allocations']]
    require(len(observed_allocations) == len(set(observed_allocations)) == len(allocations), 'Duplicate/missing invoice allocations')
    for uid, invoice in observed_allocations:
        require(uid in allocations and invoice in invoices and any(l.get('usage_event_id') == uid for l in json.loads(invoices[invoice]['document'])['lines']), 'Allocation references wrong invoice')
    for id, row in credits.items():
        doc = digest_document(row)
        amount, tax = money(row['amount_minor']), money(row['tax_minor'])
        require(row['invoice_id'] in invoices and tax <= amount and amount > 0 and doc['currency'] == 'USD' and doc['id'] == id and doc['invoice_id'] == row['invoice_id'] and doc['production_credit'] is False and doc['customer_principal_refunded'] is False, 'Invalid illustrative credit')
        require(doc['invoice_sha256'] == invoices[row['invoice_id']]['document_sha256'] and money(doc['amount_minor']) == amount and money(doc['tax_minor']) == tax, 'Credit source/amount drift')
        credited[row['invoice_id']] += amount
        require(credited[row['invoice_id']] <= invoice_totals[row['invoice_id']], 'Credits exceed original invoice')
        expected_journals[('credit_note', id)] = (row['invoice_id'], [('product_revenue', 'DEBIT', amount - tax), ('tax_payable', 'DEBIT', tax), ('accounts_receivable', 'CREDIT', amount)])
    provider_docs = defaultdict(list)
    for row in events.values():
        doc = digest_document(row)
        require(doc['organization_id'] == org and doc['actual_provider_connected'] is False and doc['invoice_id'] == row['invoice_id'] and doc['attempt_id'] == row['attempt_id'], 'Provider event identity/provenance mismatch')
        provider_docs[row['attempt_id']].append(doc)
    for id, row in attempts.items():
        require(row['state'] in {'QUEUED', 'DISPATCHING', 'UNKNOWN', 'DECLINED_FIXTURE', 'CONFIRMED_FIXTURE', 'BLOCKED_AUTHORITY'}, 'Unknown fixture provider state')
        request = digest_document(row, 'request_document', 'request_sha256')
        require(row['invoice_id'] in invoices and request['organization_id'] == org and request['environment'] == 'local' and request['attempt_id'] == id and request['invoice_id'] == row['invoice_id'] and request['invoice_sha256'] == invoices[row['invoice_id']]['document_sha256'] and request['currency'] == 'USD', 'Collection request identity mismatch')
        require(type(row['dispatches']) is int and row['dispatches'] in {0, 1}, 'Duplicate collection dispatch')
        if row['state'] != 'CONFIRMED_FIXTURE':
            continue  # Unknown/pending receipt presence alone does not book payment.
        require(row['dispatches'] == 1 and id in receipts and len(provider_docs[id]) == 1, 'Confirmed collection lacks retained callback/receipt')
        receipt = digest_document(receipts[id])
        event = provider_docs[id][0]
        require(type(receipts[id]['effect_count']) is int and receipts[id]['effect_count'] == 1 and receipt == event and receipt['result'] == 'succeeded_fixture' and receipt['actual_provider_connected'] is False and receipt['request_sha256'] == row['request_sha256'] and receipt['currency'] == 'USD' and receipt['organization_id'] == org and receipt['invoice_id'] == row['invoice_id'] and receipt['attempt_id'] == id and receipt['environment'] == 'local', 'Unmatched confirmed provider evidence')
        amount = money(receipt['amount_minor'])
        require(amount == money(request['amount_minor']), 'Payment amount differs from original request')
        paid[row['invoice_id']] += amount
        expected_journals[('provider_payment', id)] = (row['invoice_id'], [('fixture_cash', 'DEBIT', amount), ('accounts_receivable', 'CREDIT', amount)])
    balances = dict.fromkeys(ACCOUNTS, 0)
    by_invoice = defaultdict(int)
    seen_sources = set()
    debit_total = credit_total = 0
    for id, row in journals.items():
        key = (row['source_kind'], row['source_id'])
        require(key not in seen_sources and key in expected_journals and row['currency'] == 'USD', 'Duplicate/orphan/foreign-currency journal')
        seen_sources.add(key)
        invoice_id, expected = expected_journals[key]
        require(row['invoice_id'] == invoice_id, 'Journal attached to wrong invoice')
        actual = []
        for entry in entries.values():
            if entry['journal_id'] != id:
                continue
            require(entry['account'] in ACCOUNTS and entry['direction'] in {'DEBIT', 'CREDIT'}, 'Unknown posting account/direction')
            amount = money(entry['amount_minor'])
            actual.append((entry['account'], entry['direction'], amount))
            sign = 1 if entry['direction'] == 'DEBIT' else -1
            balances[entry['account']] += sign * amount
            if sign == 1:
                debit_total += amount
            else:
                credit_total += amount
            if entry['account'] == 'accounts_receivable':
                by_invoice[invoice_id] += sign * amount
        require(Counter(actual) == Counter(expected), 'Journal differs from independently reconstructed postings')
    require(seen_sources == set(expected_journals) and all(e['journal_id'] in journals for e in entries.values()) and debit_total == credit_total, 'Incomplete or unbalanced journal population')
    for id, row in invoices.items():
        due = invoice_totals[id] - credited[id] - paid[id]
        require(by_invoice[id] == due, 'Invoice receivable does not reconcile')
        require(invoice_totals[id] != 0 or row['state'] == 'NO_PAYMENT_DUE', 'Zero invoice state mismatch')
        if row['state'] == 'PAID_FIXTURE':
            require(paid[id] > 0 and due <= 0, 'Paid state without payment evidence')
    native = defaultdict(int)
    cost_sources = set()
    for row in costs.values():
        doc = digest_document(row)
        require((row['source_kind'], row['source_id']) not in cost_sources, 'Duplicate canonical native cost source')
        cost_sources.add((row['source_kind'], row['source_id']))
        require(row['source_id'] in reservations, 'Missing fee obligation source')
        r = reservations[row['source_id']]
        require(r['network'] in {'solana', 'base'}, 'Unknown fee network')
        unit = 'lamports' if r['network'] == 'solana' else 'wei'
        require(r['state'] == 'spent_fixture' and doc['source_id'] == row['source_id'] and doc['source_kind'] == row['source_kind'] and doc['unit'] == unit and doc['payout_id'] == r['payout_id'] and doc['modeled_cost_raw'] == r['spent_raw'] and doc['actual_native_cost_verified'] is False and doc['conversion_approved'] is False and doc['invoice_pass_through_minor'] == '0', 'Native fee/source/verification mismatch')
        native[unit] += money(doc['modeled_cost_raw'])
    reserves = []
    for network, unit in [('solana', 'lamports'), ('base', 'wei')]:
        envelope = json.loads(data['reserve_policies'][network])
        policy = envelope['rules']
        balance = money(policy['modeled_balance_' + unit])
        floor = money(policy['low_water_' + unit])
        relevant = [r for r in reservations.values() if r['network'] == network]
        spent = sum(money(r['spent_raw']) for r in relevant if r['state'] == 'spent_fixture')
        held = sum(money(r['ceiling_raw']) for r in relevant if r['state'] in {'reserved', 'consumed'})
        require(spent == native[unit], 'Native expense projection does not cover spent obligations')
        expires = number(envelope['expires_at'])
        expired = datetime.fromisoformat(data['snapshot_at_utc']).timestamp() >= expires
        reserves.append({'network': network, 'unit': unit, 'modeled_spent_raw': str(spent), 'modeled_held_ceiling_raw': str(held), 'modeled_balance_raw': str(balance), 'modeled_low_water_raw': str(floor), 'modeled_headroom_raw': str(balance - spent - held - floor), 'policy_expires_epoch': expires, 'policy_expired_at_snapshot': expired, 'actual_balance_raw': None, 'funded_reserve_verified': False})
    return {'format': 'azums-m34-close-report-v1', 'scope': 'INTERNAL_FIXTURE_BILLING', 'input_canonical_sha256': sha(canonical(data)), 'organization_id': org, 'snapshot_at_utc': data['snapshot_at_utc'], 'status': 'LOCAL_BOOKS_RECONCILED', 'invoice_count': len(invoices), 'canonical_usage_events': len(usage), 'allocated_usage_events': len(allocations), 'unbilled_usage_events': len(usage) - len(allocations), 'invoice_checks': invoice_checks, 'journal_count': len(journals), 'entry_count': len(entries), 'currency': 'USD', 'debits_minor': str(debit_total), 'credits_minor': str(credit_total), 'fixture_collections_minor': str(sum(paid.values())), 'fixture_invoiced_minor': str(sum(invoice_totals.values())), 'fixture_credit_notes_minor': str(sum(credited.values())), 'accounts_receivable_minor': str(balances['accounts_receivable']), 'trial_balance': [{'account': a, 'net_debit_minor': str(balances[a])} for a in ACCOUNTS], 'native_reserve_models': reserves, 'real_cash_collected_minor': None, 'real_vendor_liabilities_minor': None, 'actual_psp_verified': False, 'provider_authentication_reperformed': False, 'finance_policy_approved': False, 'tax_treatment_approved': False, 'commercial_prices_approved': False, 'funded_reserve_verified': False, 'customer_principal_used': False, 'production_invoicing_enabled': False, 'full_m34_done': False}


def write_report(data, folder):
    folder = folder.resolve()
    require(folder.is_relative_to(ROOT / 'evidence/v2/m34'), 'Report must stay under M34 evidence')
    report = close(data)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'finance-close.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    with (folder / 'trial-balance.csv').open('w', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=['account', 'currency', 'net_debit_minor', 'scope'])
        writer.writeheader()
        writer.writerows({'account': x['account'], 'currency': 'USD', 'net_debit_minor': x['net_debit_minor'], 'scope': 'INTERNAL_FIXTURE_BILLING'} for x in report['trial_balance'])
    return report
