"""Provision fresh fixture-only collection claims for repeatable browser QA."""
from pathlib import Path
import hashlib,json,uuid
import check_v2_m17 as checkout
from check_v2_m09 import iam
ROOT=Path(__file__).resolve().parents[1];path=ROOT/'.local/m17-fixtures.json';fixture=json.loads(path.read_text());account=fixture['owner'];c=checkout.pace(iam.Client());c.call('/v1/auth/login',{'email':account['email'],'password':account['password']});code=account['recovery'].pop(0);path.write_text(json.dumps(fixture,indent=2)+'\n');c.call('/v1/auth/mfa/verify',{'recovery_code':code});o=fixture['organization_id'];r=checkout.root(o);assets={a['asset_id']:{**a,'version':a['asset_version']} for a in c.call(r+'/registry')['registry']['assets']};prepared={}
for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
 label='browser_'+asset+'_'+uuid.uuid4().hex[:10];network='base-mainnet' if asset=='USDC_BASE' else 'solana-mainnet';kind='base_fixture' if asset=='USDC_BASE' else 'solana_fixture';public_account='0x'+hashlib.sha256(label.encode()).hexdigest()[:40] if asset=='USDC_BASE' else checkout.public_id(label)
 w=checkout.wallets.create(c,o,fixture['bindings'][network],customer='browser_private_'+uuid.uuid4().hex[:12])['wallet_id'];checkout.wallets.wait(c,o,w);d=checkout.destinations.assign(c,o,w,assets[asset])['destination_id'];pack=checkout.base.PACK if asset=='USDC_BASE' else checkout.sol.PACK
 stream=c.call(r+('/base-indexer' if asset=='USDC_BASE' else '/solana-indexer')+'/streams',{'name':label,'anchor_hash':pack['anchor_hash'],('anchor_block' if asset=='USDC_BASE' else 'anchor_slot'):100,('watch_addresses' if asset=='USDC_BASE' else 'watch_token_accounts'):[public_account]},expected=201)['stream_id'];collection=checkout.collections.register(c,o,d,kind,stream,public_account)['collection_id'];case={'label':label,'asset':asset,'raw':'1000000','kind':kind,'account':public_account,'stream':stream,'collection_id':collection,'destination_id':d,'token_identifier':assets[asset]['token_identifier']};case['page']=checkout.page(case);case['promotions']=checkout.promotions(case['page'],kind)
 if asset=='USDC_SOL':
  case['second_page']=checkout.page(case,number=102,parent=case['page']['blocks'][0]['primary']['block']['result']['blockhash'],revision=2);case['second_promotions']=checkout.promotions(case['second_page'],kind)
 prepared[asset]=case
fixture['fresh_cases']=prepared;path.write_text(json.dumps(fixture,indent=2)+'\n');print('PASS fresh three-asset browser collections prepared; no real address, wallet signing or credential values printed.')
