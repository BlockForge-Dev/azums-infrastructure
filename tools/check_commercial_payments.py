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
        with (folder/'test.log').open('w') as log:
            result=subprocess.run(['cargo','test','-p','azums-identity','verified_purchase_is_tenant_bound_exact_atomic_and_idempotent','--locked','--offline','--','--ignored','--exact','paystack::integration_tests::verified_purchase_is_tenant_bound_exact_atomic_and_idempotent'],cwd=ROOT,env=env,stdout=log,stderr=log)
        if result.returncode:
            print((folder/'test.log').read_text()[-5000:]);raise RuntimeError('Commercial PostgreSQL regression failed')
        log=(folder/'test.log').read_text();assert '1 passed' in log and '0 failed' in log
        report={'status':'PASS','scope':'ISOLATED_POSTGRES_COMMERCIAL_ACCOUNTING','checks':['all current migrations apply','exact amounts above JavaScript safe-integer bound','wrong amount currency tenant and deployment rejected','concurrent verification grants once','provider transaction identity immutable','delayed pending cannot downgrade paid','empty journal fails commit','duplicate reversal revokes once','stale success cannot resurrect access','processing fee not falsely refunded','receipt and checkout identity append-only','cross-currency journal rejected','concurrent native creation admits exactly one','unknown native outcome consumes original allowance','native dispatch and provider identity cannot be reset','cross-tenant wallet and observation bindings rejected','reference quotes replay original exact USD price','changed quote intent and unsupported currency rejected','quote records cannot be mutated or deleted','quote access respects tenant and MFA boundaries','reserved migration 31 applies after 32 through 34 without checksum drift','fixed renewal consent is mandatory and initial receipt replay does not extend term','duplicate failed renewal sends one notification and preserves grace start','concurrent verified renewal applies once','stale pending does not erase failed or paid invoice','Developer staging API keys require no paid receipt','production credential cannot be issued from staging','rotating a key revokes the original and metadata never reveals its secret','two-seat quota reserves pending invitations and original invitation replay sends once','cross-tenant access and missing MFA rejected','owner cannot be demoted or removed','one-off creation admits one concurrent original reservation','one-off target intent and expiry cannot change after arming','uncertain and expired one-off attempts cannot dispatch again','one-off evidence and audit events cannot be deleted','unaccepted cancelled subscription closes once under concurrent reconciliation','unverified cross-tenant closure and later subscription activation rejected','cancelled dispatch and closure evidence cannot be reopened changed or deleted','closure preserves receipts paid terms invoices and journals'],'real_provider_requests':0,'live_databases_touched':False}
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
    finally:subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL,check=False)

if __name__=='__main__':main()
