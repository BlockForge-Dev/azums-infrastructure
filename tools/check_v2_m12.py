"""M12 simulated customer provisioning. Never creates an asset key or address."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import json,os,subprocess,time,uuid
import check_v2_m11 as signer
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(name,work):work();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def endpoint(org):return '/v1/organizations/'+org+'/wallets'
def create(client,org,binding,customer=None,scenario='success',key=None,expected=202,extra=None):
 body={'customer_reference':customer or 'customer_'+uuid.uuid4().hex[:12],'binding_id':binding['binding_id'],'network_id':binding['approval']['network_id'],'fixture_scenario':scenario};body.update(extra or {})
 return client.call(endpoint(org),body,expected=expected,headers={'Idempotency-Key':key or 'request_'+uuid.uuid4().hex})
def wallet(client,org,id):return client.call(endpoint(org)+'/'+id)['wallets'][0]
def wait(client,org,id,state='provisioned_fixture'):
 deadline=time.monotonic()+40
 while time.monotonic()<deadline:
  value=wallet(client,org,id)
  if value['state']==state:return value
  time.sleep(.4)
 raise AssertionError('wallet did not reach expected fixture state')
def connect(client,org,public,customer,env=LOCAL,network='solana-mainnet',profile='fixture_strict'):
 binding=signer.connect(client,org,public,network=network,profile=profile)
 signer.accept(client,org,signer.complete(env,customer,binding['approval']))
 return binding
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX)
 owner=signup('m12-owner');client=owner['client'];org=client.call('/v1/organizations',{'name':'M12 Customer Sandbox'},expected=201)['organization']['id']
 other=signup('m12-foreign');foreign=other['client'];other_org=foreign.call('/v1/organizations',{'name':'M12 Isolated Tenant'},expected=201)['organization']['id']
 customer='m12_'+uuid.uuid4().hex[:12];public=signer.init(LOCAL,customer)['public_key'];bindings={}
 def capabilities():
  assert client.call('/v1/system')['milestone'] in ['V2 M12','V2 M13','V2 M14','V2 M15','V2 M16','V2 M17','V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30']
  caps=client.call(endpoint(org)+'/capabilities');assert caps['mode']=='fixture_only'
  assert all(caps[k] is False for k in ['live_wallet_creation','deposit_addresses','key_control_certified','token_accounts_created'])
  for net in ['solana-mainnet','base-mainnet']:bindings[net]=connect(client,org,public,customer,network=net)
 check('Solana/Base fixture capabilities are explicit; provisioning uses independently customer-approved M11 bindings',capabilities)
 ids=[];rows=[]
 def hundred():
  def make(i):return create(client,org,bindings['solana-mainnet' if i<50 else 'base-mainnet'],customer=f'customer_{i:03}')['wallet_id']
  with ThreadPoolExecutor(max_workers=8) as pool:ids.extend(pool.map(make,range(100)))
  assert len(set(ids))==100
  deadline=time.monotonic()+70
  while time.monotonic()<deadline:
   rows[:]=client.call(endpoint(org))['wallets']
   if len(rows)==100 and all(r['state']=='provisioned_fixture' for r in rows):break
   time.sleep(.7)
  assert len(rows)==100 and all(r['state']=='provisioned_fixture' and r['dispatch_attempts']==1 for r in rows)
  assert len({r['receipt']['provider_wallet_reference'] for r in rows})==100
  assert {r['customer_reference'] for r in rows}=={f'customer_{i:03}' for i in range(100)}
  assert all(r['address'] is None and not r['live_deposits_enabled'] and not r['token_accounts_created'] for r in rows)
 check('100 simulated customer wallets map without collisions: 50 Solana and 50 Base; no generated deposit addresses',hundred)
 def signatures():
  public_key=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip()
  samples=[next(r['receipt'] for r in rows if r['network_id']==net) for net in ['solana-mainnet','base-mainnet']]
  for receipt in samples:
   result=subprocess.run(['node','tools/verify_wallet_fixture.cjs'],input=json.dumps({'receipt':receipt,'provider_public_key':public_key}).encode(),capture_output=True)
   assert result.returncode==0,'Node/OpenSSL fixture receipt verification failed'
   changed=json.loads(json.dumps(receipt));changed['request']['customer_reference']='tampered_customer'
   bad=subprocess.run(['node','tools/verify_wallet_fixture.cjs'],input=json.dumps({'receipt':changed,'provider_public_key':public_key}).encode(),capture_output=True);assert bad.returncode!=0
  shared_samples.extend(samples)
 shared_samples=[]
 check('independent Node/OpenSSL implementation verifies both-chain Rust receipts and rejects changed customer mapping',signatures)
 shared={}
 def idempotency():
  key='request_'+uuid.uuid4().hex;reference='retry_customer';b=bindings['solana-mainnet']
  created=create(client,org,b,reference,key=key);shared['wallet']=created['wallet_id']
  with ThreadPoolExecutor(max_workers=8) as pool:replays=list(pool.map(lambda _:create(client,org,b,reference,key=key,expected=200),range(16)))
  assert all(r['wallet_id']==created['wallet_id'] and r['replayed'] for r in replays)
  create(client,org,b,'changed_customer',key=key,expected=409);create(client,org,b,reference,expected=409)
  assert wait(client,org,created['wallet_id'])['dispatch_attempts']==1
 check('concurrent admission retries bind one operation; changed idempotency payload and duplicate customer mapping conflict',idempotency)
 def ambiguity():
  started=time.monotonic()
  id=create(client,org,bindings['base-mainnet'],scenario='commit_then_timeout')['wallet_id'];shared['ambiguous']=id
  value=wait(client,org,id,'unknown_outcome');assert value['receipt'] is None
  assert time.monotonic()-started>=2.5,'fixture did not exercise the actual bounded HTTP timeout'
  result=client.call(endpoint(org)+'/'+id+'/reconcile',{});assert result['provider_receipt_verified'] and not result['external_create_retried']
  value=wallet(client,org,id);assert value['state']=='provisioned_fixture' and value['dispatch_attempts']==1
  assert client.call(endpoint(org)+'/'+id+'/reconcile',{})['replayed']
 check('actual HTTP timeout after provider commit stays unknown until signed lookup, with exactly one create dispatch',ambiguity)
 def absence():
  id=create(client,org,bindings['solana-mainnet'],scenario='unavailable_before_create')['wallet_id'];shared['absent']=id
  wait(client,org,id,'unknown_outcome')
  for _ in range(3):
   result=client.call(endpoint(org)+'/'+id+'/reconcile',{});assert result['state']=='unknown_outcome' and not result['external_create_retried']
  signer.provider(LOCAL,'/v1/wallets/'+id,expected=404)
  assert wallet(client,org,id)['dispatch_attempts']==1
 check('absent provider record never becomes definite failure or success and reconciliation never retries wallet creation',absence)
 def crashes():
  id=create(client,org,bindings['solana-mainnet'],scenario='crash_after_dispatch')['wallet_id'];shared['crashed']=id
  value=wait(client,org,id,'unknown_outcome');assert value['dispatch_attempts']==1 and value['result_code']=='dispatch_lease_expired'
  signer.provider(LOCAL,'/v1/wallets/'+id,expected=404)
  compose(LOCAL,'restart','signer-fixture',capture=True);wait_ready(LOCAL)
  expected=rows[0]['receipt'];assert signer.provider(LOCAL,'/v1/wallets/'+rows[0]['id'])==expected
  assert client.call(endpoint(org)+'/'+id+'/reconcile',{})['state']=='unknown_outcome'
 check('real worker crash after durable dispatch is fenced; provider restart retains wallet identities and unresolved absence',crashes)
 def inputs_and_isolation():
  b=bindings['solana-mainnet']
  for extra in [{'customer_reference':'mail@example.com'},{'network_id':'ethereum-mainnet'},{'network_id':'base-mainnet'},{'private_key':'rejected'},{'address':'0x123'},{'fixture_scenario':'real'}]:create(client,org,b,expected=400,extra=extra)
  body={'customer_reference':'no_header','binding_id':b['binding_id'],'network_id':'solana-mainnet'};client.call(endpoint(org),body,expected=400)
  foreign.call(endpoint(other_org)+'/'+shared['wallet'],expected=404);foreign.call(endpoint(other_org)+'/'+shared['wallet']+'/reconcile',{},expected=404)
  create(foreign,other_org,b,expected=404);client.call(endpoint(other_org),expected=404)
  assert not foreign.call(endpoint(other_org))['wallets']
  observe=connect(client,org,public,customer,profile='fixture_observe_only');create(client,org,observe,expected=403)
 check('strict inputs reject secrets, real addresses, unsupported networks and observe-only; actual wallet IDs are tenant-isolated',inputs_and_isolation)
 roles={'owner':owner}
 def rbac():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   account=signup('m12-'+role);roles[role]=account;client.call('/v1/organizations/'+org+'/invitations',{'email':account['email'],'role':role},expected=201);account['client'].call('/v1/invitations/accept',{'token':iam.mailbox(account['email'])['token']})
  for role,account in roles.items():
   account['client'].call(endpoint(org));create(account['client'],org,bindings['solana-mainnet'],expected=202 if role in ['owner','admin','developer','operator'] else 403)
   account['client'].call(endpoint(org)+'/'+shared['absent']+'/reconcile',{},expected=200 if role in ['owner','admin','developer','operator'] else 403)
  read=iam.Client(iam.key(client,org,['organization:read','wallets:read'])['secret']);read.call(endpoint(org));create(read,org,bindings['solana-mainnet'],expected=403)
  missing=iam.Client(iam.key(client,org,['organization:read','wallets:write'])['secret']);create(missing,org,bindings['solana-mainnet'],expected=403)
 check('all seven roles and explicit wallet read/write API scopes enforced, including recovery actions',rbac)
 def revoked_admission():
  isolated=connect(client,org,public,customer)
  historical=create(client,org,isolated)['wallet_id'];wait(client,org,historical)
  compose(LOCAL,'stop','worker',capture=True)
  try:
   key=iam.key(client,org,['organization:read','wallets:read','wallets:write']);scoped=iam.Client(key['secret']);id=create(scoped,org,bindings['solana-mainnet'])['wallet_id']
   client.call('/v1/organizations/'+org+'/keys/'+key['id'],{},method='DELETE');scoped.call(endpoint(org),expected=401)
   cancelled=create(client,org,isolated)['wallet_id']
   current=client.call(signer.endpoint(org)+'/bindings/'+isolated['binding_id'])['bindings'][0]
   client.call(signer.endpoint(org)+'/bindings/'+isolated['binding_id']+'/disable',{'expected_revision':current['revision']})
  finally:compose(LOCAL,'start','worker',capture=True)
  result=wait(client,org,id,'cancelled_authorization');assert result['dispatch_attempts']==0;signer.provider(LOCAL,'/v1/wallets/'+id,expected=404)
  assert wait(client,org,cancelled,'cancelled_authorization')['dispatch_attempts']==0
  record=wallet(client,org,historical);assert record['state']=='provisioned_fixture' and not record['fixture_binding_current']
 check('key revocation and signer disable cancel queued authority; historical provider result remains truthful and unusable',revoked_admission)
 def sdk():
  from wallet_sdk_example import WalletClient
  key=iam.key(client,org,['organization:read','wallets:read','wallets:write'])
  sample=WalletClient('http://127.0.0.1:18080',org,key['secret']);name='sdk_'+uuid.uuid4().hex[:12];idem='sdk_'+uuid.uuid4().hex
  id=sample.create(name,'solana-mainnet',bindings['solana-mainnet']['binding_id'],idem)['wallet_id']
  assert sample.create(name,'solana-mainnet',bindings['solana-mainnet']['binding_id'],idem)['wallet_id']==id
  wait(client,org,id);assert sample.inspect(id)['wallets'][0]['state']=='provisioned_fixture'
  assert sample.reconcile(id)['replayed']
 check('standard-library customer SDK sample creates, inspects and replays the original operation without key generation',sdk)
 sandbox={}
 def environments():
  account=signup('m12-sandbox',SANDBOX);c=account['client'];o=c.call('/v1/organizations',{'name':'M12 Physical Sandbox'},expected=201)['organization']['id'];name='m12_'+uuid.uuid4().hex[:12];pub=signer.init(SANDBOX,name)['public_key']
  b=connect(c,o,pub,name,SANDBOX,network='base-mainnet');id=create(c,o,b)['wallet_id'];value=wait(c,o,id)
  signer.provider(LOCAL,'/v1/wallets/'+id,expected=404);signer.provider(SANDBOX,'/v1/wallets/'+id)
  client.call(endpoint(org)+'/'+id,expected=404)
  wrong=iam.Client(base='http://127.0.0.1:'+SANDBOX['AZUMS_API_PORT']);wrong.call(endpoint(o)+'/'+id,expected=401)
  sandbox.update(account,organization_id=o,binding_id=b['binding_id']);assert not value['key_control_certified']
 check('independent sandbox provisions Base fixture without sharing local wallet journal, credentials or tenant objects',environments)
 def database_and_logs():
  id=uuid.UUID(shared['wallet'])
  assert sql(f"UPDATE customer_wallets SET customer_reference='tampered' WHERE id='{id}'",ok=False)!=0
  assert sql(f"DELETE FROM customer_wallets WHERE id='{id}'",ok=False)!=0
  assert sql(f"UPDATE customer_wallets SET state='queued',receipt=NULL,dispatch_attempts=0 WHERE id='{id}'",ok=False)!=0
  assert sql("SELECT count(*) FROM customer_wallets WHERE dispatch_attempts>1 OR receipt::text LIKE '%private_key%'")=='0'
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','signer-fixture',capture=True).stdout.decode()
   assert all(value not in logs for value in iam.SECRETS if value),'credential leaked (value omitted)'
   assert (ROOT/env['AZUMS_SECRET_DIRECTORY']/'signer_transport_token').read_text().strip() not in logs
  client.call('/v1/organizations/'+org+'/production/activate',{},expected=403)
  assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('immutable wallet context/final evidence, credential-free telemetry and production denial survive the full provisioning suite',database_and_logs)
 def private(account):return {k:account[k] for k in ['email','password','seed','recovery','user_id']}
 fixture={'owner':private(owner),'auditor':private(roles['auditor']),'organization_id':org,'other_organization_id':other_org,'bindings':{net:b['binding_id'] for net,b in bindings.items()},'sandbox':{**private(sandbox),'organization_id':sandbox['organization_id']},'customer':customer}
 (ROOT/'.local/m12-fixtures.json').write_text(json.dumps(fixture,indent=2))
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m12')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M12','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'simulated_wallets_without_collision':100,'network_distribution':{'solana-mainnet':50,'base-mainnet':50},'real_provider_backed_chain_paths':0,'real_wallet_creation':False,'live_deposits_enabled':False,'m11_key_control_certification':False},indent=2)+'\n')
 (out/'wallet-samples.json').write_text(json.dumps({'fixture_only':True,'real_wallet_creation':False,'receipts':shared_samples},indent=2)+'\n')
 print(f'M12: {len(CHECKS)} local provisioning groups PASS; real provider paths and full M12 remain open.',flush=True)
if __name__=='__main__':main()
