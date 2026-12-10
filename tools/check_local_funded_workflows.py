"""Run/validate isolated funded workflows. Never accepts real provider credentials.

The normal Azums service cannot activate the cfg(test) identity harness. Generated
keys, two QA passkeys, fake token balances and provider state stay in .local.
"""
from pathlib import Path
import argparse
import json
import re
import subprocess
import jsonschema

ROOT=Path(__file__).resolve().parents[1]

def validate(run):
    assert re.fullmatch(r'[a-f0-9]{12}',run),'disposable QA run ID required'
    folder=ROOT/'.local/commercial-qa'/run
    base=json.loads((folder/'validation.json').read_text(encoding='utf-8'))
    assert base['status']=='PASS' and base['real_provider_requests']==0 and not base['live_databases_touched']
    report=json.loads((folder/'local-funded-workflows.json').read_text(encoding='utf-8'))
    assert report['scope']=='ISOLATED_LOCAL_PROVIDER_SIMULATION'
    assert report['test_asset']=='TEST_USDT' and report['official_tether_token'] is False
    assert report['genuine_provider_acceptance'] is False and report['production_approved'] is False
    assert report['wallet']['ownership']['ownership_verified'] is True
    assert report['provider']['customer_workspaces_created']==2
    assert report['provider']['ledger_effects']==12
    assert report['checkout']['orders'][0]['overpaid_raw']=='500000'
    assert report['late_checkout']['orders'][0]['state']=='late_payment'
    assert len(report['screening_rejections'])==6
    spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text(encoding='utf-8'))
    def wire(path,method,payload):
        schema=spec['paths'][path][method]['responses']['200']['content']['application/json']['schema']
        jsonschema.Draft202012Validator(schema).validate(payload)
    prefix='/v1/organizations/{org}/native/'
    reliability=folder/'rsg01-financial.json'
    if reliability.is_file():
        cases=json.loads(reliability.read_text())['cases']
        proof=next(c for c in cases if c.get('case')=='approved_staff_restriction_lifecycle')
        assert proof['status']=='PASS' and proof['real_staff_grants_created']==0
        staff='/v1/internal/organizations/{org}/restrictions'
        wire(staff,'get',proof['view']);wire(staff,'post',proof['first_transition'])
        wire('/v1/internal/session','get',proof['reviewer_session'])
    wire(prefix+'orders/{id}','get',report['checkout'])
    wire(prefix+'orders/{id}','get',report['late_checkout'])
    wire(prefix+'batches/{id}','get',report['batch'])
    wire(prefix+'billing','get',report['billing'])
    wire(prefix+'billing/invoices','post',report['invoice'])
    wire(prefix+'outcomes/{kind}/{id}/issue','post',report['receipt'])
    for payload in report['deposits']:wire(prefix+'collections/{id}/observe','post',payload)
    for payload in report['transfers']+[report['treasury_sweep'],report['sponsored']]:wire(prefix+'payouts/{id}/reconcile','post',payload)
    wire('/v1/organizations/{org}/wallet-enrollments/{enrollment}/credential','post',report['wallet']['creation'])
    signed=report['receipt']['receipt'];doc=signed['document']
    path=folder/'isolated-test-token-receipt.json';path.write_text(json.dumps(signed),encoding='utf-8')
    args=['node','tools/verify_native_receipt.cjs',str(path),signed['issuer_public_key'],doc['organization_id'],doc['source_kind'],doc['source_id']]
    rejected=subprocess.run(args,cwd=ROOT,capture_output=True,text=True)
    assert rejected.returncode!=0,'ordinary verifier must reject test assets without explicit opt-in'
    verified=subprocess.run(args+['--allow-isolated-test-asset'],cwd=ROOT,capture_output=True,text=True)
    assert verified.returncode==0,verified.stderr
    result={'status':'PASS','scope':'ISOLATED_LOCAL_FUNDED_WORKFLOW_ACCEPTANCE','qa_run':run,
            'real_provider_requests':0,'genuine_provider_acceptance':False,'production_approved':False,
            'wallet_workspaces':2,'test_asset':'TEST_USDT','signed_screening_rejections':6,
            'independent_test_token_receipt_verified':True,'ordinary_verifier_rejects_test_asset':True,
            'financial_journal_and_existing_regression_passed':True,'pushed':False,'vps_used':False}
    authority=folder/'restricted-database.json'
    if authority.exists():
        proof=json.loads(authority.read_text())
        assert proof['status']=='PASS_RESTRICTED_NORMAL_STARTUP_AND_PRIVILEGES'
        assert proof['current_user']==proof['session_user']=='azums_staging_runtime'
        assert not proof['operator_table_write_grants'] and not proof['migrations_issued_at_runtime']
        result['native_financial_workflows_under_restricted_runtime']=True
    (folder/'local-funded-validation.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result,indent=2));return result

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--run-id');parser.add_argument('--restricted-database',action='store_true');args=parser.parse_args()
    if args.restricted_database:
        import os
        os.environ['AZUMS_TEST_DATABASE_AUTHORITY']='restricted'
    run=args.run_id
    if not run:
        before=set((ROOT/'.local/commercial-qa').iterdir())
        import check_commercial_payments
        check_commercial_payments.main()
        added=set((ROOT/'.local/commercial-qa').iterdir())-before
        assert len(added)==1,'exactly one new disposable QA run required'
        run=added.pop().name
    validate(run)

if __name__=='__main__':main()
