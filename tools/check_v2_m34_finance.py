"""Read-only M33 fixture accounting-close capture and reconstruction."""
from pathlib import Path
import json
import uuid
from datetime import datetime, timezone
import finance_m34 as finance
from operations_m32 import Snapshot
ROOT=Path(__file__).resolve().parents[1]

def capture():
    obs=json.loads((ROOT/'evidence/v2/m33/observations.json').read_text(encoding='utf-8'))
    org=obs['organization_id']
    require=finance.require
    require(str(uuid.UUID(org))==org and obs['actual_companies']==0 and obs['live_enabled'] is False,'Only the declared M33 synthetic cohort is supported')
    with Snapshot('azums-m06-postgres-1') as snapshot:
     data=snapshot.query(f"""SELECT json_build_object(
    'invoices',(SELECT coalesce(json_agg(x ORDER BY created_at,id),'[]') FROM (SELECT id,state,document,document_sha256,total_minor::text,tax_minor::text,currency,created_at FROM billing_invoices WHERE organization_id='{org}') x),
    'usage',(SELECT coalesce(json_agg(x ORDER BY ordinal),'[]') FROM (SELECT id,ordinal,meter,source_kind,source_id,document,document_sha256 FROM billing_usage_events WHERE organization_id='{org}') x),
    'allocations',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT invoice_id,usage_id FROM billing_invoice_usage WHERE organization_id='{org}') x),
    'credits',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,invoice_id,amount_minor::text,tax_minor::text,document,document_sha256 FROM billing_credit_notes WHERE organization_id='{org}') x),
    'journals',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,invoice_id,source_kind,source_id,currency FROM billing_journals WHERE organization_id='{org}') x),
    'entries',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,journal_id,account,direction,amount_minor::text FROM billing_ledger_entries WHERE organization_id='{org}') x),
    'attempts',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,invoice_id,state,dispatches,request_document,request_sha256 FROM billing_collection_attempts WHERE organization_id='{org}') x),
    'receipts',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT attempt_id,document,document_sha256,effect_count FROM billing_fixture_receipts WHERE organization_id='{org}') x),
    'provider_events',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,attempt_id,invoice_id,document,document_sha256 FROM billing_provider_events WHERE organization_id='{org}') x),
    'costs',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT id,source_kind,source_id,document,document_sha256 FROM billing_cost_events WHERE organization_id='{org}') x),
    'reserve_policies',(SELECT json_build_object('solana',(SELECT document FROM sponsor_policies WHERE organization_id='{org}' ORDER BY revision DESC LIMIT 1),'base',(SELECT document FROM base_sponsor_policies WHERE organization_id='{org}' ORDER BY revision DESC LIMIT 1))),
    'reservations',(SELECT coalesce(json_agg(x),'[]') FROM (SELECT 'solana' AS network,id,payout_id,state,fee_ceiling_lamports::text AS ceiling_raw,modeled_fee_spent_lamports::text AS spent_raw FROM sponsor_reservations WHERE organization_id='{org}' UNION ALL SELECT 'base',id,payout_id,state,fee_ceiling_wei::text,modeled_fee_spent_wei::text FROM base_sponsor_reservations WHERE organization_id='{org}') x)
    );""")
     data.update(format='azums-m34-close-input-v1',organization_id=org,snapshot_at_utc=str(snapshot.meta['captured_at_utc']),scope='INTERNAL_FIXTURE_BILLING',actual_psp_verified=False,actual_sponsor_wallets_funded=False,real_vendor_liabilities_minor=None)
    return data

def main():
    folder=ROOT/'evidence/v2/m34'
    folder.mkdir(parents=True,exist_ok=True)
    data=capture()
    report=finance.write_report(data,folder)
    (folder/'finance-input.json').write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
    checks={'milestone':'V2 M34','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','source_git_text_sha256':{name:finance.sha((ROOT/name).read_bytes().replace(b'\r\n',b'\n')) for name in ['tools/finance_m34.py','tools/check_v2_m34_finance.py']},'invoice_count':report['invoice_count'],'canonical_usage_events':report['canonical_usage_events'],'journal_count':report['journal_count'],'entry_count':report['entry_count'],'fixture_collections_minor':report['fixture_collections_minor'],'debits_minor':report['debits_minor'],'credits_minor':report['credits_minor'],'accounts_receivable_minor':report['accounts_receivable_minor'],'actual_psp_verified':False,'funded_reserve_verified':False,'finance_policy_approved':False,'full_m34_done':False}
    (folder/'finance-checks.json').write_text(json.dumps(checks,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(checks))

if __name__=='__main__':main()
