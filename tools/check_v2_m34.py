"""Offline adversarial checks of close arithmetic and M34 readiness claims."""
from pathlib import Path
from datetime import datetime, timezone
import copy
import json
import unittest
import uuid

import finance_m34 as f
import readiness_m34 as readiness

ROOT = Path(__file__).resolve().parents[1]


class ReadinessTests(unittest.TestCase):
    def setUp(self):
        self.data = json.loads((ROOT / 'evidence/v2/m34/finance-input.json').read_text(encoding='utf-8'))
        self.policy = json.loads((ROOT / 'docs/v2/m34/readiness-policy.json').read_text(encoding='utf-8'))

    def reject(self, data=None):
        with self.assertRaises((ValueError, KeyError, TypeError)):
            f.close(data or self.data)

    def reject_policy(self, policy=None, report=None):
        with self.assertRaises((ValueError, KeyError, TypeError)):
            readiness.compile_readiness(policy or self.policy, report or f.close(self.data))

    def edit_doc(self, row, mutate):
        doc = json.loads(row['document'])
        mutate(doc)
        row['document'] = f.canonical(doc).decode()
        row['document_sha256'] = f.sha(row['document'].encode())

    def test_01_six_invoice_close_and_all_usage_reconstruct(self):
        r = f.close(self.data)
        self.assertEqual((r['invoice_count'], r['canonical_usage_events'], r['allocated_usage_events'], r['unbilled_usage_events']), (6, 62, 62, 0))

    def test_02_complete_double_entry_population_balances(self):
        r = f.close(self.data)
        self.assertEqual((r['journal_count'], r['entry_count'], r['debits_minor'], r['credits_minor'], r['accounts_receivable_minor']), (11, 28, '708', '708', '0'))

    def test_03_fixture_cash_is_not_actual_cash_or_policy_approval(self):
        r = f.close(self.data)
        self.assertEqual(r['fixture_collections_minor'], '354')
        self.assertIsNone(r['real_cash_collected_minor'])
        self.assertIsNone(r['real_vendor_liabilities_minor'])
        self.assertFalse(r['finance_policy_approved'])

    def test_04_native_units_and_large_balances_remain_exact(self):
        r = f.close(self.data)['native_reserve_models']
        self.assertEqual((r[0]['unit'], r[0]['modeled_spent_raw']), ('lamports', '40000'))
        self.assertEqual((r[1]['unit'], r[1]['modeled_spent_raw']), ('wei', '168000000000000'))
        self.assertEqual(r[1]['modeled_headroom_raw'], '999999999999999831999999999000')
        self.assertTrue(all(x['actual_balance_raw'] is None and not x['funded_reserve_verified'] for x in r))

    def test_05_expired_model_adds_a_blocker_never_funding_acceptance(self):
        report = f.close(self.data)
        for model in report['native_reserve_models']:
            model['policy_expired_at_snapshot'] = True
        ready = readiness.compile_readiness(self.policy, report)
        self.assertIn('EXPIRED_FIXTURE_FEE_POLICIES', [x['id'] for x in ready['blockers']])
        self.assertEqual(ready['release_decision'], 'DO_NOT_ENABLE_LIVE')

    def test_06_rounding_is_half_up_without_float_loss(self):
        self.assertEqual(f.round_half_up(1, 2), 1)
        self.assertEqual(f.round_half_up(1, 3), 0)
        self.assertEqual(f.round_half_up(10 ** 50 + 1, 2), (10 ** 50 + 2) // 2)
        with self.assertRaises(ValueError):
            f.round_half_up(1, 0)

    def test_07_money_rejects_floats_bools_and_noncanonical_strings(self):
        for value in [1, True, 1.2, '01', '-1', '1e6', '1.00']:
            with self.assertRaises(ValueError):
                f.money(value)

    def test_08_original_document_tamper_detected(self):
        self.data['invoices'][0]['document'] += ' '
        self.reject()

    def test_09_rehashed_invoice_arithmetic_tamper_detected(self):
        self.edit_doc(self.data['invoices'][0], lambda d: d['lines'][0].__setitem__('total_minor', '999'))
        self.reject()

    def test_10_usage_policy_drift_detected_beyond_hash(self):
        self.edit_doc(self.data['invoices'][0], lambda d: d['lines'][0].__setitem__('unit_minor', '999'))
        self.reject()

    def test_11_duplicate_canonical_usage_source_detected(self):
        item = copy.deepcopy(self.data['usage'][0])
        item['id'] = str(uuid.uuid4())
        self.data['usage'].append(item)
        self.reject()

    def test_12_duplicate_or_wrong_invoice_allocation_detected(self):
        self.data['allocations'].append(copy.deepcopy(self.data['allocations'][0]))
        self.reject()

    def test_13_balanced_but_wrong_accounts_are_rejected(self):
        entry = next(x for x in self.data['entries'] if x['account'] == 'product_revenue' and x['amount_minor'] != '0')
        entry['account'] = 'tax_payable'
        self.reject()

    def test_14_orphan_posting_cannot_disappear_from_totals(self):
        self.data['entries'][0]['journal_id'] = str(uuid.uuid4())
        self.reject()

    def test_15_duplicate_source_journal_is_rejected(self):
        item = copy.deepcopy(self.data['journals'][0])
        item['id'] = str(uuid.uuid4())
        self.data['journals'].append(item)
        self.reject()

    def test_16_foreign_currency_journal_is_rejected(self):
        self.data['journals'][0]['currency'] = 'EUR'
        self.reject()

    def test_17_confirmed_payment_needs_retained_callback(self):
        self.data['provider_events'].pop()
        self.reject()

    def test_18_rehashed_receipt_amount_cannot_change_original_request(self):
        receipt = self.data['receipts'][0]
        event = next(e for e in self.data['provider_events'] if e['attempt_id'] == receipt['attempt_id'])
        for row in [receipt, event]:
            self.edit_doc(row, lambda d: d.__setitem__('amount_minor', '999'))
        self.reject()

    def test_19_possible_provider_effect_does_not_book_unknown_payment(self):
        attempt = self.data['attempts'][0]
        amount = int(json.loads(attempt['request_document'])['amount_minor'])
        attempt['state'] = 'UNKNOWN'
        self.data['provider_events'] = [x for x in self.data['provider_events'] if x['attempt_id'] != attempt['id']]
        removed = {x['id'] for x in self.data['journals'] if x['source_kind'] == 'provider_payment' and x['source_id'] == attempt['id']}
        self.data['journals'] = [x for x in self.data['journals'] if x['id'] not in removed]
        self.data['entries'] = [x for x in self.data['entries'] if x['journal_id'] not in removed]
        next(x for x in self.data['invoices'] if x['id'] == attempt['invoice_id'])['state'] = 'OPEN_FIXTURE'
        r = f.close(self.data)
        self.assertEqual(r['accounts_receivable_minor'], str(amount))
        self.assertEqual(r['fixture_collections_minor'], str(354 - amount))
        self.assertIsNone(r['real_cash_collected_minor'])

    def test_20_company_credit_can_be_negative_ar_without_customer_refund(self):
        invoice = next(x for x in self.data['invoices'] if x['total_minor'] != '0')
        cid, jid = str(uuid.uuid4()), str(uuid.uuid4())
        doc = {'id': cid, 'invoice_id': invoice['id'], 'invoice_sha256': invoice['document_sha256'], 'amount_minor': '1', 'tax_minor': '0', 'currency': 'USD', 'production_credit': False, 'customer_principal_refunded': False}
        raw = f.canonical(doc).decode()
        self.data['credits'].append({'id': cid, 'invoice_id': invoice['id'], 'amount_minor': '1', 'tax_minor': '0', 'document': raw, 'document_sha256': f.sha(raw.encode())})
        self.data['journals'].append({'id': jid, 'invoice_id': invoice['id'], 'source_kind': 'credit_note', 'source_id': cid, 'currency': 'USD'})
        for account, direction, amount in [('product_revenue', 'DEBIT', '1'), ('tax_payable', 'DEBIT', '0'), ('accounts_receivable', 'CREDIT', '1')]:
            self.data['entries'].append({'id': str(uuid.uuid4()), 'journal_id': jid, 'account': account, 'direction': direction, 'amount_minor': amount})
        r = f.close(self.data)
        self.assertEqual(r['accounts_receivable_minor'], '-1')
        self.assertFalse(r['customer_principal_used'])

    def test_21_native_cost_cannot_become_actual_or_converted(self):
        for field in ['actual_native_cost_verified', 'conversion_approved']:
            data = copy.deepcopy(self.data)
            self.edit_doc(data['costs'][0], lambda d: d.__setitem__(field, True))
            self.reject(data)

    def test_22_cross_chain_native_unit_is_rejected(self):
        self.edit_doc(self.data['costs'][0], lambda d: d.__setitem__('unit', 'USD'))
        self.reject()

    def test_23_missing_cost_cannot_make_spent_obligation_zero(self):
        self.data['costs'].pop()
        self.reject()

    def test_24_boolean_effect_count_is_not_an_integer_effect(self):
        self.data['receipts'][0]['effect_count'] = True
        self.reject()

    def test_25_consistent_packet_still_blocks_live_release(self):
        r = readiness.compile_readiness(self.policy, f.close(self.data))
        self.assertEqual(r['feature_count'], 17)
        self.assertEqual(r['release_decision'], 'DO_NOT_ENABLE_LIVE')
        self.assertFalse(r['approved_to_publish'])
        self.assertFalse(r['full_m34_done'])

    def test_26_mandatory_product_cannot_disappear(self):
        self.policy['features'].pop()
        self.reject_policy()

    def test_27_live_certification_claim_is_rejected(self):
        self.policy['features'][0]['status'] = 'LIVE'
        self.policy['features'][0]['native_certified'] = True
        self.reject_policy()

    def test_28_manual_and_monitor_only_qualifiers_are_required(self):
        for id in ['P06', 'P08']:
            p = copy.deepcopy(self.policy)
            next(x for x in p['features'] if x['id'] == id)['status'] = 'LOCAL_FIXTURE'
            self.reject_policy(p)

    def test_29_unsupported_assets_and_usdt_cctp_are_rejected(self):
        self.policy['cctp_assets'].append('USDT_SOL')
        self.reject_policy()

    def test_30_unverified_sla_and_support_responder_are_rejected(self):
        for mutate in [lambda p: p['status_page'].__setitem__('uptime_sla', '99.9%'), lambda p: p['support'].__setitem__('actual_responder', 'unverified_operator')]:
            p = copy.deepcopy(self.policy)
            mutate(p)
            self.reject_policy(p)

    def test_31_entity_or_country_does_not_establish_legal_permission(self):
        self.policy['legal']['incorporation_country'] = 'ng'
        self.policy['legal']['registered_entity'] = 'UNVERIFIED EXAMPLE'
        self.reject_policy()

    def test_32_typed_signature_record_cannot_approve_legal_scope(self):
        self.policy['external_approvals'] = [{'signed': True, 'approver': 'unverified'}]
        self.reject_policy()

    def test_33_unknown_real_cash_and_vendor_liabilities_are_not_zero(self):
        for field in ['real_cash_collected_minor', 'real_vendor_liabilities_minor']:
            r = f.close(self.data)
            r[field] = '0'
            self.reject_policy(report=r)

    def test_34_manifest_drift_is_rejected(self):
        self.policy['product_manifest_git_text_sha256'] = '0' * 64
        self.reject_policy()

    def test_35_status_page_cannot_be_declared_published_locally(self):
        self.policy['status_page']['publicly_deployed'] = True
        self.reject_policy()

    def test_36_unknown_policy_override_and_production_flag_rejected(self):
        self.policy['override'] = 'approve'
        self.policy['production_enabled'] = True
        self.reject_policy()


if __name__ == '__main__':
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(ReadinessTests))
    record = {'milestone': 'V2 M34', 'checked_at_utc': datetime.now(timezone.utc).isoformat(), 'status': 'PASS' if result.wasSuccessful() else 'FAIL', 'tests': result.testsRun, 'checks': unittest.defaultTestLoader.getTestCaseNames(ReadinessTests), 'source_git_text_sha256': {name: f.sha((ROOT / name).read_bytes().replace(b'\r\n', b'\n')) for name in ['tools/finance_m34.py', 'tools/readiness_m34.py', 'tools/check_v2_m34.py']}, 'synthetic_negative_cases': True, 'actual_finance_signoffs': 0, 'actual_legal_signoffs': 0, 'full_m34_done': False}
    (ROOT / 'evidence/v2/m34/tool-checks.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    if not result.wasSuccessful():
        raise SystemExit(1)
