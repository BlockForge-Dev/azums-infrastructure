"""Scenario analysis, not observed customer costs or approval to charge.

Only the Rust-owned catalog supplies prices. Published PAYG signing rates are
explicit assumptions. Unpriced services prevent certified gross-margin claims.
"""
from decimal import Decimal, ROUND_HALF_UP
from pathlib import Path
import csv, json

ROOT=Path(__file__).resolve().parents[1]
D=Decimal
def money(v):return str(v.quantize(D('.01'),rounding=ROUND_HALF_UP))

def main():
    catalog=json.loads((ROOT/'crates/identity/config/pricing-proposed-v1.json').read_text())
    directory=ROOT/'evidence/providers/pricing';directory.mkdir(parents=True,exist_ok=True)
    scenarios={
        'collections_90pct_payouts_10pct':D('.1'),
        'collections_50pct_payouts_50pct':D('.5'),
        'payouts_100pct_one_signature_each':D('1'),
        'payouts_80pct_crosschain_20pct_two_signatures':D('1.2'),
    }
    rows=[]
    for p in catalog['plans']:
        if p['id'] not in ['launch','growth','scale']:continue
        operations=D(p['monthly_completed_operations'])
        for interval,raw,months in [('monthly',p['monthly_minor'],D(1)),('annual',p['annual_minor'],D(12))]:
            subscription_revenue=D(raw)/100/months
            for scenario,signatures_per_operation in scenarios.items():
                signatures=operations*signatures_per_operation
                signing_cost=signatures*D('.10')
                # In the 20% CCTP scenario, include its explicit customer surcharge
                # in revenue, while still counting each workflow only once.
                surcharge=operations*D('.20')*D(p['cctp_surcharge_minor'])/100 if scenario.startswith('payouts_80pct') else D(0)
                revenue=subscription_revenue+surcharge
                contribution=revenue-signing_cost
                rows.append(dict(plan=p['id'],billing=interval,scenario=scenario,completed_operations=str(operations),signatures_per_completed_operation=str(signatures_per_operation),signature_count=str(signatures),subscription_monthly_equivalent_usd=money(subscription_revenue),cctp_surcharge_revenue_usd=money(surcharge),total_modeled_revenue_usd=money(revenue),signing_cost_usd=money(signing_cost),contribution_before_other_costs_usd=money(contribution),margin_ceiling_before_other_costs_pct=money(100*contribution/revenue),cost_validation='INCOMPLETE',production_approved=False))
    with (directory/'signing-scenarios.csv').open('w',newline='',encoding='utf-8') as f:
        writer=csv.DictWriter(f,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
    result={
        'catalog_version':catalog['version'],'status':'PROPOSED_NOT_COST_VALIDATED',
        'unit_cost_assumptions':{'turnkey_payg_signature_usd':'0.10','free_signatures_account_wide_per_month':25,'free_signature_credit_allocated_to_individual_customer':0,'alchemy_payg_usd_per_million_compute_units':'0.52'},
        'scope':'Signing contribution scenarios are upper bounds on gross margin, not certified gross margins. No real customer usage is assumed.',
        'unpriced_or_unconfirmed':['Paystack account-specific USD processing and settlement fees and taxes','Actual RPC polling/subscription bytes and method mix','Turnkey wallet capacity or enterprise contract: published PAYG limit 1000 wallets; Growth and Scale exceed it','Compliance screening provider and case costs','Gas and sponsorship approved pass-through terms','Hostinger allocation, PostgreSQL backups, email, support, observability and security','Failed or uncertain signing attempts may incur cost without a billable completion','Customer authorization and retention requirements for active-wallet measurement'],
        'sources':{'turnkey':'https://www.turnkey.com/pricing','alchemy':'https://www.alchemy.com/pricing','rpc_units':'https://www.alchemy.com/docs/reference/compute-unit-costs'},
        'production_purchases_enabled':False,'scenarios':rows,
    }
    (directory/'analysis.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print('Proposed tariff analysis written: signature-cost scenarios, explicit missing costs and production gate closed.')

if __name__=='__main__':main()
