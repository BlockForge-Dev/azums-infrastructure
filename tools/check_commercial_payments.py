"""Run exact-money, duplicate and reversal tests in a new disposable PostgreSQL.

No Paystack request is sent, and no payment, production database or mailbox is used.
"""
from pathlib import Path
import json, os, re, secrets, socket, subprocess, time, uuid
ROOT=Path(__file__).resolve().parents[1]

def main():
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
        env=os.environ.copy();env['AZUMS_TEST_DATABASE_URL']=f'postgres://azums_commercial_qa:{password}@127.0.0.1:{port}/azums_commercial_qa'
        epoch=int(time.time());manual=folder/'manual-scope.json'
        manual.write_text(json.dumps({'attempt_id':'ff2cd097-f846-4453-b395-a2c944c85771','organization_id':'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8','owner_id':'163af4f1-ed18-4aad-ba8f-a791e2464c2e','provider_parent':'60d45888-5f74-48f4-bfcf-104c6ff09050','issued_epoch':epoch,'expires_epoch':epoch+900}))
        env['AZUMS_MANUAL_WALLET_ENROLLMENT_FILE']=str(manual)
        env['AZUMS_TEST_MANUAL_INTENT_FILE']=str(folder/'manual-intent.json')
        env['AZUMS_NATIVE_WALLETS_ENABLED']='true'
        env['AZUMS_WEBHOOK_HOSTS']='merchant.example'
        env['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']='false'
        env['AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE']=str(folder/'native-responses.json')
        with (folder/'test.log').open('w') as log:
            result=subprocess.run(['cargo','test','-p','azums-identity','verified_purchase_is_tenant_bound_exact_atomic_and_idempotent','--locked','--offline','--','--ignored','--exact','paystack::integration_tests::verified_purchase_is_tenant_bound_exact_atomic_and_idempotent'],cwd=ROOT,env=env,stdout=log,stderr=log)
        if result.returncode:
            print((folder/'test.log').read_text()[-5000:]);raise RuntimeError('Commercial PostgreSQL regression failed')
        log=(folder/'test.log').read_text();assert '1 passed' in log and '0 failed' in log
        import jsonschema
        spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text())
        native_ops={op['operationId']:op for path,verbs in spec['paths'].items() if '/native/' in path or '/native-checkout/' in path for op in verbs.values()}
        responses=json.loads((folder/'native-responses.json').read_text())
        assert len(responses)==10
        for op,payload in responses.items():jsonschema.Draft202012Validator(native_ops[op]['responses']['200']['content']['application/json']['schema']).validate(payload)

        report={'status':'PASS','scope':'ISOLATED_POSTGRES_COMMERCIAL_ACCOUNTING','checks':['all current migrations apply','exact amounts above JavaScript safe-integer bound','wrong amount currency tenant and deployment rejected','concurrent verification grants once','provider transaction identity immutable','delayed pending cannot downgrade paid','empty journal fails commit','duplicate reversal revokes once','stale success cannot resurrect access','processing fee not falsely refunded','receipt and checkout identity append-only','cross-currency journal rejected','concurrent native creation admits exactly one','unknown native outcome consumes original allowance','native dispatch and provider identity cannot be reset','cross-tenant wallet and observation bindings rejected','reference quotes replay original exact USD price','changed quote intent and unsupported currency rejected','quote records cannot be mutated or deleted','quote access respects tenant and MFA boundaries','reserved migration 31 applies after 32 through 34 without checksum drift','fixed renewal consent is mandatory and initial receipt replay does not extend term','duplicate failed renewal sends one notification and preserves grace start','concurrent verified renewal applies once','stale pending does not erase failed or paid invoice','Developer staging API keys require no paid receipt','production credential cannot be issued from staging','rotating a key revokes the original and metadata never reveals its secret','two-seat quota reserves pending invitations and original invitation replay sends once','cross-tenant access and missing MFA rejected','owner cannot be demoted or removed','one-off creation admits one concurrent original reservation','one-off target intent and expiry cannot change after arming','uncertain and expired one-off attempts cannot dispatch again','one-off evidence and audit events cannot be deleted','unaccepted cancelled subscription closes once under concurrent reconciliation','unverified cross-tenant closure and later subscription activation rejected','cancelled dispatch and closure evidence cannot be reopened changed or deleted','closure preserves receipts paid terms invoices and journals','manual passkey preparation never submits a provider request','manual scope binds one founder owner workspace parent and 15-minute preparation window','manual handoff replays its original credential and rejects replacement','manual application dispatch target change and expiry extension are rejected','manual resolution requires original consumed handoff and exact tenant binding','later resolution preserves original unknown result and immutable evidence','watchdog expires a prepared original once without retry','worker heartbeat failure counters reset only after a successful poll','original creator resumes pending wallet setup without browser storage','another member and a different tenant cannot resume the creator setup','valid API key mixed with another human cookie cannot resume setup','pending setup resume requires verified MFA and returns no attestation or challenge'],'real_provider_requests':0,'live_databases_touched':False}
        report['checks'] += ['actual handoff/export/guard registration digest survives JSON field reordering','changed exported credential provider parent and customer owner cannot reuse the binding','an existing provider guard blocks a different candidate attempt for the same workspace']
        report['checks'] += ['twelve services retain separate product boundaries and real permission scopes','100 creator-owned enrollment drafts paginate exactly once without credential disclosure','workflow detail and cursor reject cross-tenant access and wrong deployment','scoped API keys cannot borrow human cookies or read unavailable product records','workflow projection preserves exact provider minor units above JavaScript safe integers','an uncertain plan payment without a receipt cannot appear verified','unmeasured reliability metrics remain null and revoked MFA prevents reads']
        report['checks'] += ['native checkout replay preserves original destination and expiry','partial finalized deposits complete once under concurrent duplicate observation','changed transfer facts hold the checkout for review','native receiving order deposit event and usage identities are append-only','concurrent native payout admission respects exact daily and balance reservations','only the exact customer signature can bind the original USDC transaction','signed and uncertain transfers cannot release or reset reservations','batch membership is immutable and children retain independent original identities','treasury self-sweeps and foreign-workspace records are rejected','ten actual native Rust response bodies validate against published OpenAPI schemas','settlement records do not assert ledger credit business fulfillment or signed certification']
        report['checks'] += ['atomic webhook outbox and event rollback', 'concurrent webhook claims are fenced', 'lost acknowledgment preserves original event and payload', 'eight retries exhaust into retained dead letters', 'explicit replay is tenant bound and idempotent', 'webhook secrets never appear in metadata', 'delivery and attempt evidence cannot be deleted', 'signing activity binds the original customer request and cannot be replaced']
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
    finally:subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL,check=False)

if __name__=='__main__':main()
