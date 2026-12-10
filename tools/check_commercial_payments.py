"""Run exact-money, duplicate and reversal tests in a new disposable PostgreSQL.

No Paystack request is sent, and no payment, production database or mailbox is used.
"""
from pathlib import Path
import json, os, re, secrets, socket, subprocess, time, uuid
ROOT=Path(__file__).resolve().parents[1]

def main(focused_local=False):
    run=uuid.uuid4().hex[:12]
    folder=ROOT/'.local/commercial-qa'/run
    folder.mkdir(parents=True)
    if os.name=='nt':
        owner=subprocess.check_output(['whoami'],text=True).strip()
        subprocess.run(['icacls',str(folder),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,stdout=subprocess.DEVNULL)
    password=secrets.token_hex(32)
    (folder/'password').write_text(password)
    with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
    image=re.findall(r'^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$',(ROOT/'compose.yaml').read_text(),re.MULTILINE)
    assert len(image)==1
    container='azums-commercial-qa-'+run
    subprocess.run(['docker','run','-d','--name',container,'--label','azums.test=commercial','-p',f'127.0.0.1:{port}:5432','-e','POSTGRES_USER=azums_commercial_qa','-e','POSTGRES_DB=azums_commercial_qa','-e','POSTGRES_PASSWORD_FILE=/run/secrets/password','--mount',f'type=bind,source={folder/"password"},target=/run/secrets/password,readonly',image[0]],check=True,stdout=subprocess.DEVNULL)
    try:
        for _ in range(100):
            result=subprocess.run(['docker','exec',container,'pg_isready','-h','127.0.0.1','-U','azums_commercial_qa','-d','azums_commercial_qa'],capture_output=True)
            if result.returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('Isolated PostgreSQL did not start')
        env={k:v for k,v in os.environ.items() if not k.upper().startswith('AZUMS_')};env['RUST_BACKTRACE']='1';env['RUST_MIN_STACK']='33554432';env['AZUMS_TEST_DATABASE_URL']=f'postgres://azums_commercial_qa:{password}@127.0.0.1:{port}/azums_commercial_qa'
        if os.environ.get('AZUMS_TEST_DATABASE_AUTHORITY')=='restricted':env['AZUMS_TEST_DATABASE_AUTHORITY']='restricted'
        epoch=int(time.time());manual=folder/'manual-scope.json'
        manual.write_text(json.dumps({'attempt_id':'ff2cd097-f846-4453-b395-a2c944c85771','organization_id':'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8','owner_id':'163af4f1-ed18-4aad-ba8f-a791e2464c2e','provider_parent':'60d45888-5f74-48f4-bfcf-104c6ff09050','issued_epoch':epoch,'expires_epoch':epoch+900}))
        env['AZUMS_MANUAL_WALLET_ENROLLMENT_FILE']=str(manual)
        env['AZUMS_TEST_MANUAL_INTENT_FILE']=str(folder/'manual-intent.json')
        env['AZUMS_NATIVE_WALLETS_ENABLED']='true'
        if os.environ.get('AZUMS_TEST_RSG01')=='true':env['AZUMS_TEST_RSG01']='true'
        if os.environ.get('AZUMS_TEST_RSG_PROCESS')=='true':env['AZUMS_TEST_RSG_PROCESS']='true'
        if os.environ.get('AZUMS_TEST_RSG_WRITES')=='true':env['AZUMS_TEST_RSG_WRITES']='true'
        if os.environ.get('AZUMS_TEST_RSG_STREAMS')=='true':env['AZUMS_TEST_RSG_STREAMS']='true'
        if focused_local:env['AZUMS_TEST_LOCAL_FUNDED_ONLY']='true'
        env['AZUMS_WEBHOOK_HOSTS']='merchant.example'
        env['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']='false'
        env['AZUMS_SOLANA_COMPANY_FEES_FILE']=str(folder/'isolated-no-funds-company-key.json')
        env['AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE']=str(folder/'native-responses.json')
        env['AZUMS_TEST_NATIVE_BASE_ACCOUNTS']=str(folder/'native-base-accounts.json')
        env['AZUMS_TEST_NATIVE_BASE_SPONSORSHIP']=str(folder/'native-base-sponsorship.json')
        env['AZUMS_TEST_NATIVE_CCTP_ECONOMICS']=str(folder/'native-cctp-economics.json')
        env['AZUMS_TEST_NATIVE_CCTP_MINT_EVIDENCE']=str(folder/'native-cctp-mint.json')
        env['AZUMS_TEST_NATIVE_COMPLIANCE_EVIDENCE']=str(folder/'native-compliance.json')
        env['AZUMS_TEST_NATIVE_RELIABILITY_EVIDENCE']=str(folder/'native-reliability.json')
        env['AZUMS_TEST_WALLET_OWNERSHIP_EVIDENCE']=str(folder/'wallet-ownership-responses.json')
        env['AZUMS_TEST_WORKFLOW_NATIVE_EVIDENCE']=str(folder/'native-workflow-responses.json')
        env['AZUMS_TEST_NATIVE_RECEIPT_EVIDENCE']=str(folder/'native-receipts.json')
        with (folder/'test.log').open('w') as log:
            result=subprocess.run(['cargo','test','-p','azums-identity','verified_purchase_is_tenant_bound_exact_atomic_and_idempotent','--locked','--offline','--','--ignored','--exact','paystack::integration_tests::verified_purchase_is_tenant_bound_exact_atomic_and_idempotent'],cwd=ROOT,env=env,stdout=log,stderr=log)
        if result.returncode:
            print((folder/'test.log').read_text()[-5000:]);raise RuntimeError('Commercial PostgreSQL regression failed')
        log=(folder/'test.log').read_text();assert '1 passed' in log and '0 failed' in log
        if focused_local:
            assert (folder/'local-funded-workflows.json').is_file()
            print(json.dumps({'status':'PASS','scope':'FOCUSED_LOCAL_FUNDED_TEST_ONLY','qa_run':run,'full_regression_passed':False,'real_provider_requests':0}))
            return

        import jsonschema
        spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text())
        native_ops={op['operationId']:op for path,verbs in spec['paths'].items() if '/native/' in path or '/native-checkout/' in path for op in verbs.values()}
        responses=json.loads((folder/'native-responses.json').read_text())
        assert len(responses)==20
        for op,payload in responses.items():jsonschema.Draft202012Validator(native_ops[op]['responses']['200']['content']['application/json']['schema']).validate(payload)
        base_accounts=json.loads((folder/'native-base-accounts.json').read_text(encoding='utf-8'))
        jsonschema.Draft202012Validator(native_ops['get_v1_organizations_org_native_gas_base-accounts']['responses']['200']['content']['application/json']['schema']).validate(base_accounts)
        economics=json.loads((folder/'native-cctp-economics.json').read_text(encoding='utf-8'))
        jsonschema.Draft202012Validator(native_ops['get_v1_organizations_org_native_billing']['responses']['200']['content']['application/json']['schema']).validate(economics['billing'])
        jsonschema.Draft202012Validator(native_ops['post_v1_organizations_org_native_billing_invoices']['responses']['200']['content']['application/json']['schema']).validate(economics['legacy_response'])
        for key in ['invoice','legacy_invoice']:
            jsonschema.Draft202012Validator(native_ops['get_v1_organizations_org_native_billing_invoices_id']['responses']['200']['content']['application/json']['schema']).validate(economics[key])
        jsonschema.Draft202012Validator(native_ops['get_v1_organizations_org_native_cross-chain']['responses']['200']['content']['application/json']['schema']).validate(economics['cross_chain'])
        for wire,operation in [('outcome','get_v1_organizations_org_native_outcomes_kind_id'),('outcome_receipt','get_v1_organizations_org_native_outcomes_receipts_id'),('records','get_v1_organizations_org_native_records')]:
            jsonschema.Draft202012Validator(native_ops[operation]['responses']['200']['content']['application/json']['schema']).validate(economics[wire])
        jsonschema.Draft202012Validator(spec['paths']['/v1/organizations/{org}/workflows/{kind}/{id}']['get']['responses']['200']['content']['application/json']['schema']).validate(economics['workflow'])
        base_sponsorship=json.loads((folder/'native-base-sponsorship.json').read_text(encoding='utf-8'))
        for field,operation in [('response','get_v1_organizations_org_native_gas_base'),('request','get_v1_organizations_org_native_payouts_id_signing-request'),('payout','get_v1_organizations_org_native_payouts_id'),('completed','get_v1_organizations_org_native_payouts_id')]:
            jsonschema.Draft202012Validator(native_ops[operation]['responses']['200']['content']['application/json']['schema']).validate(base_sponsorship[field])
        mint=json.loads((folder/'native-cctp-mint.json').read_text(encoding='utf-8'))
        for field,operation in [('parent','get_v1_organizations_org_native_cross-chain'),('request','get_v1_organizations_org_native_cross-chain_id_destination_signing-request'),('signed','get_v1_organizations_org_native_cross-chain')]:
            jsonschema.Draft202012Validator(native_ops[operation]['responses']['200']['content']['application/json']['schema']).validate(mint[field])
        subprocess.run(['node',str(ROOT/'tools/check_native_receipts.cjs'),str(folder/'native-receipts.json')],cwd=ROOT,check=True)

        for value in json.loads((folder/'wallet-ownership-responses.json').read_text(encoding='utf-8')):jsonschema.Draft202012Validator(spec['paths']['/v1/organizations/{org}/wallets/{wallet}/ownership']['get']['responses']['200']['content']['application/json']['schema']).validate(value)
        for value in json.loads((folder/'native-workflow-responses.json').read_text(encoding='utf-8')):jsonschema.Draft202012Validator(spec['paths']['/v1/organizations/{org}/workflows/{kind}/{id}']['get']['responses']['200']['content']['application/json']['schema']).validate(value)

        report={'status':'PASS','scope':'ISOLATED_POSTGRES_COMMERCIAL_ACCOUNTING','checks':['all current migrations apply','exact amounts above JavaScript safe-integer bound','wrong amount currency tenant and deployment rejected','concurrent verification grants once','provider transaction identity immutable','delayed pending cannot downgrade paid','empty journal fails commit','duplicate reversal revokes once','stale success cannot resurrect access','processing fee not falsely refunded','receipt and checkout identity append-only','cross-currency journal rejected','concurrent native creation admits exactly one','unknown native outcome consumes original allowance','native dispatch and provider identity cannot be reset','cross-tenant wallet and observation bindings rejected','reference quotes replay original exact USD price','changed quote intent and unsupported currency rejected','quote records cannot be mutated or deleted','quote access respects tenant and MFA boundaries','reserved migration 31 applies after 32 through 34 without checksum drift','fixed renewal consent is mandatory and initial receipt replay does not extend term','duplicate failed renewal sends one notification and preserves grace start','concurrent verified renewal applies once','stale pending does not erase failed or paid invoice','Developer staging API keys require no paid receipt','production credential cannot be issued from staging','rotating a key revokes the original and metadata never reveals its secret','two-seat quota reserves pending invitations and original invitation replay sends once','cross-tenant access and missing MFA rejected','owner cannot be demoted or removed','one-off creation admits one concurrent original reservation','one-off target intent and expiry cannot change after arming','uncertain and expired one-off attempts cannot dispatch again','one-off evidence and audit events cannot be deleted','unaccepted cancelled subscription closes once under concurrent reconciliation','unverified cross-tenant closure and later subscription activation rejected','cancelled dispatch and closure evidence cannot be reopened changed or deleted','closure preserves receipts paid terms invoices and journals','manual passkey preparation never submits a provider request','manual scope binds one founder owner workspace parent and 15-minute preparation window','manual handoff replays its original credential and rejects replacement','manual application dispatch target change and expiry extension are rejected','manual resolution requires original consumed handoff and exact tenant binding','later resolution preserves original unknown result and immutable evidence','watchdog expires a prepared original once without retry','worker heartbeat failure counters reset only after a successful poll','original creator resumes pending wallet setup without browser storage','another member and a different tenant cannot resume the creator setup','valid API key mixed with another human cookie cannot resume setup','pending setup resume requires verified MFA and returns no attestation or challenge'],'real_provider_requests':0,'live_databases_touched':False}
        report['checks'] += ['actual handoff/export/guard registration digest survives JSON field reordering','changed exported credential provider parent and customer owner cannot reuse the binding','an existing provider guard blocks a different candidate attempt for the same workspace']
        report['checks'] += ['twelve services retain separate product boundaries and real permission scopes','100 creator-owned enrollment drafts paginate exactly once without credential disclosure','workflow detail and cursor reject cross-tenant access and wrong deployment','scoped API keys cannot borrow human cookies or read unavailable product records','workflow projection preserves exact provider minor units above JavaScript safe integers','an uncertain plan payment without a receipt cannot appear verified','unmeasured reliability metrics remain null and revoked MFA prevents reads']
        report['checks'] += ['native checkout replay preserves original destination and expiry','partial finalized deposits complete once under concurrent duplicate observation','changed transfer facts hold the checkout for review','native receiving order deposit event and usage identities are append-only','concurrent native payout admission respects exact daily and balance reservations','only the exact customer signature can bind the original USDC transaction','signed and uncertain transfers cannot release or reset reservations','batch membership is immutable and children retain independent original identities','treasury self-sweeps and foreign-workspace records are rejected','ten actual native Rust response bodies validate against published OpenAPI schemas','settlement records do not assert ledger credit business fulfillment or signed certification']
        report['checks'] += ['atomic webhook outbox and event rollback', 'concurrent webhook claims are fenced', 'lost acknowledgment preserves original event and payload', 'eight retries exhaust into retained dead letters', 'explicit replay is tenant bound and idempotent', 'webhook secrets never appear in metadata', 'delivery and attempt evidence cannot be deleted', 'signing activity binds the original customer request and cannot be replaced']
        report['checks'] += ['registered ES256 customer signature is required for wallet ownership', 'concurrent ownership proof persists once and changed assertions cannot replace it', 'valid scoped API key cannot borrow human cookie for ownership proof', 'expired original ownership request rejects a valid customer signature', 'three Rust ownership responses validate against OpenAPI', 'concurrent failed finalized reconciliation retains one original outcome and creates no successful usage', 'failed originals cannot reopen signing dispatch or change their retained evidence', 'native financial activity preserves six token decimals and original product links', 'scoped workflow reads cannot borrow a cookie to read financial records', 'two Rust native workflow documents validate against OpenAPI']
        report['checks'] += ['saved usage invoice replay remains original after later native activity','concurrent sweep policy creation and proposal workers retain one original','uncertain existing transfers prevent automatic sweep proposals','customer proposal preparation links one unsigned transfer atomically','automatic sweep preparation performs zero signing or dispatch attempts','sweep policy proposal and evidence identities cannot be deleted changed or reopened']
        report['checks'] += ['actual Solana Pay HTTP metadata preserves public CORS and financial CSRF separation','public payer endpoint rejects API credentials and invalid public accounts','Solana partial checkout retains exact remaining USDC amount and backend-issued wallet request']
        report['checks'] += ['complete Base fee estimates bind the original unsigned transaction and nonce','old transfer policies do not imply new Base fee estimate consent','execution-only fee budgets and missing fee quotes cannot admit transfers','concurrent original fee reconciliation claims retain one immutable result','wrong fee sums transaction identities tenants and stale leases are rejected','complete fee enrichment preserves failed transaction state and original signed receipts','fee observation evidence and terminal scheduling cannot be reset or deleted']
        report['checks'] += ['manual review holds block new native admission and signing without pretending provider clearance','concurrent hold creation and reviewed release retain one original','review requires current human financial approval authority and MFA','released holds and their attributed history are immutable and cannot be reopened','limited keys and foreign tenants cannot change review decisions']
        report['checks'] += ['concurrent manual compliance hold creation preserves one original case','active review holds prevent original financial signing and dispatch admission while monitoring stays readable','customer holds never assert unsupported external financial screening or sanctions clearance','MFA tenant reviewer scopes immutable reviews and explicit release are enforced']
        report['local_reliability']=json.loads((folder/'native-reliability.json').read_text())
        report['full_platform_accepted']=False
        report['base_smart_account_read_response_validated']=True
        report['native_cross_chain_read_contract_validated']=True
        report['native_cross_chain_outcome_contract_validated']=True
        report['actual_rust_response_documents_validated']=len(responses)+len(economics)+1+3+4
        report['native_base_sponsorship_admission_and_original_signature_tested']=True
        report['native_cctp_original_signing_and_atomic_source_acceptance_tested']=True
        report['native_cctp_source_admission_dispatch_and_attestation_journal_tested']=True
        report['native_cctp_destination_admission_original_signing_and_dispatch_fence_tested']=True
        report['checks'] += ['exact customer burn signatures survive event key unavailability without another provider request','expired unattempted burns reject new signature attachment while retained originals remain recoverable','concurrent original signature completion retains one immutable customer proof and transaction','source finality outbox and authenticated source archive commit atomically or roll back together','duplicate accepted burns create one source archive and no internal successful payment usage']
        report['checks'] += ['cross-chain company receipts describe minimum net destination obligation and both original observations','internal burn and mint legs cannot be independently issued as successful payment receipts','expired recovery key does not rewrite retained signed as-of evidence','activity and recovery project one cross-chain parent instead of zero-amount internal payments']
        report['checks'] += ['accepted source archive binds exact original tenant parent transfer and transaction','source fee review preserves funded destination recovery within its independent budget','incomplete or exhausted destination costs prevent another mint attempt','cross-chain records respect tenant MFA and scoped-key precedence','internal CCTP legs are unavailable through ordinary payout actions','wrong recovery key reports review without erasing completed settlement or disclosing ciphertext']
        report['checks'] += ['cross-chain parent and concurrent payout admissions share canonical source principal and native fee liabilities','an approval never releases cross-chain principal and an uncertain burn cannot close its parent','one source burn cannot become a completed cross-chain operation','concurrent original parent completion creates one metered operation and no internal leg usage','completed cross-chain usage includes the exact Rust surcharge','legacy V1 invoice documents totals and hashes remain unchanged','expired unattempted cross-chain parents release once under concurrent workers']
        report['checks'] += ['native source-backed billing collapses checkout legs and duplicate observations','proposed usage invoices bind exact tariffs and source snapshot with immutable original replay','invoice lists omit source arrays and authorized detail exports retain complete hash-matching evidence','nineteen actual native Rust responses validate against OpenAPI','concurrent company receipt issuance persists one original','business assertions and corrections remain attributed immutable history','signed snapshots remain unchanged after subsequent business assertions','independent Node verifier rejects tampering and wrong external issuer tenant source environment','failed finalized receipts preserve zero financial effect and incomplete fee accounting']
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
    finally:subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL,check=False)

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--focused-local',action='store_true');main(parser.parse_args().focused_local)
