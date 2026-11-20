"""Base smart-account fee sponsorship within the development trust domain; no native ETH spend claim."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,subprocess,time,uuid
import urllib.request,urllib.error
import check_v2_m18 as pay
import check_v2_m19 as batch
import check_v2_m20 as financial
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];ACCOUNTS={}
def check(label,fn):fn();CHECKS.append({'name':label,'status':'PASS'});print('PASS '+label,flush=True)
def root(o):return pay.root(o)+'/base-sponsorship'
def policy(c,o,**extra):
 current=c.call(root(o)+'/policies')['current_policy'];v={'expected_revision':current['revision'] if current else 0,'assets':['USDC_BASE'],'daily_fee_budget_wei':'1000000000000000000000000000000','modeled_balance_wei':'1000000000000000000000000000000','low_water_wei':'1000','fee_ceiling_wei':'42000000000000','accounts':ACCOUNTS[o],'max_gas_units':210000,'max_fee_per_gas_wei':'200000000','max_authorizations_per_minute':1000,'authorization_ttl_seconds':300,'valid_for_seconds':3600};v.update(extra);return c.call(root(o)+'/policies',v,expected=201)
def control(c,o,halted=False):
 v=c.call(root(o)+'/control')['control'];return c.call(root(o)+'/control',{'expected_revision':v['revision'],'halted':halted},method='PATCH')['control']
def request(c,o,p,scenario='standard',expected=201,route='smart_account'):return c.call(root(o)+'/requests',{'payout_id':p['id'],'expected_revision':p['revision'],'quote_scenario':scenario,'account_route':route},expected=expected)
def reservations(c,o):return c.call(root(o)+'/reservations')['reservations']
def reservation(c,o,p):return next(s for s in reservations(c,o) if s['payout_id']==p['id'])
def usage(c,o):return c.call(root(o)+'/usage')

def raw_approval(c,o,p):
 req=urllib.request.Request(c.base+pay.root(o)+'/payouts/'+p['id']+'/approve',data=json.dumps({'expected_revision':p['revision'],'ttl_seconds':300}).encode(),headers={'Content-Type':'application/json','X-Azums-CSRF':'1','Cookie':'azums_session='+c.cookie()},method='POST')
 opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
 try:r=opener.open(req,timeout=20)
 except urllib.error.HTTPError as e:r=e
 with r:
  value=json.load(r);assert r.status in [200,403,409],f'unexpected Base race status {r.status}';assert value.get('request_id')==r.headers.get('x-request-id')
  return r.status,value
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);owner=signup('m22-owner');c=pay.pace(owner['client']);o=c.call('/v1/organizations',{'name':'M22 Base Smart Account Sandbox'},expected=201)['organization']['id'];r=pay.root(o);customer='m22_'+uuid.uuid4().hex[:12];pub=pay.signer.init(LOCAL,customer)['public_key'];bindings={};ids=[];accounts=[];roles={'owner':owner};records={};race={};samples=[];packets={}
 def sources():
  assert c.call('/v1/system')['milestone'] in ['V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'];caps=c.call(root(o)+'/capabilities');assert caps['assets']==['USDC_BASE'] and caps['customer_token_signature_required'] and caps['separate_company_fee_signature_required'] and not caps['actual_eth_spend_verified'] and not caps['eoa_gasless_supported'] and not caps['smart_account_certified'];assert c.call(root(o)+'/control')['control']['halted']
  for n in ['solana-mainnet','base-mainnet']:bindings[n]=pay.wallets.connect(c,o,pub,customer,network=n)
  def make(i):return pay.wallets.create(c,o,bindings['base-mainnet'],customer='base_sponsor_source_'+str(i))['wallet_id']
  c.fixture_budget(120)
  with ThreadPoolExecutor(max_workers=8) as pool:ids.extend(pool.map(make,range(100)))
  pay.until(lambda:len(c.call(r+'/wallets')['wallets'])==100 and all(w['state']=='provisioned_fixture' for w in c.call(r+'/wallets')['wallets']),120);pay.enabled(c,o)
  sol=pay.provision(c,o,bindings['solana-mainnet']);records['sol_wallet']={'id':sol}
  c.fixture_budget(120)
  def register(w):return c.call(root(o)+'/accounts',{'wallet_id':w,'account_model':'fixture_erc4337_v0_7_transfer_only'},expected=201)['account_id']
  with ThreadPoolExecutor(max_workers=8) as pool:accounts.extend(pool.map(register,ids))
  ACCOUNTS[o]=accounts
  (ROOT/'.local/m22-progress.json').write_text(json.dumps({'owner':pay.private(owner),'organization_id':o,'customer':customer,'wallet_ids':ids,'account_ids':accounts,'bindings':bindings},indent=2)+'\n')
 check('100 provisioned Base source mappings explicitly register fixture smart accounts with customer binding and no deployed/certified or funded ETH claim',sources)
 def boundary():
  provider=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip();sol=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'sponsor_public.hex').read_text().strip();sponsor=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'base_sponsor_public.hex').read_text().strip();assert len({pub,provider,sol,sponsor})==4
  for project in [LOCAL['AZUMS_PROJECT_NAME'],SANDBOX['AZUMS_PROJECT_NAME']]:
   for service in ['api','worker-1','worker-2','lab','indexer']:
    name=project+'-'+service+('-1' if service not in ['worker-1','worker-2'] else '')
    result=subprocess.run(['docker','exec',name,'sh','-c','test ! -e /run/secrets/base_sponsor_private_key'],capture_output=True);assert result.returncode==0
  solp=pay.create(c,o,records['sol_wallet']['id'])['payout'];request(c,o,solp,expected=403)
  assert c.call(root(o)+'/policies',{'padding':'x'*16384},expected=400)['message']=='request exceeds input limit'
  assert c.call(r+'/payouts',{'padding':'x'*4096},expected=400)['message']=='request exceeds input limit'
  for extra in [{'assets':['USDC_SOL']},{'fee_ceiling_wei':'41999999999999'},{'daily_fee_budget_wei':'01'},{'modeled_balance_wei':'1e30'},{'max_gas_units':209999},{'max_fee_per_gas_wei':'199999999'},{'private_key':'forbidden'}]:
   v={'expected_revision':0,'assets':['USDC_BASE'],'accounts':accounts,'daily_fee_budget_wei':'294000000000000','modeled_balance_wei':'1000000000000000000000000000000','low_water_wei':'1000','fee_ceiling_wei':'42000000000000','max_gas_units':210000,'max_fee_per_gas_wei':'200000000','max_authorizations_per_minute':1000,'authorization_ttl_seconds':300,'valid_for_seconds':3600};v.update(extra);c.call(root(o)+'/policies',v,expected=400)
 check('distinct customer, provider, Solana-company and Base-company keys preserve isolated mounts and canonical bounded Base gas policy inputs',boundary)
 def unsupported():
  w=pay.provision(c,o,bindings['base-mainnet']);p=pay.create(c,o,w,'USDC_BASE')['payout'];request(c,o,p,expected=403)
  for route in ['eoa','relay']:request(c,o,p,expected=403,route=route)
  for body in [{'wallet_id':w,'account_model':'eoa'},{'wallet_id':w,'account_model':'fixture_erc4337_v0_7_transfer_only','certified':True}]:c.call(root(o)+'/accounts',body,expected=403 if body['account_model']=='eoa' else 400)
  assert not reservations(c,o)
  result=c.call(root(o)+'/accounts',{'wallet_id':ids[0],'account_model':'fixture_erc4337_v0_7_transfer_only'},expected=200);assert result['replayed'] and result['account_id']==accounts[0]
 check('ordinary EOA gasless, relay, unregistered wallets and forged certification fail explicitly; exact registration replay retains one account identity',unsupported)
 first=pay.create(c,o,ids[0],'USDC_BASE')['payout'];request(c,o,first);records['first']=first
 def gates():
  assert not reservations(c,o);pay.approve(c,o,first,expected=403);financial.control(c,o);financial.policy(c,o,ids[:50],'USDC_BASE',daily_limit_raw='1000000000000',max_authorizations_per_minute=1000)
  policy(c,o,daily_fee_budget_wei='294000000000000');pay.approve(c,o,first,expected=403);control(c,o);assert not reservations(c,o)
 check('request selection grants no signature or funds; financial policy and sponsor halt gates both precede approval',gates)
 def versions():
  p=c.call(root(o)+'/policies')['current_policy'];d=json.loads(p['document']);assert hashlib.sha256(p['document'].encode()).hexdigest()==p['document_sha256'] and d['modeled_allocation_only'] and d['expires_at']==p['expires_at']
  c.call(root(o)+'/policies',d['rules'],expected=409);one=request(c,o,first,expected=200);two=request(c,o,first,expected=200);assert one['base_sponsor_request_id']==two['base_sponsor_request_id'] and one['request_id']!=one['base_sponsor_request_id'];request(c,o,first,'fee_spike',expected=409)
 check('immutable normalized policy digest binds tenant and expiry; repeated sponsorship request recovers one identity and changed quote conflicts',versions)
 def rejected_principal():
  p=pay.create(c,o,ids[1],'USDC_BASE',extra={'recipient_reference':'fixture_wallet_denied'})['payout'];request(c,o,p);pay.approve(c,o,p,expected=403);assert pay.payout(c,o,p['id'])['template'] is None and not reservations(c,o)
  trigger='m22_approval_fault';pid=first['id'];sql(f"CREATE FUNCTION {trigger}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.payout_id='{pid}'::uuid THEN RAISE EXCEPTION 'test approval fault'; END IF; RETURN NEW; END; $$; CREATE TRIGGER {trigger} BEFORE INSERT ON financial_authorizations FOR EACH ROW EXECUTE FUNCTION {trigger}()")
  try:pay.approve(c,o,first,expected=503);assert not reservations(c,o) and pay.payout(c,o,pid)['template'] is None
  finally:sql(f'DROP TRIGGER {trigger} ON financial_authorizations; DROP FUNCTION {trigger}()')
 check('denied principal authorization and a real later database fault roll back the sponsor reservation, principal grant, template and wallet lock together',rejected_principal)
 def cap():
  c.fixture_budget(120);items=[first]
  for i in range(1,100):
   w=ids[i%50];p=pay.create(c,o,w,'USDC_BASE')['payout'];request(c,o,p);items.append(p)
  c.fixture_budget(115)
  while 86400-time.time()%86400<90:time.sleep(1)
  with ThreadPoolExecutor(max_workers=100) as pool:result=list(pool.map(lambda p:raw_approval(c,o,p),items))
  c.fixture_budget(100,charge=True);assert sum(s==200 for s,_ in result)==7 and sum(s==403 for s,_ in result)==86 and sum(s==409 for s,_ in result)==7
  assert all('daily company fee budget exhausted' in json.dumps(v) for status,v in result if status==403) and all('wallet reserved by unresolved payout' in json.dumps(v) for status,v in result if status==409)
  approved=[v['payout'] for s,v in result if s==200];records['race']=approved[0];race.update(requests=100,eligible_wallets=50,registered_accounts=100,approved=7,denied=93,fee_budget_denied=86,source_lock_denied=7,outcomes=[{'payout_id':p['id'],'status':status,'reason':'approved' if status==200 else 'daily_fee_budget' if status==403 else 'source_wallet_reserved'} for p,(status,v) in zip(items,result)],fee_budget_wei='294000000000000',fee_per_item_wei=42000000000000,payout_ids=[p['id'] for p in approved]);assert usage(c,o)['usage']['held_wei']=='294000000000000' and len(reservations(c,o))==len(financial.auths(c,o))==7
  samples.append({'case':'100_request_cap','usage':usage(c,o),'reservations':reservations(c,o)})
 check('100 competing approvals across 50 eligible Base sources admit seven bounded fee liabilities, deny 86 at the daily fee cap and fence seven conflicting source-wallet proposals',cap)
 def signatures():
  p=records['race'];packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);pay.independent(packet);assert packet['fee_signature']['public_key']==p['template']['base_sponsorship']['fee_payer_public_key']
  for field,value in [('fee_ceiling_wei','9999'),('fee_payer_public_key','a'*64),('policy_sha256','b'*64),('call_selector','095ea7b3'),('call_value_wei','1'),('account_model','eoa'),('entry_point_reference','foreign'),('paymaster_reference','foreign'),('modeled_gas_units',999999),('operation_sha256','b'*64),('budget_day',0)]:
   bad=copy.deepcopy(packet);bad['proof']['template']['base_sponsorship'][field]=value;pay.independent(bad,ok=False);c.call(r+'/payouts/'+p['id']+'/signed',bad,expected=400)
  for mode in ['missing_customer','base_sponsor_as_customer','missing_company','company_as_provider']:
   bad=copy.deepcopy(packet)
   if mode=='missing_customer':bad['proof']['customer_signature']='0'*128
   elif mode=='base_sponsor_as_customer':bad['proof']['customer_signature']=bad['fee_signature']['signature']
   elif mode=='missing_company':bad.pop('fee_signature')
   else:bad['provider_signature']=bad['fee_signature']['signature']
   pay.independent(bad,ok=False);c.call(r+'/payouts/'+p['id']+'/signed',bad,expected=400)
  c.call(r+'/payouts/'+p['id']+'/signed',packet);v=pay.wait(c,o,p['id'],'chain_finalized_fixture');assert v['amount_raw']==p['amount_raw'] and reservation(c,o,p)['modeled_fee_spent_wei']=='42000000000000'
  for _ in range(3):assert c.call(r+'/payouts/'+p['id']+'/signed',packet)['replayed']
  assert v['dispatch_attempts']==1 and reservation(c,o,p)['revision']==3;records['success']=v;packets['success']=packet
 check('independent customer/provider/company signatures bind the exact fee obligation; sponsor-only substitution fails and repeated signed replay consumes one fee reservation',signatures)
 policy(c,o,fee_ceiling_wei='84000000000000')
 def asset(w):return 'USDC_BASE' if w in ids[:50] else 'USDC_BASE'
 def free(start=0):return next(w for w in ids[:50] if sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND wallet_id='{w}' AND reservation_held")=='0')
 def new(w=None,scenario='success',ttl=300,quote='standard'):
  w=w or free();p=pay.create(c,o,w,asset(w),scenario)['payout'];request(c,o,p,quote);return pay.approve(c,o,p,ttl=ttl)['payout']
 def assets():
  p=new(free());packet,_=pay.signed(c,o,p,customer);pay.independent(packet);v=pay.wait(c,o,p['id'],'chain_finalized_fixture');s=reservation(c,o,p);assert s['fee_ceiling_wei']=='84000000000000' and s['modeled_fee_spent_wei']=='42000000000000' and v['amount_raw']=='1000001';records['USDC_BASE']=v;packets['USDC_BASE']=packet
  policy(c,o,fee_ceiling_wei='9007199254740993');w=free();q=pay.create(c,o,w,'USDC_BASE',extra={'max_fee_raw':'9007199254740993'})['payout'];request(c,o,q);q=pay.approve(c,o,q,ttl=5)['payout'];assert reservation(c,o,q)['fee_ceiling_wei']=='9007199254740993';pay.wait(c,o,q['id'],'expired_fixture');policy(c,o,fee_ceiling_wei='84000000000000')
 check('Base USDC preserves separate ETH fee accounting while token principal remains exact and unused fee ceiling is excluded from modeled spend',assets)
 def failure():
  p=new(scenario='failed');pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'failed_confirmed_fixture');assert reservation(c,o,p)['state']=='spent_fixture' and reservation(c,o,p)['modeled_fee_spent_wei']=='42000000000000' and financial.auth(c,o,p)['state']=='released';records['failed']=p
 check('confirmed modeled token failure releases principal but retains the modeled company network fee with no principal gas deduction',failure)
 def floor():
  u=usage(c,o)['usage'];used=int(u['held_wei'])+int(u['modeled_fee_spent_wei']);policy(c,o,modeled_balance_wei=str(used+42000000000999),fee_ceiling_wei='42000000000000')
  w=free();p=pay.create(c,o,w,asset(w))['payout'];request(c,o,p);pay.approve(c,o,p,expected=403);assert pay.payout(c,o,p['id'])['template'] is None;policy(c,o,fee_ceiling_wei='84000000000000')
 check('low water threshold and modeled allowance fail before signing without resetting earlier company liabilities',floor)
 def quotes():
  for scenario in ['fee_spike','paymaster_rejected','validation_reentry','unsupported_call','quote_unavailable']:
   w=free();p=pay.create(c,o,w,asset(w))['payout'];request(c,o,p,scenario);pay.approve(c,o,p,expected=403);assert pay.payout(c,o,p['id'])['template'] is None
 check('fee spikes, rejected paymaster, validation reentry, unsupported calls and unavailable quotes cannot create a signable sponsored template or an invented UserOperation',quotes)
 def expiry():
  p=new(ttl=5);pay.wait(c,o,p['id'],'expired_fixture');assert reservation(c,o,p)['state']=='released' and financial.auth(c,o,p)['state']=='released'
  # Stop workers before starting the short authorization clock.
  compose(LOCAL,'stop','worker',capture=True)
  try:
   p=new(ttl=12);packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True)
   accepted=c.call(r+'/payouts/'+p['id']+'/signed',packet)['payout'];assert accepted['state']=='queued_fixture' and accepted['dispatch_attempts']==0
   time.sleep(max(0,p['template']['expires_at']-time.time()+1))
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.wait(c,o,p['id'],'action_required_fixture');assert reservation(c,o,p)['state']=='reserved' and financial.auth(c,o,p)['state']=='reserved';records['signed_expiry']=p
 check('only unsigned undispatched expiry releases both budgets; expired signed authority keeps company and customer holds for review',expiry)
 def unknown():
  for scenario in ['commit_then_timeout','unavailable_before_submit']:
   p=new(scenario=scenario);pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'unknown_outcome');before=reservation(c,o,p);assert before['state']=='consumed' and before['modeled_fee_spent_wei']=='0';c.call(r+'/payouts/'+p['id']+'/reconcile',{},expected=202)
   if scenario=='commit_then_timeout':pay.wait(c,o,p['id'],'chain_finalized_fixture');assert reservation(c,o,p)['modeled_fee_spent_wei']=='42000000000000'
   else:time.sleep(2);assert reservation(c,o,p)['state']=='consumed'
   assert pay.payout(c,o,p['id'])['dispatch_attempts']==1;records[scenario]=p
 check('lost acknowledgements reconcile one original fee obligation while absent network evidence retains its entire ceiling without blind replay',unknown)
 def crash():
  p=new(scenario='crash_after_dispatch');pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'unknown_outcome');assert reservation(c,o,p)['state']=='consumed' and sql(f"SELECT count(*) FROM payout_dispatches WHERE payout_id='{p['id']}'")=='1';records['crash']=p
 check('actual worker crash after durable dispatch consumes one company fee reservation and preserves its unknown liability',crash)
 def halt_and_revoke():
  p=new();packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);compose(LOCAL,'stop','worker',capture=True)
  try:c.call(r+'/payouts/'+p['id']+'/signed',packet);control(c,o,True)
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.wait(c,o,p['id'],'action_required_fixture');control(c,o);assert pay.payout(c,o,p['id'])['dispatch_attempts']==0 and reservation(c,o,p)['state']=='reserved';records['halted']=p
  p=new();packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);policy(c,o,fee_ceiling_wei='84000000000000');c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);assert reservation(c,o,p)['state']=='reserved'
 check('halt fences queued fee dispatch and policy replacement invalidates prepared grants without releasing signed liability or restoring it on resume',halt_and_revoke)
 def account_revision():
  p=new();packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);a=next(a for a in c.call(root(o)+'/accounts')['accounts'] if a['wallet_id']==p['wallet_id']);c.call(root(o)+'/accounts/'+a['id'],{'expected_revision':a['revision'],'active':False},method='PATCH');c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);c.call(root(o)+'/accounts/'+a['id'],{'expected_revision':a['revision']+1,'active':True},method='PATCH');c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);assert reservation(c,o,p)['state']=='reserved' and pay.payout(c,o,p['id'])['dispatch_attempts']==0
 check('disabling and reenabling a registered account invalidates old signed authority without freeing a possibly signed fee liability',account_revision)
 def rate():
  c.fixture_budget(35);minute=int(time.time()//60)
  while int(time.time()//60)==minute:time.sleep(1)
  policy(c,o,max_authorizations_per_minute=1);p=new(ttl=5);pay.wait(c,o,p['id'],'expired_fixture');w=free();q=pay.create(c,o,w,asset(w))['payout'];request(c,o,q);pay.approve(c,o,q,expected=403);policy(c,o,max_authorizations_per_minute=1);pay.approve(c,o,q,expected=403);policy(c,o,fee_ceiling_wei='84000000000000')
 check('fee authorization rate counts released attempts across policy revisions and cannot be reset to refund an abuse allowance',rate)
 def roles_check():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m22-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   rc=a['client'];rc.call(root(o)+'/usage');rc.call(root(o)+'/reservations');rc.call(root(o)+'/accounts');rc.call(root(o)+'/accounts',{},expected=400 if role in ['owner','admin'] else 403);rc.call(root(o)+'/control',{},method='PATCH',expected=400 if role in ['owner','admin'] else 403);rc.call(root(o)+'/requests',{},expected=400 if role in ['owner','admin','developer','operator'] else 403)
  k=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(k['secret']);kc.call(root(o)+'/usage');kc.call(root(o)+'/policies',{},expected=403);kc.call(root(o)+'/accounts',{},expected=403)
  w=free();p=pay.create(c,o,w,asset(w))['payout'];request(kc,o,p);p=pay.approve(c,o,p)['payout'];packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);compose(LOCAL,'stop','worker',capture=True)
  try:c.call(r+'/payouts/'+p['id']+'/signed',packet);c.call(r+'/keys/'+k['id'],{},method='DELETE')
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.wait(c,o,p['id'],'action_required_fixture');assert reservation(c,o,p)['state']=='reserved' and pay.payout(c,o,p['id'])['dispatch_attempts']==0
 check('all seven roles preserve read/write boundaries and revoked sponsorship-requester key authority is checked again before dispatch',roles_check)
 def isolation():
  a=signup('m22-foreign');fc=a['client'];fc.call('/v1/organizations',{'name':'M22 Foreign'},expected=201);s=reservation(c,o,records['success'])
  for suffix in ['/accounts','/policies','/usage','/requests','/reservations/'+s['id']+'/events']:fc.call(root(o)+suffix,expected=404)
  a=signup('m22-sandbox',SANDBOX);sc=pay.pace(a['client']);so=sc.call('/v1/organizations',{'name':'M22 Sandbox'},expected=201)['organization']['id'];cust='m22_s_'+uuid.uuid4().hex[:9];pub=pay.signer.init(SANDBOX,cust)['public_key'];b=pay.wallets.connect(sc,so,pub,cust,env=SANDBOX,network='base-mainnet');w=pay.provision(sc,so,b,env=SANDBOX);pay.enabled(sc,so);financial.control(sc,so);financial.policy(sc,so,[w],'USDC_BASE');aid=sc.call(root(so)+'/accounts',{'wallet_id':w,'account_model':'fixture_erc4337_v0_7_transfer_only'},expected=201)['account_id'];ACCOUNTS[so]=[aid];policy(sc,so);control(sc,so);p=pay.create(sc,so,w,'USDC_BASE')['payout'];request(sc,so,p);p=pay.approve(sc,so,p)['payout'];packet,_=pay.signed(sc,so,p,cust,env=SANDBOX);pay.independent(packet,SANDBOX);pay.wait(sc,so,p['id'],'chain_finalized_fixture');assert reservation(sc,so,p)['modeled_fee_spent_wei']=='42000000000000' and c.call(root(o)+'/capabilities')['fee_payer_public_key']!=sc.call(root(so)+'/capabilities')['fee_payer_public_key']
 check('real reservation identities are tenant-scoped and isolated sandbox sponsors Base USDC with a different company protocol key and independent ledger',isolation)
 def children():
  w=free();a=asset(w);p=batch.create(c,o,[batch.item(w,a,ref='sponsored_child')])['batch'];child=pay.payout(c,o,p['items'][0]['current_payout_id']);request(c,o,child);child=pay.approve(c,o,child)['payout'];pay.signed(c,o,child,customer);pay.wait(c,o,child['id'],'chain_finalized_fixture');assert reservation(c,o,child)['modeled_fee_spent_wei']=='42000000000000' and batch.batch(c,o,p['id'])['summary']['accounting']['billable_units']==0;records['batch_child']=child
 check('a batch child uses the identical separate sponsor and financial approval gates without a parent fee signature or duplicate billing unit',children)
 def accounting():
  rows=reservations(c,o);total=sum(int(s['modeled_fee_spent_wei']) for s in rows if s['state']=='spent_fixture');held=sum(int(s['fee_ceiling_wei']) for s in rows if s['state'] in ['reserved','consumed']);u=usage(c,o);assert u['usage']['modeled_fee_spent_wei']==str(total) and u['usage']['held_wei']==str(held)
  assert sql(f"UPDATE base_sponsor_accounts SET document='tampered' WHERE id='{accounts[0]}'",ok=False)!=0;assert sql(f"DELETE FROM base_sponsor_accounts WHERE id='{accounts[0]}'",ok=False)!=0
  s=reservation(c,o,records['success']);events=c.call(root(o)+'/reservations/'+s['id']+'/events')['events'];assert all(hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'] for e in events)
  for q in [f"UPDATE base_sponsor_reservations SET fee_ceiling_wei=9999 WHERE id='{s['id']}'",f"UPDATE base_sponsor_reservations SET state='released',revision=revision+1,modeled_fee_spent_wei=0 WHERE id='{s['id']}'",f"DELETE FROM base_sponsor_events WHERE reservation_id='{s['id']}'",f"DELETE FROM base_sponsor_requests WHERE organization_id='{o}'",f"DELETE FROM base_sponsor_policies WHERE organization_id='{o}'"]:assert sql(q,ok=False)!=0
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab','signer-fixture',capture=True).stdout.decode();assert all(v not in logs for v in iam.SECRETS if v),'credential leaked (value omitted)'
  assert sql("SELECT count(*) FROM pg_trigger WHERE tgname='m22_approval_fault'")=='0';assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('canonical independent fee sums, immutable obligation snapshots, negative retention guards and secret-free telemetry reconcile only modeled costs with zero real ETH or billing claims',accounting)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m22')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (ROOT/'.local/m22-fixtures.json').write_text(json.dumps({'owner':pay.private(owner),'auditor':pay.private(roles['auditor']),'organization_id':o,'customer':customer,'bindings':bindings,'wallet_ids':ids,'account_ids':accounts,'records':{k:v['id'] for k,v in records.items()}},indent=2)+'\n')
 rows=reservations(c,o);events={s['id']:c.call(root(o)+'/reservations/'+s['id']+'/events')['events'] for s in rows};(out/'sponsor-scenarios.json').write_text(json.dumps({'accounts':c.call(root(o)+'/accounts'),'policies':c.call(root(o)+'/policies'),'usage':usage(c,o),'reservations':rows,'events':events,'samples':samples,'race':race,'signed_packets':packets,'actual_eth_spend_verified':False,'smart_account_certified':False,'native_user_operation_encoded':False,'customer_principal_charged':False,'billing_enabled':False},indent=2)+'\n')
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M22','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'race':race,'actual_worker_crash':True,'separate_customer_provider_company_protocol_signatures':True,'actual_eth_spend_verified':False,'native_transactions_signed':0,'actual_payouts_verified':0,'customer_principal_charged':False,'billing_enabled':False,'live_broadcast':False},indent=2)+'\n');print(f'M22: {len(CHECKS)} fee sponsorship groups PASS; actual Base smart-account/paymaster execution and independent financial acceptance remain open.',flush=True)
if __name__=='__main__':main()
