"""Compile a local M34 review packet; this tool cannot accept external signoffs.

Structured claims, exact fixture finance and observed local public bytes are
engineering checks. Every actual company/legal/finance/live approval stays open.
"""
from pathlib import Path
from datetime import datetime, timezone
import argparse
import csv
import json
import urllib.request

from benchmark_m33 import load
from finance_m34 import require, sha, canonical, close

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = {f'P{i:02d}': 'LOCAL_FIXTURE' for i in range(1, 18)}
EXPECTED.update(P06='LOCAL_MONITOR_ONLY', P08='MANUAL_FIXTURE', P09='LOCAL_SIMULATION', P11='SEPARATELY_GATED', P15='PLANNED', P16='PLANNED', P17='EXCLUDED')
FALSE_FLAGS = ['base_eoa_gasless', 'restricted_auto_sweep_live', 'noncustodial_model_certified', 'vendor_screening_is_legal_clearance', 'actual_psp_connected', 'commercial_prices_approved', 'actual_sponsor_wallets_funded', 'production_enabled', 'full_m34_done']
BLOCKERS = [
    ('COMPANY_AND_SERVICE_SCOPE', 'Founder / qualified counsel', 'Verified entity and exact jurisdiction/service/customer permissions'),
    ('CUSTOMER_AND_PRIVACY_DOCUMENTS', 'Qualified counsel', 'Executed terms, liability allocation, privacy/DPA, KYB responsibilities and retention'),
    ('FINANCE_TAX_AND_PRICING', 'Finance / qualified counsel', 'Approved accounting/tax treatment, commercial tariffs and actual PSP reconciliation'),
    ('VENDOR_AND_FUNDED_RESERVES', 'Finance / treasury owner', 'Actual vendor invoices/liabilities, independently observed sponsor funds and reserve policy'),
    ('NATIVE_PROVIDER_AND_RISK', 'Engineering / security / risk', 'Exact signer/chain/asset/gas/delegation/provider and risk certification'),
    ('RESPONDER_AND_HOSTED_STATUS', 'SRE / support owner', 'Actual responder, hosted operations/status, approved SLA and incident channel'),
    ('CUSTOMER_COMMERCIAL_PROOF', 'Founder / product', 'Two real company trials, attributable feedback and commercial decision'),
    ('INDEPENDENT_RELEASE_AUTHORITY', 'Founder / external security', 'M31 signed assessment and verified release authority for enabled paths'),
]


def validate(policy, finance):
    expected_keys = {'format', 'mode', 'product_manifest_git_text_sha256', 'features', 'assets', 'cctp_assets', 'status_page', 'support', 'legal', 'external_approvals', *FALSE_FLAGS}
    require(set(policy) == expected_keys and policy['format'] == 'azums-m34-readiness-policy-v1' and policy['mode'] == 'LOCAL_SANDBOX_PREVIEW', 'Unknown readiness policy')
    manifest = (ROOT / 'docs/v2/m00/product-lines.csv').read_bytes().replace(b'\r\n', b'\n')
    require(policy['product_manifest_git_text_sha256'] == sha(manifest), 'Product manifest changed')
    products = list(csv.DictReader(manifest.decode().splitlines()))
    require({p['id'] for p in products} == set(EXPECTED), 'Required product inventory changed')
    require(len(policy['features']) == len(EXPECTED), 'Missing/duplicate product claim')
    seen = set()
    for row in policy['features']:
        require(set(row) == {'id', 'status', 'native_certified'} and row['id'] not in seen, 'Ambiguous product claim')
        require(row['id'] in EXPECTED and row['status'] == EXPECTED[row['id']] and row['native_certified'] is False, 'Unsupported live or complete-product claim')
        seen.add(row['id'])
    require(all(policy[x] is False for x in FALSE_FLAGS), 'Local packet cannot enable or approve a live capability')
    require(policy['assets'] == ['USDC_SOL', 'USDT_SOL', 'USDC_BASE'] and policy['cctp_assets'] == ['USDC_SOL', 'USDC_BASE'], 'Unsupported asset/route claim')
    require(policy['status_page'] == {'publicly_deployed': False, 'url': None, 'uptime_sla': None}, 'Unverified hosted status or uptime promise')
    require(policy['support'] == {'external_channel': None, 'smtp_configured': False, 'actual_responder': None, 'sla_approved': False, 'impersonation_enabled': False}, 'Unverified support promise or staff authority')
    require(policy['legal'] == {'registered_entity': None, 'incorporation_country': None, 'approved_service_geographies': [], 'verified_counsel_record': None, 'executed_terms': None, 'privacy_dpa_approved': False, 'tax_treatment_approved': False}, 'Local tool does not verify legal/entity/signature authority')
    require(policy['external_approvals'] == [], 'External signoffs require separately verified authority')
    require(finance['status'] == 'LOCAL_BOOKS_RECONCILED' and finance['scope'] == 'INTERNAL_FIXTURE_BILLING', 'Missing local finance reconstruction')
    require(finance['real_cash_collected_minor'] is None and finance['real_vendor_liabilities_minor'] is None and all(finance[k] is False for k in ['actual_psp_verified', 'finance_policy_approved', 'tax_treatment_approved', 'commercial_prices_approved', 'funded_reserve_verified', 'customer_principal_used', 'production_invoicing_enabled', 'full_m34_done']), 'Fixture finance cannot supply specialist/funding acceptance')
    require(finance['debits_minor'] == finance['credits_minor'], 'Unbalanced fixture close')
    return products


