"""Offline tests of benchmark denominators, units, comparability and claim gates."""
from pathlib import Path
from unittest.mock import patch
import copy
import json
import tempfile
import unittest
import uuid

import benchmark_m33 as b

ROOT = Path(__file__).resolve().parents[1]


def fixture():
    w = b.load(b.WORKLOAD)
    trials = []
    for asset in w['assets']:
        for repetition in [1, 2]:
            ids = {key: str(uuid.uuid4()) for key in b.IDS}
            costs = [{'stage': stage, 'payout_id': ids[key], 'unit': 'wei' if asset['asset_id'] == 'USDC_BASE' else 'lamports', 'modeled_cost_raw': '42000000000000' if asset['asset_id'] == 'USDC_BASE' else '5000', 'actual_native_cost_verified': False, 'invoice_pass_through_minor': '0', 'conversion_approved': False} for stage, key in [('sponsored_payout', 'payout_id'), ('manual_sweep', 'sweep_payout_id')]]
            trials.append({'asset_id': asset['asset_id'], 'repetition': repetition, 'status': 'SUCCEEDED', 'stages': [{'stage': stage, 'elapsed_ns': str(10 ** 16 + repetition), 'status': 'SUCCEEDED'} for stage in w['stages']], 'gas_samples': costs, 'invoice': {'id': ids['invoice_id'], 'document_sha256': 'a' * 64, 'currency': 'USD', 'total_minor': '100', 'production_invoice': False, 'commercial_prices_approved': False, 'customer_principal_used': False}, 'identifiers': ids})
    return {'format': 'azums-m33-observations-v1', 'run_id': str(uuid.uuid4()), 'organization_id': str(uuid.uuid4()), 'workload_sha256': b.sha(b.canonical(w)), 'runtime_source_commit': 'a' * 40, 'runtime_image_id': 'sha256:' + 'b' * 64, 'started_at_utc': '2026-11-17T00:00:00+00:00', 'finished_at_utc': '2026-11-17T01:00:00+00:00', 'scripted_bootstrap_ns': '100', 'trials': trials, 'source_hashes': {'tools/check_v2_m33.py': 'a' * 64, 'tools/benchmark_m33.py': 'b' * 64}, 'live_enabled': False, **dict.fromkeys(b.ZERO_FLAGS, 0)}


