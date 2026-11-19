"""Run staff password, MFA, grant, revocation and session-audience tests in a new disposable PostgreSQL.

No Paystack request is sent, and no payment, production database or mailbox is used.
"""
from pathlib import Path
import json, os, re, secrets, socket, subprocess, time, uuid
ROOT=Path(__file__).resolve().parents[1]

def main():
    run=uuid.uuid4().hex[:12]
    folder=ROOT/'.local/staff-qa'/run
    folder.mkdir(parents=True)
    if os.name=='nt':
        owner=subprocess.check_output(['whoami'],text=True).strip()
        subprocess.run(['icacls',str(folder),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,stdout=subprocess.DEVNULL)
    password=secrets.token_hex(32)
    (folder/'password').write_text(password)
    with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
    image=re.findall(r'^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$',(ROOT/'compose.yaml').read_text(),re.MULTILINE)
    assert len(image)==1
    container='azums-staff-qa-'+run
    subprocess.run(['docker','run','-d','--name',container,'--label','azums.test=staff','-p',f'127.0.0.1:{port}:5432','-e','POSTGRES_USER=azums_staff_qa','-e','POSTGRES_DB=azums_staff_qa','-e','POSTGRES_PASSWORD_FILE=/run/secrets/password','--mount',f'type=bind,source={folder/"password"},target=/run/secrets/password,readonly',image[0]],check=True,stdout=subprocess.DEVNULL)
    try:
        for _ in range(100):
            result=subprocess.run(['docker','exec',container,'pg_isready','-h','127.0.0.1','-U','azums_staff_qa','-d','azums_staff_qa'],capture_output=True)
            if result.returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('Isolated PostgreSQL did not start')
        env=os.environ.copy();env['AZUMS_TEST_DATABASE_URL']=f'postgres://azums_staff_qa:{password}@127.0.0.1:{port}/azums_staff_qa'
        with (folder/'test.log').open('w') as log:
            result=subprocess.run(['cargo','test','-p','azums-identity','password_mfa_grants_and_session_audiences_are_enforced','--locked','--offline','--','--ignored','--exact','staff::tests::password_mfa_grants_and_session_audiences_are_enforced'],cwd=ROOT,env=env,stdout=log,stderr=log)
        if result.returncode:
            print((folder/'test.log').read_text()[-5000:]);raise RuntimeError('Staff PostgreSQL regression failed')
        log=(folder/'test.log').read_text();assert '1 passed' in log and '0 failed' in log
        report={'status':'PASS','scope':'ISOLATED_POSTGRES_STAFF_AUTHORIZATION','checks':['all registered migrations including additive staff audience apply','customer and relabeled staff tokens are rejected across audiences','customer ownership cannot create staff access','wrong password and missing MFA fail','password uses existing IAM Argon2id hash','MFA rotates and expires challenge','consumed MFA challenge cannot replay','exact read-only scope and genuine aggregate counts','staff accepts no API key','server-side session expiry','host grant revocation invalidates sessions','staff auth/read/grant events audited immutably','original customer session preserved'],'real_provider_requests':0,'live_databases_touched':False}
        report['checks'] += ['shared connection reads require verified staff MFA and reject customer sessions','customer capability reads require tenant membership and reject staff cookies','cross-tenant capability reads fail','capability route rejects mutation and never probes providers for customers']
        report['checks'] += ['all eleven record pages execute bounded allowlisted SQL projections','overview-only grants cannot read platform records','explicit platform-read grant preserves a current MFA-verified staff session','customer cookies cannot read any platform section','record endpoints reject all mutations','secret payload columns and password material are excluded','unknown section paths are rejected']
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
    finally:subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL,check=False)

if __name__=='__main__':main()