def public_observation():
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    files = {'/site': 'tests/fixtures/legacy-web/website/index.html', '/assets/website.js': 'tests/fixtures/legacy-web/website/website.js', '/developers': 'tests/fixtures/legacy-web/developer/index.html'}
    hashes = {}
    for url, name in files.items():
        with opener.open('http://127.0.0.1:18080' + url, timeout=10) as response:
            require(response.status == 200, 'Local public page unavailable')
            raw = response.read()
        require(raw == (ROOT / name).read_bytes(), 'Served public bytes differ from checked local source')
        hashes[url] = sha(raw)
    site = (ROOT / 'tests/fixtures/legacy-web/website/index.html').read_text(encoding='utf-8')
    routes = (ROOT / 'tests/fixtures/legacy-web/website/website.js').read_text(encoding='utf-8')
    require('live financial paths are not enabled' in site and 'USDT never uses CCTP' in routes and 'EOA gasless transfers are not assumed' in routes, 'Expected sandbox/route disclosures missing')
    return {'served_local_sha256': hashes, 'scope': 'EXACT_LOCAL_COPY_AND_SELECTED_EXPLICIT_DISCLOSURES', 'comprehensive_legal_or_marketing_approval': False, 'hosted_status_page_verified': False}


def compile_readiness(policy, finance, observation=None):
    products = validate(policy, finance)
    blockers = [{'id': id, 'owner_role': role, 'required': requirement, 'status': 'OPEN', 'accepted_by': None} for id, role, requirement in BLOCKERS]
    expired = [r['network'] for r in finance['native_reserve_models'] if r['policy_expired_at_snapshot']]
    if expired:
        blockers.append({'id': 'EXPIRED_FIXTURE_FEE_POLICIES', 'owner_role': 'Authorized fixture operator', 'required': 'Review expired modeled policies before another synthetic sponsored operation; no automatic renewal or real funding implied', 'status': 'OPEN', 'accepted_by': None})
    return {'format': 'azums-m34-readiness-report-v1', 'policy_canonical_sha256': sha(canonical(policy)), 'finance_canonical_sha256': sha(canonical(finance)), 'local_checks': {'fixture_books_reconciled': True, 'structured_product_claims_consistent': True, 'public_copy_observed': observation is not None}, 'feature_count': len(products), 'release_decision': 'DO_NOT_ENABLE_LIVE', 'allowed_review_copy_scope': 'LOCAL_SANDBOX_PREVIEW', 'approved_to_publish': False, 'blockers': blockers, 'expired_fixture_policy_networks': expired, 'public_copy_observation': observation, 'actual_legal_signoffs': 0, 'actual_finance_signoffs': 0, 'actual_customer_acceptances': 0, 'actual_vendor_reserves_verified': False, 'status_page_published': False, 'support_sla_promised': False, 'external_messages_sent': 0, 'full_m34_done': False, 'production_enabled': False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--policy', type=Path, default=ROOT / 'docs/v2/m34/readiness-policy.json')
    args = parser.parse_args()
    try:
        policy = load(args.policy)
        finance = load(ROOT / 'evidence/v2/m34/finance-close.json')
        require(finance == close(load(ROOT / 'evidence/v2/m34/finance-input.json')), 'Finance report differs from reconstructed source books')
        report = compile_readiness(policy, finance, public_observation())
        report['checked_at_utc'] = datetime.now(timezone.utc).isoformat()
        report['source_git_text_sha256'] = sha(Path(__file__).read_bytes().replace(b'\r\n', b'\n'))
        (ROOT / 'evidence/v2/m34/readiness.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    except (ValueError, KeyError, TypeError, OSError):
        parser.exit(1, 'Readiness preparation check failed; untrusted/private details omitted.\n')
    print(json.dumps({'status': 'LOCAL_PACKET_CONSISTENT_LIVE_BLOCKED', 'features': report['feature_count'], 'open_gates': len(report['blockers']), 'release_decision': report['release_decision'], 'full_m34_done': False}))


if __name__ == '__main__':
    main()