class BenchmarkTests(unittest.TestCase):
    def setUp(self):
        self.value = fixture()

    def rejected(self, value):
        with self.assertRaises((ValueError, KeyError, TypeError)):
            b.validate(value)

    def test_01_complete_scripted_run_cannot_become_customer_proof(self):
        s = b.summary(self.value)
        self.assertEqual(s['succeeded_trials'], 6)
        self.assertEqual(len(s['latencies']), 27)
        self.assertIsNone(s['human_developer_setup_ns'])
        self.assertIsNone(s['actual_payment_reliability'])
        self.assertEqual(s['actual_customer_companies'], 0)
        self.assertFalse(s['full_m33_done'])

    def test_02_missing_trial_stays_in_denominator(self):
        self.value['trials'].pop()
        s = b.summary(self.value)
        self.assertEqual((s['expected_trials'], s['observed_trials'], s['missing_trials']), (6, 5, 1))
        self.assertEqual(s['scripted_completion_ratio'], '5/6')

    def test_03_failed_stage_stays_in_denominator(self):
        t = self.value['trials'][0]
        t['stages'][-1]['status'] = t['status'] = 'FAILED'
        s = b.summary(self.value)
        self.assertEqual((s['failed_trials'], s['succeeded_trials'], s['expected_trials']), (1, 5, 6))

    def test_04_unknown_is_not_success_or_failure(self):
        t = self.value['trials'][0]
        t['stages'][-1]['status'] = t['status'] = 'UNKNOWN'
        s = b.summary(self.value)
        self.assertEqual((s['unknown_trials'], s['failed_trials'], s['succeeded_trials']), (1, 0, 5))

    def test_05_duplicate_trial_and_unknown_asset_rejected(self):
        self.value['trials'][1] = copy.deepcopy(self.value['trials'][0])
        self.rejected(self.value)
        self.value = fixture()
        self.value['trials'][0]['asset_id'] = 'USDT_BASE'
        self.rejected(self.value)

    def test_06_noncanonical_or_inexact_times_rejected(self):
        for value in ['01', '-1', '1.0', '1e6', 1, True, 1.5]:
            x = copy.deepcopy(self.value)
            x['trials'][0]['stages'][0]['elapsed_ns'] = value
            self.rejected(x)

    def test_07_nanoseconds_above_float_precision_remain_exact(self):
        s = b.summary(self.value)
        self.assertEqual(s['latencies'][0]['min_ns'], '10000000000000001')

    def test_08_cross_chain_native_units_rejected(self):
        self.value['trials'][0]['gas_samples'][0]['unit'] = 'wei'
        self.rejected(self.value)

    def test_09_modeled_fee_cannot_become_actual_or_usd(self):
        for key, value in [('actual_native_cost_verified', True), ('conversion_approved', True), ('invoice_pass_through_minor', '1')]:
            x = copy.deepcopy(self.value)
            x['trials'][0]['gas_samples'][0][key] = value
            self.rejected(x)

    def test_10_illustrative_invoice_cannot_become_commercial(self):
        for key in ['production_invoice', 'commercial_prices_approved', 'customer_principal_used']:
            x = copy.deepcopy(self.value)
            x['trials'][0]['invoice'][key] = True
            self.rejected(x)

    def test_11_success_requires_full_evidence_and_ordered_stages(self):
        for mutate in [lambda t: t['stages'].pop(), lambda t: t['identifiers'].pop('receipt_id'), lambda t: t['gas_samples'].pop(), lambda t: t.__setitem__('invoice', None), lambda t: t['stages'].reverse()]:
            x = copy.deepcopy(self.value)
            mutate(x['trials'][0])
            self.rejected(x)

    def test_12_unknown_fields_and_live_claims_rejected(self):
        for key, value in [('private_key', 'not-accepted'), ('live_enabled', True), ('human_setup_ns', '100')]:
            x = copy.deepcopy(self.value)
            x[key] = value
            self.rejected(x)
        for key in b.ZERO_FLAGS:
            x = copy.deepcopy(self.value)
            x[key] = 1
            self.rejected(x)

    def test_13_changed_workload_cannot_be_compared(self):
        self.value['workload_sha256'] = '0' * 64
        self.rejected(self.value)

    def test_14_time_window_requires_utc_and_order(self):
        for value in ['2026-11-16T00:00:00+00:00', '2026-11-17T01:00:00', 'not-a-date']:
            x = copy.deepcopy(self.value)
            x['finished_at_utc'] = value
            self.rejected(x)

    def test_15_runtime_and_source_identity_required(self):
        self.value['source_hashes'] = {}
        self.rejected(self.value)

    def test_16_missing_comparator_does_not_create_improvement(self):
        c = b.compare(self.value, None)
        self.assertEqual(c['status'], 'NO_COMPARATOR_EVIDENCE')
        self.assertEqual(c['ratios'], [])
        self.assertFalse(c['incumbent_superiority_proven'])

    def test_17_same_run_is_not_comparator_evidence(self):
        self.assertEqual(b.compare(self.value, self.value)['status'], 'SAME_RUN_NOT_A_COMPARATOR')

    def test_18_matching_replays_produce_only_exact_internal_arithmetic(self):
        baseline = copy.deepcopy(self.value)
        baseline['run_id'] = str(uuid.uuid4())
        for t in baseline['trials']:
            for stage in t['stages']:
                stage['elapsed_ns'] = str(int(stage['elapsed_ns']) * 2)
        c = b.compare(self.value, baseline)
        self.assertTrue(all(x['candidate_over_baseline_p50'] == '1/2' for x in c['ratios']))
        self.assertFalse(c['independent_comparison_verified'])
        self.assertFalse(c['incumbent_superiority_proven'])

    def test_19_zero_baseline_has_no_ratio(self):
        baseline = copy.deepcopy(self.value)
        baseline['run_id'] = str(uuid.uuid4())
        for t in baseline['trials']:
            for stage in t['stages']:
                stage['elapsed_ns'] = '0'
        c = b.compare(self.value, baseline)
        self.assertTrue(all(x['candidate_over_baseline_p50'] is None and x['status'] == 'ZERO_BASELINE' for x in c['ratios']))

    def test_20_incomplete_baseline_cannot_look_faster(self):
        baseline = copy.deepcopy(self.value)
        baseline['run_id'] = str(uuid.uuid4())
        baseline['trials'].pop()
        c = b.compare(self.value, baseline)
        self.assertEqual(c['status'], 'INCOMPLETE_MATCHED_WORKLOAD')
        self.assertEqual(c['ratios'], [])

    def test_21_cost_units_and_phase_samples_stay_separate(self):
        costs = b.summary(self.value)['modeled_company_fee_samples']
        self.assertEqual(len(costs), 6)
        self.assertEqual(costs[0]['modeled_total_raw'], '10000')
        self.assertEqual(costs[-1]['modeled_total_raw'], '84000000000000')
        self.assertTrue(all(c['actual_native_cost_raw'] is None and c['usd_conversion'] is None for c in costs))

    def test_22_small_samples_have_no_p95_claim(self):
        self.assertTrue(all(x['p95_ns'] is None for x in b.summary(self.value)['latencies']))

    def test_23_duplicate_json_and_nonfinite_values_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / 'input.json'
            for raw in [b'{"a":1,"a":2}', b'{"a":NaN}']:
                path.write_bytes(raw)
                with self.assertRaises(ValueError):
                    b.load(path)

    def test_24_report_output_is_confined_new_and_exact_csv(self):
        (ROOT / '.local').mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / '.local', prefix='m33-report-test-') as temp, patch.object(b, 'ROOT', Path(temp)):
            output = Path(temp) / 'evidence/v2/m33/report'
            b.write_reports(self.value, output)
            raw = (output / 'latencies.csv').read_bytes()
            self.assertEqual(raw.count(b'\r\n'), 28)
            self.assertNotIn(b'\r\r\n', raw)
            for target in [output, Path(temp) / 'outside']:
                with self.assertRaises(ValueError):
                    b.write_reports(self.value, target)


if __name__ == '__main__':
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(BenchmarkTests))
    folder = ROOT / 'evidence/v2/m33'
    folder.mkdir(parents=True, exist_ok=True)
    record = {'milestone': 'V2 M33', 'status': 'PASS' if result.wasSuccessful() else 'FAIL', 'tests': result.testsRun, 'checks': unittest.defaultTestLoader.getTestCaseNames(BenchmarkTests), 'source_git_text_sha256': {name: b.sha((ROOT / name).read_bytes().replace(b'\r\n', b'\n')) for name in ['tools/benchmark_m33.py', 'tools/check_v2_m33_benchmark.py']}, 'synthetic_unit_data_only': True, 'actual_companies': 0, 'independent_comparison_verified': False, 'full_m33_done': False}
    (folder / 'tool-checks.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    if not result.wasSuccessful():
        raise SystemExit(1)
