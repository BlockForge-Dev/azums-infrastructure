"""Validate and report scripted fixture measurements; never customer acceptance.

Only an exact matching internal workload can be compared. Human setup time,
native payment reliability, actual costs and commercial proof remain unknown.
"""
from fractions import Fraction
from datetime import datetime, timezone
from pathlib import Path
import argparse
import csv
import hashlib
import json
import re
import uuid

ROOT = Path(__file__).resolve().parents[1]
WORKLOAD = ROOT / 'docs/v2/m33/workload.json'
MAX_BYTES = 32 * 1024 * 1024
ZERO_FLAGS = ['actual_companies', 'independent_developers', 'signed_paid_pilots', 'real_pricing_feedback_items']
IDS = ['wallet_id', 'destination_id', 'collection_id', 'order_id', 'payout_id', 'sweep_proposal_id', 'sweep_payout_id', 'receipt_id', 'invoice_id', 'recovery_case_id', 'recovery_payout_id']


def require(test, message):
    if not test:
        raise ValueError(message)


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def load(path):
    require(path.stat().st_size <= MAX_BYTES, 'Input exceeds bound')
    def pairs(items):
        result = {}
        for key, value in items:
            require(key not in result, 'Duplicate JSON field')
            result[key] = value
        return result
    def bad(_):
        raise ValueError('Non-finite JSON number')
    return json.loads(path.read_bytes(), object_pairs_hook=pairs, parse_constant=bad)


def integer(value):
    require(isinstance(value, str) and bool(re.fullmatch(r'0|[1-9][0-9]{0,77}', value)), 'Expected canonical exact unsigned integer string')
    return int(value)


def uuid_value(value):
    require(isinstance(value, str) and str(uuid.UUID(value)) == value, 'Expected canonical resource UUID')


