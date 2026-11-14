"""Provision browser sources without publishing local credentials."""
from pathlib import Path
import json
import check_v2_m18 as pay
from check_v2_m09 import iam,LOCAL
ROOT=Path(__file__).resolve().parents[1]
def main():
 path=ROOT/'.local/m20-fixtures.json';f=json.loads(path.read_text());a=f['owner'];c=iam.Client();c.call('/v1/auth/login',{'email':a['email'],'password':a['password']});code=a['recovery'].pop(0);path.write_text(json.dumps(f,indent=2)+'\n');c.call('/v1/auth/mfa/verify',{'recovery_code':code});c=pay.pace(c);f['browser_wallets']={n:pay.provision(c,f['organization_id'],f['bindings'][n],LOCAL) for n in ['solana-mainnet','base-mainnet']};path.write_text(json.dumps(f,indent=2)+'\n');print('PASS prepared fresh policy browser sources; credentials omitted.')
if __name__=='__main__':main()
