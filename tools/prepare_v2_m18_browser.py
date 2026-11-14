"""Prepare unused source wallets; credentials never leave ignored local fixtures."""
from pathlib import Path
import json
from check_v2_m09 import iam,LOCAL
from check_v2_m18 import provision
ROOT=Path(__file__).resolve().parents[1]
def main():
 p=ROOT/'.local/m18-fixtures.json';f=json.loads(p.read_text());a=f['owner'];c=iam.Client();c.call('/v1/auth/login',{'email':a['email'],'password':a['password']});code=a['recovery'].pop(0);p.write_text(json.dumps(f,indent=2)+'\n');c.call('/v1/auth/mfa/verify',{'recovery_code':code});f['browser_wallets']={}
 for asset,network in [('USDC_SOL','solana-mainnet'),('USDT_SOL','solana-mainnet'),('USDC_BASE','base-mainnet')]:f['browser_wallets'][asset]=provision(c,f['organization_id'],f['bindings'][network],LOCAL)
 p.write_text(json.dumps(f,indent=2)+'\n');print('PASS prepared three unused fixture source wallets; credentials omitted.')
if __name__=='__main__':main()