def validate(value, workload=None):
    w = workload or load(WORKLOAD)
    require(w['mode'] == 'internal_loopback_fixture' and w['actor'] == 'automated_script', 'Unknown workload trust scope')
    allowed = {'format', 'run_id', 'organization_id', 'workload_sha256', 'runtime_source_commit', 'runtime_image_id', 'started_at_utc', 'finished_at_utc', 'scripted_bootstrap_ns', 'trials', 'source_hashes', 'live_enabled', *ZERO_FLAGS}
    require(set(value) == allowed and value['format'] == 'azums-m33-observations-v1', 'Unknown observation fields/format')
    require(value['workload_sha256'] == sha(canonical(w)), 'Workload identity mismatch')
    for flag in ZERO_FLAGS:
        require(type(value[flag]) is int and value[flag] == 0, 'A scripted run cannot establish commercial or independent evidence')
    require(value['live_enabled'] is False, 'Fixture run cannot enable live execution')
    uuid_value(value['run_id'])
    uuid_value(value['organization_id'])
    require(bool(re.fullmatch(r'[0-9a-f]{40}', value['runtime_source_commit'])) and bool(re.fullmatch(r'sha256:[0-9a-f]{64}', value['runtime_image_id'])), 'Invalid runtime identity')
    require(set(value['source_hashes']) == {'tools/check_v2_m33.py', 'tools/benchmark_m33.py'} and all(re.fullmatch('[0-9a-f]{64}', x) for x in value['source_hashes'].values()), 'Missing runner/report source identity')
    integer(value['scripted_bootstrap_ns'])
    started = datetime.fromisoformat(value['started_at_utc'])
    finished = datetime.fromisoformat(value['finished_at_utc'])
    require(started.tzinfo == timezone.utc and finished.tzinfo == timezone.utc and finished >= started, 'Invalid UTC observation window')
    assets = {a['asset_id']: a for a in w['assets']}
    require(isinstance(value['trials'], list) and len(value['trials']) <= len(assets) * w['repetitions_per_asset'], 'Too many trials')
    seen = set()
    for trial in value['trials']:
        require(set(trial) == {'asset_id', 'repetition', 'status', 'stages', 'gas_samples', 'invoice', 'identifiers'}, 'Unknown trial fields')
        asset = assets[trial['asset_id']]
        require(type(trial['repetition']) is int and 1 <= trial['repetition'] <= w['repetitions_per_asset'], 'Invalid repetition')
        key = (trial['asset_id'], trial['repetition'])
        require(key not in seen, 'Duplicate asset/repetition')
        seen.add(key)
        stages = trial['stages']
        require(isinstance(stages, list) and 1 <= len(stages) <= len(w['stages']), 'Missing/excess stages')
        require([s['stage'] for s in stages] == w['stages'][:len(stages)], 'Stages must be an ordered workload prefix')
        for stage in stages:
            require(set(stage) == {'stage', 'elapsed_ns', 'status'} and stage['status'] in {'SUCCEEDED', 'FAILED', 'UNKNOWN'}, 'Invalid stage')
            integer(stage['elapsed_ns'])
        status = 'UNKNOWN' if any(s['status'] == 'UNKNOWN' for s in stages) else 'FAILED' if any(s['status'] == 'FAILED' for s in stages) else 'SUCCEEDED'
        require(status == trial['status'] and (status != 'SUCCEEDED' or len(stages) == len(w['stages'])), 'Trial status contradicts measured stages')
        require(set(trial['identifiers']) <= set(IDS), 'Unknown resource identifier')
        for identifier in trial['identifiers'].values():
            uuid_value(identifier)
        require(isinstance(trial['gas_samples'], list) and len(trial['gas_samples']) <= 2, 'Invalid gas samples')
        phases = set()
        for cost in trial['gas_samples']:
            require(set(cost) == {'stage', 'payout_id', 'unit', 'modeled_cost_raw', 'actual_native_cost_verified', 'invoice_pass_through_minor', 'conversion_approved'}, 'Unknown native cost fields')
            require(cost['stage'] in {'sponsored_payout', 'manual_sweep'} and cost['stage'] not in phases, 'Duplicate/unknown fee sample phase')
            phases.add(cost['stage'])
            uuid_value(cost['payout_id'])
            require(cost['payout_id'] == trial['identifiers']['payout_id' if cost['stage'] == 'sponsored_payout' else 'sweep_payout_id'], 'Cost attached to wrong payout')
            require(cost['unit'] == ('wei' if asset['network_id'] == 'base-mainnet' else 'lamports'), 'Cross-chain native unit mismatch')
            integer(cost['modeled_cost_raw'])
            require(cost['actual_native_cost_verified'] is False and cost['conversion_approved'] is False and cost['invoice_pass_through_minor'] == '0', 'Modeled cost cannot become actual spend or converted billing')
        if trial['invoice'] is not None:
            invoice = trial['invoice']
            require(set(invoice) == {'id', 'document_sha256', 'currency', 'total_minor', 'production_invoice', 'commercial_prices_approved', 'customer_principal_used'}, 'Unknown invoice fields')
            uuid_value(invoice['id'])
            require(invoice['id'] == trial['identifiers']['invoice_id'] and re.fullmatch('[0-9a-f]{64}', invoice['document_sha256']) and invoice['currency'] == 'USD', 'Invalid invoice identity/currency')
            integer(invoice['total_minor'])
            require(all(invoice[k] is False for k in ['production_invoice', 'commercial_prices_approved', 'customer_principal_used']), 'Illustrative invoice cannot become a commercial/customer-principal charge')
        if status == 'SUCCEEDED':
            require(set(trial['identifiers']) == set(IDS) and len(phases) == 2 and trial['invoice'] is not None, 'Successful trial lacks complete workflow evidence')
    return w


