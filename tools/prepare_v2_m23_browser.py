"""Isolated manual treasury console fixtures; credentials stay ignored."""
from pathlib import Path
import json
import check_v2_m23 as sweep
from check_v2_m09 import iam
ROOT=Path(__file__).resolve().parents[1]
def main():
 path=ROOT/'.local/m23-fixtures.json';f=json.loads(path.read_text());sf=sweep.setup('m23-browser');sweep.index(sf);sweep.index(sf,True);c=sf['client'];o=sf['org']
 c.call(sweep.pay.root(o)+'/invitations',{'email':f['auditor']['email'],'role':'auditor'},expected=201)
 auditor=iam.Client();auditor.call('/v1/auth/login',{'email':f['auditor']['email'],'password':f['auditor']['password']});code=f['auditor']['recovery'].pop(0);path.write_text(json.dumps(f,indent=2)+'\n');auditor.call('/v1/auth/mfa/verify',{'recovery_code':code});auditor.call('/v1/invitations/accept',{'token':iam.mailbox(f['auditor']['email'])['token']})
 wallet=sweep.pay.provision(c,o,sf['bindings']['solana-mainnet']);f.update(browser_owner=sweep.pay.private(sf['actor']),browser_org=o,browser_customer=sf['customer'],browser_destination=wallet,browser_source=sf['sources'][0]);path.write_text(json.dumps(f,indent=2)+'\n');print('PASS isolated treasury console fixture tenant prepared; credentials omitted.')
if __name__=='__main__':main()
