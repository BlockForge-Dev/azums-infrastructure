"""Create an isolated policy/browser tenant; credentials remain ignored and unrecorded."""
from pathlib import Path
import json
import check_v2_m18 as pay
import check_v2_m20 as financial
from check_v2_m09 import iam,LOCAL
ROOT=Path(__file__).resolve().parents[1]
def main():
 path=ROOT/'.local/m22-fixtures.json';f=json.loads(path.read_text())
 def login(actor):
  c=iam.Client();c.call('/v1/auth/login',{'email':actor['email'],'password':actor['password']});code=actor['recovery'].pop(0);path.write_text(json.dumps(f,indent=2)+'\n');c.call('/v1/auth/mfa/verify',{'recovery_code':code});return pay.pace(c)
 c=login(f['owner']);o=c.call('/v1/organizations',{'name':'M22 Browser Fee Sandbox'},expected=201)['organization']['id']
 # The customer helper returns only the public protocol identity for this existing fixture customer.
 pub=pay.signer.init(LOCAL,f['customer'])['public_key'];binding=pay.wallets.connect(c,o,pub,f['customer'],network='base-mainnet');wallet=pay.provision(c,o,binding);pay.enabled(c,o);financial.control(c,o);financial.policy(c,o,[wallet],'USDC_BASE',daily_limit_raw='1000000000',max_authorizations_per_minute=1000)
 c.call(pay.root(o)+'/invitations',{'email':f['auditor']['email'],'role':'auditor'},expected=201);a=login(f['auditor']);a.call('/v1/invitations/accept',{'token':iam.mailbox(f['auditor']['email'])['token']})
 f['browser_org']=o;f['browser_wallet']=wallet;f['browser_payouts']=[pay.create(c,o,wallet,'USDC_BASE')['payout']['id'] for _ in range(3)];path.write_text(json.dumps(f,indent=2)+'\n');print('PASS prepared isolated sponsor browser tenant and three unsigned Base instructions; credentials omitted.')
if __name__=='__main__':main()
