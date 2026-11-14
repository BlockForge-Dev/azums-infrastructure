"""Prepare public batch scenarios with credentials kept in ignored local state."""
from pathlib import Path
import json
from check_v2_m09 import iam,LOCAL
import check_v2_m18 as payouts
import check_v2_m19 as batches
ROOT=Path(__file__).resolve().parents[1]
def main():
 p=ROOT/'.local/m19-fixtures.json';f=json.loads(p.read_text());a=f['owner'];c=iam.Client();c.call('/v1/auth/login',{'email':a['email'],'password':a['password']});code=a['recovery'].pop(0);p.write_text(json.dumps(f,indent=2)+'\n');c.call('/v1/auth/mfa/verify',{'recovery_code':code});o=f['organization_id'];f['browser_sources']={}
 for asset,network in [('USDC_SOL','solana-mainnet'),('USDT_SOL','solana-mainnet'),('USDC_BASE','base-mainnet')]:f['browser_sources'][asset]=payouts.provision(c,o,f['bindings'][network],LOCAL)
 b=batches.create(c,o,[batches.item(f['browser_sources']['USDC_SOL'],ref='browser_expiry')])['batch'];pid=b['items'][0]['current_payout_id'];payouts.approve(c,o,payouts.payout(c,o,pid),ttl=1);payouts.wait(c,o,pid,'expired_fixture');b=batches.ready(c,o,b['id'],{'failed':1});f['browser_expiry']={'batch_id':b['id'],'item_id':b['items'][0]['id'],'payout_id':pid};p.write_text(json.dumps(f,indent=2)+'\n');print('PASS prepared three batch source wallets and one unsigned-expiry case; credentials omitted.')
if __name__=='__main__':main()
