"""Development destination/attribution checks. No actual deposits or credits."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import json,os,time,uuid
import check_v2_m11 as signer
import check_v2_m12 as wallets
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(name,work):work();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def base(org):return '/v1/organizations/'+org+'/deposit-destinations'
def assign(client,org,wallet,asset,key=None,expected=201,extra=None):
 body={'wallet_id':wallet,'asset_id':asset['asset_id'],'asset_version':asset['version'],'model':'fixture_wallet_asset'};body.update(extra or {})
 return client.call(base(org),body,headers={'Idempotency-Key':key or 'assign_'+uuid.uuid4().hex},expected=expected)
def observation(destination,event=None,amount='1000000',status='fixture_funded'):
 return {'event_id':event or str(uuid.uuid4()),'provider_wallet_reference':destination['provider_wallet_reference'],'network_id':destination['network_id'],'asset_id':destination['asset_id'],'asset_version':destination['asset_version'],'token_identifier':destination['token_identifier'],'amount_raw':amount,'account_status':status}
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX)
 owner=signup('m13-owner');c=owner['client'];org=c.call('/v1/organizations',{'name':'M13 Attribution Sandbox'},expected=201)['organization']['id']
 outsider=signup('m13-outsider');f=outsider['client'];other=f.call('/v1/organizations',{'name':'M13 Foreign Tenant'},expected=201)['organization']['id']
 operator=signup('m13-operator');c.call('/v1/organizations/'+org+'/invitations',{'email':operator['email'],'role':'operator'},expected=201);op=operator['client'];op.call('/v1/invitations/accept',{'token':iam.mailbox(operator['email'])['token']})
 name='m13_'+uuid.uuid4().hex[:12];pub=signer.init(LOCAL,name)['public_key'];bindings={};created=[];destinations=[];events=[]
 registry=c.call('/v1/organizations/'+org+'/registry')['registry'];assets={a['asset_id']:{**a,'version':a['asset_version']} for a in registry['assets']}
 def capabilities():
  assert c.call('/v1/system')['milestone'] in ['V2 M13','V2 M14','V2 M15','V2 M16','V2 M17','V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30']
  caps=c.call(base(org)+'/capabilities');assert caps['supported_models']==['fixture_wallet_asset'] and caps['receiving_address'] is None and caps['rent_lamports'] is None
  assert not any(caps[k] for k in ['address_derivation','token_accounts_created','live_deposits_enabled','key_control_certified','ledger_credits'])
  for network in ['solana-mainnet','base-mainnet']:bindings[network]=wallets.connect(c,org,pub,name,network=network)
 check('capabilities expose fixture-only destinations with no derivation, address, token account, rent quote, credit or live mode',capabilities)
 def hundred_wallets():
  for i in range(100):
   network='solana-mainnet' if i<70 else 'base-mainnet';asset='USDC_SOL' if i<70 and i%2==0 else 'USDT_SOL' if i<70 else 'USDC_BASE'
   id=wallets.create(c,org,bindings[network],customer=f'attribution_{i:03}')['wallet_id'];created.append({'id':id,'customer':f'attribution_{i:03}','asset':asset})
  deadline=time.monotonic()+75
  while time.monotonic()<deadline:
   records=c.call('/v1/organizations/'+org+'/wallets')['wallets']
   if len(records)==100 and all(v['state']=='provisioned_fixture' for v in records):break
   time.sleep(.7)
  assert len(records)==100 and all(v['state']=='provisioned_fixture' for v in records)
 check('100 independently mapped fixture wallets provision through M12 before destination assignment',hundred_wallets)
 first_key='assign_'+uuid.uuid4().hex
 def hundred_destinations():
  for i,w in enumerate(created):assign(c,org,w['id'],assets[w['asset']],key=first_key if i==0 else None)
  destinations[:]=c.call(base(org))['destinations'];assert len(destinations)==100 and len({v['id'] for v in destinations})==100
  lookup={v['wallet_id']:v for v in destinations}
  for w in created:
   d=lookup[w['id']];assert d['customer_reference']==w['customer'] and d['asset_id']==w['asset'] and d['receiving_address'] is None and not d['live_deposits_enabled'] and not d['token_accounts_created'] and d['rent_lamports'] is None
 check('100 immutable wallet/token assignments preserve exact customer and three-asset identity without fake receiving addresses',hundred_destinations)
 def hundred_deposits():
  def record(d):
   body=observation(d,amount='9007199254740993');value=op.call(base(org)+'/observations',body,expected=201)
   assert value['customer_reference']==d['customer_reference'] and value['destination_id']==d['id'] and value['status']=='attributed_fixture' and not value['credited'];return (body,value)
  with ThreadPoolExecutor(max_workers=8) as pool:events.extend(pool.map(record,destinations))
  rows=op.call(base(org)+'/observations')['observations'];assert len(rows)==100 and len({r['event_id'] for r in rows})==100
  assert all(r['amount_raw']=='9007199254740993' and not r['credited'] and r['source_mode']=='synthetic_fixture' for r in rows)
 check('100 synthetic deposits map to correct customers across Solana USDC/USDT and Base USDC with exact above-JavaScript-safe raw units',hundred_deposits)
 def idempotency():
  body,value=events[0]
  with ThreadPoolExecutor(max_workers=8) as pool:again=list(pool.map(lambda _:op.call(base(org)+'/observations',body),range(20)))
  assert all(r['observation_id']==value['observation_id'] and r['replayed'] for r in again)
  changed={**body,'amount_raw':'9007199254740994'};op.call(base(org)+'/observations',changed,expected=409)
  changed={**body,'provider_wallet_reference':destinations[1]['provider_wallet_reference']};op.call(base(org)+'/observations',changed,expected=409)
  first=created[0];again=assign(c,org,first['id'],assets[first['asset']],key=first_key,expected=200);assert again['replayed']
  assign(c,org,first['id'],assets[first['asset']],expected=409)
  assign(c,org,created[1]['id'],assets[created[1]['asset']],key=first_key,expected=409)
  assign(c,org,first['id'],assets[first['asset']],extra={'customer_reference':'reassigned'},expected=400)
 check('concurrent duplicate events retain one attribution; changed event/key reuse and wallet/customer reassignment fail',idempotency)
 def identity_and_models():
  d=next(d for d in destinations if d['network_id']=='solana-mainnet');body=observation(d)
  for field,value in [('network_id','base-mainnet'),('asset_version','unknown'),('token_identifier','spoofed_mint'),('amount_raw','0'),('amount_raw','1.1'),('amount_raw',1),('account_status','confirmed_on_chain'),('private_key','rejected'),('transaction_signature','not_chain_evidence')]:op.call(base(org)+'/observations',{**body,field:value},expected=400)
  op.call(base(org)+'/observations',{**body,'provider_wallet_reference':'fixture_provisioned_'+uuid.uuid4().hex},expected=404)
  for model in ['hd','solana_ata','base_eoa','smart_account','raw_address']:assign(c,org,created[0]['id'],assets[created[0]['asset']],extra={'model':model},expected=400)
  assign(c,org,created[0]['id'],assets['USDC_BASE'],expected=400)
  assign(c,org,created[0]['id'],assets[created[0]['asset']],extra={'receiving_address':'0x123'},expected=400)
 check('unsupported address/ATA derivation, raw addresses, chain/signature claims, spoofed mint/version, wrong network and malformed amounts are rejected',identity_and_models)
 def accounts():
  d=next(d for d in destinations if d['network_id']=='solana-mainnet')
  for account,status in [('fixture_unfunded','blocked_fixture_unfunded'),('fixture_rent_required','blocked_fixture_rent_required')]:
   value=op.call(base(org)+'/observations',observation(d,status=account),expected=201);assert value['status']==status and value['rent_lamports'] is None and not value['credited']
  d=next(d for d in destinations if d['network_id']=='base-mainnet');op.call(base(org)+'/observations',observation(d,status='fixture_rent_required'),expected=400)
 check('unfunded and Solana rent-required fixtures stay blocked with unknown rent; Base cannot claim Solana account rent',accounts)
 def isolation():
  d=destinations[0];v=events[0][1]
  f.call(base(other)+'/'+d['id'],expected=404);f.call(base(other)+'/observations/'+v['observation_id'],expected=404)
  assign(f,other,d['wallet_id'],assets[d['asset_id']],expected=404);f.call(base(other)+'/observations',observation(d),expected=404)
  c.call(base(other),expected=404);assert not f.call(base(other))['destinations'] and not f.call(base(other)+'/observations')['observations']
 check('actual wallet, destination and observation IDs cannot be read, assigned or attributed under a foreign tenant',isolation)
 roles={'owner':owner,'operator':operator}
 def access():
  for role in ['admin','developer','finance','approver','auditor']:
   account=signup('m13-'+role);roles[role]=account;c.call('/v1/organizations/'+org+'/invitations',{'email':account['email'],'role':role},expected=201);account['client'].call('/v1/invitations/accept',{'token':iam.mailbox(account['email'])['token']})
  for role,account in roles.items():
   reader=account['client'];reader.call(base(org));reader.call(base(org)+'/observations');reader.call(base(org)+'/capabilities')
   reader.call(base(org),{},expected=400 if role in ['owner','admin','developer','operator'] else 403)
  read=iam.Client(iam.key(c,org,['organization:read','destinations:read'])['secret']);read.call(base(org));read.call(base(org)+'/observations',observation(destinations[0]),expected=403)
  key=iam.key(c,org,['organization:read','destinations:read','destinations:write']);writer=iam.Client(key['secret']);writer.call(base(org)+'/observations',observation(destinations[0]),expected=201)
  c.call('/v1/organizations/'+org+'/keys/'+key['id'],{},method='DELETE');writer.call(base(org),expected=401)
 check('all seven roles enforce destination permissions; explicit key scopes and immediate revocation apply to attribution',access)
 def retention():
  d=uuid.UUID(destinations[0]['id']);v=uuid.UUID(events[0][1]['observation_id'])
  for statement in [f"UPDATE fixture_deposit_destinations SET customer_reference='reused' WHERE id='{d}'",f"DELETE FROM fixture_deposit_destinations WHERE id='{d}'",f"UPDATE fixture_deposit_observations SET amount_raw='2' WHERE id='{v}'",f"DELETE FROM fixture_deposit_observations WHERE id='{v}'"]:assert sql(statement,ok=False)!=0
  binding=bindings['solana-mainnet']['binding_id'];current=c.call(signer.endpoint(org)+'/bindings/'+binding)['bindings'][0];c.call(signer.endpoint(org)+'/bindings/'+binding+'/disable',{'expected_revision':current['revision']})
  d=next(d for d in destinations if d['network_id']=='solana-mainnet');row=c.call(base(org)+'/'+d['id'])['destinations'][0];assert not row['fixture_binding_current'] and not row['live_deposits_enabled']
  # Historical incoming attribution remains tied to its original customer.
  value=op.call(base(org)+'/observations',observation(d),expected=201);assert value['customer_reference']==d['customer_reference'] and not value['credited']
 check('destination/event evidence cannot be edited or deleted; binding disable preserves historical customer attribution without live authority',retention)
 sandbox={}
 def environment():
  account=signup('m13-sandbox',SANDBOX);s=account['client'];o=s.call('/v1/organizations',{'name':'M13 Separate Sandbox'},expected=201)['organization']['id'];customer='m13_'+uuid.uuid4().hex[:12];key=signer.init(SANDBOX,customer)['public_key'];b=wallets.connect(s,o,key,customer,SANDBOX,network='base-mainnet');id=wallets.create(s,o,b)['wallet_id'];wallets.wait(s,o,id)
  assign(s,o,id,assets['USDC_BASE']);d=s.call(base(o))['destinations'][0];value=s.call(base(o)+'/observations',observation(d),expected=201);assert not value['credited']
  c.call(base(org)+'/'+d['id'],expected=404);s.call(base(o)+'/'+destinations[0]['id'],expected=404)
  sandbox.update(account,organization_id=o)
 check('separate sandbox completes Base mapping and attribution while isolating actual destination/event records from local',environment)
 # The API cohort above approaches the normal per-user minute budget. Browser
 # journeys create their own tenants; give them a separate normal MFA identity
 # rather than inheriting that cohort's request history or resetting quotas.
 browser_owner=signup('m13-browser-owner')
 browser_owner['client'].call('/v1/organizations',{'name':'M13 Browser Initial Workspace'},expected=201)
 def no_money_or_secrets():
  c.call('/v1/organizations/'+org+'/production/activate',{},expected=403);assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','signer-fixture',capture=True).stdout.decode()
   assert all(secret not in logs for secret in iam.SECRETS if secret),'credential leaked (values omitted)'
  assert any(e['action']=='destination.fixture_observation' for e in c.call('/v1/organizations/'+org+'/audit')['events'])
 check('fixture attribution never enables production or credits funds; audit attribution and credential-free logs remain intact',no_money_or_secrets)
 def private(account):return {k:account[k] for k in ['email','password','seed','recovery','user_id']}
 (ROOT/'.local/m13-fixtures.json').write_text(json.dumps({'owner':private(owner),'browser_owner':private(browser_owner),'auditor':private(roles['auditor']),'operator':private(operator),'organization_id':org,'other_organization_id':other,'customer':name,'customer_public_key':pub,'sandbox':{**private(sandbox),'organization_id':sandbox['organization_id']}},indent=2))
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m13')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M13','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'fixture_customer_deposits':100,'source_mode':'synthetic_fixture','actual_receiving_addresses':0,'token_accounts_created':0,'rent_verification':False,'actual_deposits_verified':0,'financial_credits':0,'live_deposits_enabled':False},indent=2)+'\n')
 (out/'attribution-samples.json').write_text(json.dumps({'source_mode':'synthetic_fixture','live_deposits_enabled':False,'samples':[{'destination':d,'input':e[0],'attribution':e[1]} for d,e in zip(destinations[:3],events[:3])]},indent=2)+'\n')
 print(f'M13: {len(CHECKS)} fixture groups PASS; real deposit destinations/ATA/rent/provider acceptance remain open.',flush=True)
if __name__=='__main__':main()