def summary(value, workload=None):
    w = validate(value, workload)
    expected = len(w['assets']) * w['repetitions_per_asset']
    groups = []
    for asset in w['assets']:
        trials = [x for x in value['trials'] if x['asset_id'] == asset['asset_id']]
        for name in w['stages']:
            samples = [s for t in trials for s in t['stages'] if s['stage'] == name]
            times = sorted(integer(s['elapsed_ns']) for s in samples)
            n = len(times)
            groups.append({'asset_id': asset['asset_id'], 'stage': name, 'sample_count': n, 'succeeded': sum(s['status'] == 'SUCCEEDED' for s in samples), 'failed': sum(s['status'] == 'FAILED' for s in samples), 'unknown': sum(s['status'] == 'UNKNOWN' for s in samples), 'min_ns': str(times[0]) if n else None, 'p50_nearest_rank_ns': str(times[(n + 1) // 2 - 1]) if n else None, 'max_ns': str(times[-1]) if n else None, 'p95_ns': str(times[(95 * n + 99) // 100 - 1]) if n >= 20 else None})
    costs = []
    for asset in w['assets']:
        for stage in ['sponsored_payout', 'manual_sweep']:
            values = [integer(c['modeled_cost_raw']) for t in value['trials'] if t['asset_id'] == asset['asset_id'] for c in t['gas_samples'] if c['stage'] == stage]
            costs.append({'asset_id': asset['asset_id'], 'stage': stage, 'unit': 'wei' if asset['network_id'] == 'base-mainnet' else 'lamports', 'sample_count': len(values), 'modeled_total_raw': str(sum(values)) if values else None, 'actual_native_cost_raw': None, 'usd_conversion': None})
    succeeded = sum(t['status'] == 'SUCCEEDED' for t in value['trials'])
    return {'format': 'azums-m33-summary-v1', 'run_id': value['run_id'], 'trust_scope': 'INTERNAL_SCRIPTED_FIXTURES_ONLY', 'expected_trials': expected, 'observed_trials': len(value['trials']), 'succeeded_trials': succeeded, 'failed_trials': sum(t['status'] == 'FAILED' for t in value['trials']), 'unknown_trials': sum(t['status'] == 'UNKNOWN' for t in value['trials']), 'missing_trials': expected - len(value['trials']), 'scripted_completion_ratio': str(Fraction(succeeded, expected)), 'human_developer_setup_ns': None, 'actual_payment_reliability': None, 'actual_customer_companies': 0, 'signed_paid_pilots': 0, 'commercial_feedback_items': 0, 'latencies': groups, 'modeled_company_fee_samples': costs, 'full_m33_done': False, 'live_enabled': False}


def compare(candidate, baseline, workload=None):
    w = workload or load(WORKLOAD)
    c = summary(candidate, w)
    if baseline is None:
        return {'status': 'NO_COMPARATOR_EVIDENCE', 'ratios': [], 'independent_comparison_verified': False, 'incumbent_superiority_proven': False}
    b = summary(baseline, w)
    if candidate['run_id'] == baseline['run_id']:
        return {'status': 'SAME_RUN_NOT_A_COMPARATOR', 'ratios': [], 'independent_comparison_verified': False, 'incumbent_superiority_proven': False}
    if c['succeeded_trials'] != c['expected_trials'] or b['succeeded_trials'] != b['expected_trials']:
        return {'status': 'INCOMPLETE_MATCHED_WORKLOAD', 'ratios': [], 'independent_comparison_verified': False, 'incumbent_superiority_proven': False}
    ratios = []
    for current, previous in zip(c['latencies'], b['latencies'], strict=True):
        require((current['asset_id'], current['stage'], current['sample_count']) == (previous['asset_id'], previous['stage'], previous['sample_count']), 'Unmatched metric sample')
        denominator = integer(previous['p50_nearest_rank_ns'])
        ratios.append({'asset_id': current['asset_id'], 'stage': current['stage'], 'candidate_over_baseline_p50': str(Fraction(integer(current['p50_nearest_rank_ns']), denominator)) if denominator else None, 'status': 'ARITHMETIC_ONLY' if denominator else 'ZERO_BASELINE'})
    return {'status': 'INTERNAL_MATCHED_WORKLOAD_ARITHMETIC_ONLY', 'ratios': ratios, 'independent_comparison_verified': False, 'incumbent_superiority_proven': False}


def write_reports(observations, output, baseline=None):
    output = output.resolve()
    require(output.is_relative_to(ROOT / 'evidence/v2/m33') and not output.exists(), 'Use a new M33 evidence report directory')
    s = summary(observations)
    report = {'observations_sha256': sha(canonical(observations)), 'summary': s, 'comparison': compare(observations, baseline)}
    output.mkdir(parents=True)
    (output / 'benchmark-report.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    with (output / 'latencies.csv').open('x', encoding='utf-8', newline='') as f:
        writer = csv.DictWriter(f, fieldnames=list(s['latencies'][0]))
        writer.writeheader()
        writer.writerows(s['latencies'])
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('observations', type=Path)
    parser.add_argument('--baseline', type=Path)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    try:
        report = write_reports(load(args.observations), args.output, load(args.baseline) if args.baseline else None)
    except (ValueError, KeyError, TypeError, OSError):
        parser.exit(1, 'Benchmark input/report failed; untrusted/private values omitted.\n')
    print(json.dumps({'status': 'INTERNAL_REPORT_CREATED', 'succeeded_trials': report['summary']['succeeded_trials'], 'comparator_status': report['comparison']['status'], 'full_m33_done': False}))


if __name__ == '__main__':
    main()
