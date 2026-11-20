"""Run native observer scheduling tests in a new disposable PostgreSQL.

No Paystack request is sent, and no payment, production database or mailbox is used.
"""
from pathlib import Path
import json, os, re, secrets, socket, subprocess, time, uuid
ROOT=Path(__file__).resolve().parents[1]

def main():
    run=uuid.uuid4().hex[:12]
    folder=ROOT/'.local/native-observer-qa'/run
    folder.mkdir(parents=True)
    if os.name=='nt':
        owner=subprocess.check_output(['whoami'],text=True).strip()
        subprocess.run(['icacls',str(folder),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,stdout=subprocess.DEVNULL)
    password=secrets.token_hex(32)
    (folder/'password').write_text(password)
    with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
    image=re.findall(r'^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$',(ROOT/'compose.yaml').read_text(),re.MULTILINE)
    assert len(image)==1
    container='azums-native-observer-qa-'+run
    subprocess.run(['docker','run','-d','--name',container,'--label','azums.test=native-observer','-p',f'127.0.0.1:{port}:5432','-e','POSTGRES_USER=azums_native_observer_qa','-e','POSTGRES_DB=azums_native_observer_qa','-e','POSTGRES_PASSWORD_FILE=/run/secrets/password','--mount',f'type=bind,source={folder/"password"},target=/run/secrets/password,readonly',image[0]],check=True,stdout=subprocess.DEVNULL)
    try:
        for _ in range(100):
            result=subprocess.run(['docker','exec',container,'pg_isready','-h','127.0.0.1','-U','azums_native_observer_qa','-d','azums_native_observer_qa'],capture_output=True)
            if result.returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('Isolated PostgreSQL did not start')
        env=os.environ.copy();env['AZUMS_TEST_DATABASE_URL']=f'postgres://azums_native_observer_qa:{password}@127.0.0.1:{port}/azums_native_observer_qa'
        with (folder/'test.log').open('w') as log:
            result=subprocess.run(['cargo','test','-p','azums-identity','durable_polling_isolates_failures_and_fences_expired_workers','--locked','--offline','--','--ignored','--exact','native_observer::tests::durable_polling_isolates_failures_and_fences_expired_workers'],cwd=ROOT,env=env,stdout=log,stderr=log)
        if result.returncode:
            print((folder/'test.log').read_text()[-5000:]);raise RuntimeError('Native observer PostgreSQL regression failed')
        log=(folder/'test.log').read_text();assert '1 passed' in log and '0 failed' in log
        report={'status':'PASS','scope':'ISOLATED_POSTGRES_NATIVE_OBSERVER','checks':['all migrations apply to a fresh isolated PostgreSQL','new wallets receive durable poll metadata','concurrent workers claim different accounts','a failed provider read backs off while peers remain eligible','active leases exclude duplicate claims','expired leases can be reclaimed','expired workers cannot append observations','completion replay cannot duplicate evidence','changed customer control quarantines the wallet','quarantined wallets are excluded from polling','poll metadata cannot cross tenants'],'real_provider_requests':0,'live_databases_touched':False}
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
    finally:subprocess.run(['docker','stop',container],stdout=subprocess.DEVNULL,check=False)

if __name__=='__main__':main()
