"""Solana fee sponsorship within the development trust domain; no native SOL spend claim."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,subprocess,time,uuid
import check_v2_m18 as pay
import check_v2_m19 as batch
import check_v2_m20 as financial
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(label,fn):fn();CHECKS.append({'name':label,'status':'PASS'});print('PASS '+label,flush=True)
def root(o):return pay.root(o)+'/solana-sponsorship'
def policy(c,o,**extra):
 current=c.call(root(o)+'/policies')['current_policy'];v={'expected_revision':current['revision'] if current else 0,'assets':['USDC_SOL','USDT_SOL'],'daily_fee_budget_lamports':'1000000000','modeled_balance_lamports':'1000000000','low_water_lamports':'1000','fee_ceiling_lamports':5000,'max_authorizations_per_minute':1000,'authorization_ttl_seconds':300,'valid_for_seconds':3600};v.update(extra);return c.call(root(o)+'/policies',v,expected=201)
def control(c,o,halted=False):
 v=c.call(root(o)+'/control')['control'];return c.call(root(o)+'/control',{'expected_revision':v['revision'],'halted':halted},method='PATCH')['control']
def request(c,o,p,scenario='standard',expected=201):return c.call(root(o)+'/requests',{'payout_id':p['id'],'expected_revision':p['revision'],'quote_scenario':scenario},expected=expected)
def reservations(c,o):return c.call(root(o)+'/reservations')['reservations']
def reservation(c,o,p):return next(s for s in reservations(c,o) if s['payout_id']==p['id'])
def usage(c,o):return c.call(root(o)+'/usage')
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);owner=signup('m21-owner');c=pay.pace(owner['client']);o=c.call('/v1/organizations',{'name':'M21 Solana Fee Sandbox'},expected=201)['organization']['id'];r=pay.root(o);customer='m21_'+uuid.uuid4().hex[:12];pub=pay.signer.init(LOCAL,customer)['public_key'];bindings={};ids=[];roles={'owner':owner};records={};race={};samples=[];packets={}
 def sources():
  assert c.call('/v1/system')['milestone'] in ['V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'];caps=c.call(root(o)+'/capabilities');assert caps['assets']==['USDC_SOL','USDT_SOL'] and caps['customer_token_signature_required'] and caps['separate_company_fee_signature_required'] and not caps['actual_sol_spend_verified'] and not caps['base_sponsorship'];assert c.call(root(o)+'/control')['control']['halted']
  for n in ['solana-mainnet','base-mainnet']:bindings[n]=pay.wallets.connect(c,o,pub,customer,network=n)
  def make(i):return pay.wallets.create(c,o,bindings['solana-mainnet'],customer='sponsor_source_'+str(i))['wallet_id']
  c.fixture_budget(120)
  with ThreadPoolExecutor(max_workers=8) as pool:ids.extend(pool.map(make,range(100)))
  pay.until(lambda:len(c.call(r+'/wallets')['wallets'])==100 and all(w['state']=='provisioned_fixture' for w in c.call(r+'/wallets')['wallets']),120);pay.enabled(c,o)
  base=pay.provision(c,o,bindings['base-mainnet']);records['base_wallet']={'id':base}
 check('Solana-only capabilities require customer and separate company signatures; 100 mapped fixture sources are provisioned with no funded SOL claim',sources)
 def boundary():
  provider=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip();sponsor=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'sponsor_public.hex').read_text().strip();assert len({pub,provider,sponsor})==3
  for project in [LOCAL['AZUMS_PROJECT_NAME'],SANDBOX['AZUMS_PROJECT_NAME']]:
   for service in ['api','worker-1','worker-2','lab','indexer']:
    name=project+'-'+service+('-1' if service not in ['worker-1','worker-2'] else '')
    result=subprocess.run(['docker','exec',name,'sh','-c','test ! -e /run/secrets/sponsor_private_key'],capture_output=True);assert result.returncode==0
  base=pay.create(c,o,records['base_wallet']['id'],'USDC_BASE')['payout'];request(c,o,base,expected=403)
  for extra in [{'assets':['USDC_BASE']},{'fee_ceiling_lamports':4999},{'daily_fee_budget_lamports':'01'},{'modeled_balance_lamports':'1e9'},{'low_water_lamports':'1000000001'},{'private_key':'forbidden'}]:
   v={'expected_revision':0,'assets':['USDC_SOL'],'daily_fee_budget_lamports':'35000','modeled_balance_lamports':'1000000000','low_water_lamports':'1000','fee_ceiling_lamports':5000,'max_authorizations_per_minute':1000,'authorization_ttl_seconds':300,'valid_for_seconds':3600};v.update(extra);c.call(root(o)+'/policies',v,expected=400)
 check('three distinct keys and container mounts separate company protocol signing from API/worker/lab; Base and malformed fee policies fail closed',boundary)
 first=pay.create(c,o,ids[0])['payout'];request(c,o,first);records['first']=first
 def gates():
  assert not reservations(c,o);pay.approve(c,o,first,expected=403);financial.control(c,o);financial.policy(c,o,ids[:50],daily_limit_raw='1000000000000',max_authorizations_per_minute=1000);financial.policy(c,o,ids[50:],'USDT_SOL',daily_limit_raw='1000000000000',max_authorizations_per_minute=1000)
  policy(c,o,daily_fee_budget_lamports='35000');pay.approve(c,o,first,expected=403);control(c,o);assert not reservations(c,o)
 check('request selection grants no signature or funds; financial policy and sponsor halt gates both precede approval',gates)
 def versions():
  p=c.call(root(o)+'/policies')['current_policy'];d=json.loads(p['document']);assert hashlib.sha256(p['document'].encode()).hexdigest()==p['document_sha256'] and d['modeled_allocation_only'] and d['expires_at']==p['expires_at']
  c.call(root(o)+'/policies',d['rules'],expected=409);one=request(c,o,first,expected=200);two=request(c,o,first,expected=200);assert one['sponsor_request_id']==two['sponsor_request_id'] and one['request_id']!=one['sponsor_request_id'];request(c,o,first,'fee_spike',expected=409)
 check('immutable normalized policy digest binds tenant and expiry; repeated sponsorship request recovers one identity and changed quote conflicts',versions)
 def rejected_principal():
  p=pay.create(c,o,ids[1],extra={'recipient_reference':'fixture_wallet_denied'})['payout'];request(c,o,p);pay.approve(c,o,p,expected=403);assert pay.payout(c,o,p['id'])['template'] is None and not reservations(c,o)
  trigger='m21_approval_fault';pid=first['id'];sql(f"CREATE FUNCTION {trigger}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.payout_id='{pid}'::uuid THEN RAISE EXCEPTION 'test approval fault'; END IF; RETURN NEW; END; $$; CREATE TRIGGER {trigger} BEFORE INSERT ON financial_authorizations FOR EACH ROW EXECUTE FUNCTION {trigger}()")
  try:pay.approve(c,o,first,expected=503);assert not reservations(c,o) and pay.payout(c,o,pid)['template'] is None
  finally:sql(f'DROP TRIGGER {trigger} ON financial_authorizations; DROP FUNCTION {trigger}()')
 check('denied principal authorization and a real later database fault roll back the sponsor reservation, principal grant, template and wallet lock together',rejected_principal)
 def cap():
  c.fixture_budget(120);items=[first]
  for i,w in enumerate(ids[1:],1):
   p=pay.create(c,o,w,'USDC_SOL' if i<50 else 'USDT_SOL')['payout'];request(c,o,p);items.append(p)
  c.fixture_budget(115)
  while 86400-time.time()%86400<90:time.sleep(1)
  with ThreadPoolExecutor(max_workers=100) as pool:result=list(pool.map(lambda p:financial.raw_approval(c,o,p),items))
  c.fixture_budget(100,charge=True);assert sum(s==200 for s,_ in result)==7 and sum(s==403 for s,_ in result)==93
  approved=[v['payout'] for s,v in result if s==200];records['race']=approved[0];race.update(requests=100,approved=7,denied=93,fee_budget_lamports='35000',fee_per_item_lamports=5000,payout_ids=[p['id'] for p in approved]);assert usage(c,o)['usage']['held_lamports']=='35000' and len(reservations(c,o))==len(financial.auths(c,o))==7
  samples.append({'case':'100_request_cap','usage':usage(c,o),'reservations':reservations(c,o)})
 check('100 actual malicious competing approvals across USDC/USDT reserve seven 5000-lamport liabilities under one 35000-lamport tenant/day cap and atomically deny 93',cap)
 def signatures():
  p=records['race'];packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);pay.independent(packet);assert packet['fee_signature']['public_key']==p['template']['sponsorship']['fee_payer_public_key']
  for field,value in [('fee_ceiling_lamports',9999),('fee_payer_public_key','a'*64),('policy_sha256','b'*64),('quoted_rent_lamports',1),('budget_day',0)]:
   bad=copy.deepcopy(packet);bad['proof']['template']['sponsorship'][field]=value;pay.independent(bad,ok=False);c.call(r+'/payouts/'+p['id']+'/signed',bad,expected=400)
  for mode in ['missing_customer','sponsor_as_customer','missing_company','company_as_provider']:
   bad=copy.deepcopy(packet)
   if mode=='missing_customer':bad['proof']['customer_signature']='0'*128
   elif mode=='sponsor_as_customer':bad['proof']['customer_signature']=bad['fee_signature']['signature']
   elif mode=='missing_company':bad.pop('fee_signature')
   else:bad['provider_signature']=bad['fee_signature']['signature']
   pay.independent(bad,ok=False);c.call(r+'/payouts/'+p['id']+'/signed',bad,expected=400)
  c.call(r+'/payouts/'+p['id']+'/signed',packet);v=pay.wait(c,o,p['id'],'chain_finalized_fixture');assert v['amount_raw']==p['amount_raw'] and reservation(c,o,p)['modeled_fee_spent_lamports']==5000
  for _ in range(3):assert c.call(r+'/payouts/'+p['id']+'/signed',packet)['replayed']
  assert v['dispatch_attempts']==1 and reservation(c,o,p)['revision']==3;records['success']=v;packets['success']=packet
 check('independent customer/provider/company signatures bind the exact fee obligation; sponsor-only substitution fails and repeated signed replay consumes one fee reservation',signatures)
 policy(c,o,fee_ceiling_lamports=10000)
 def asset(w):return 'USDC_SOL' if w in ids[:50] else 'USDT_SOL'
 def free(start=0):return next(w for w in ids[start:] if sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND wallet_id='{w}' AND reservation_held")=='0')
 def new(w=None,scenario='success',ttl=300,quote='standard'):
  w=w or free();p=pay.create(c,o,w,asset(w),scenario)['payout'];request(c,o,p,quote);return pay.approve(c,o,p,ttl=ttl)['payout']
 def assets():
  p=new(free(50));packet,_=pay.signed(c,o,p,customer);pay.independent(packet);v=pay.wait(c,o,p['id'],'chain_finalized_fixture');s=reservation(c,o,p);assert s['fee_ceiling_lamports']==10000 and s['modeled_fee_spent_lamports']==5000 and s['modeled_rent_spent_lamports']==0 and v['amount_raw']=='1000001';records['USDT_SOL']=v;packets['USDT_SOL']=packet
 check('USDT and USDC share native SOL fee accounting while token principal remains exact and unused fee ceiling is excluded from modeled spend',assets)
 def failure():
  p=new(scenario='failed');pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'failed_confirmed_fixture');assert reservation(c,o,p)['state']=='spent_fixture' and reservation(c,o,p)['modeled_fee_spent_lamports']==5000 and financial.auth(c,o,p)['state']=='released';records['failed']=p
 check('confirmed modeled token failure releases principal but retains the modeled company network fee with separate rent zero',failure)
 def floor():
  u=usage(c,o)['usage'];used=int(u['held_lamports'])+int(u['modeled_fee_spent_lamports']);policy(c,o,modeled_balance_lamports=str(used+5999),fee_ceiling_lamports=5000)
  w=free();p=pay.create(c,o,w,asset(w))['payout'];request(c,o,p);pay.approve(c,o,p,expected=403);assert pay.payout(c,o,p['id'])['template'] is None;policy(c,o,fee_ceiling_lamports=10000)
 check('low water threshold and modeled allowance fail before signing without resetting earlier company liabilities',floor)
 def quotes():
  for scenario in ['fee_spike','rent_required','quote_unavailable']:
   w=free();p=pay.create(c,o,w,asset(w))['payout'];request(c,o,p,scenario);pay.approve(c,o,p,expected=403);assert pay.payout(c,o,p['id'])['template'] is None
 check('fee spikes, unverified token-account rent and unavailable quotes cannot create a signable sponsored template or invented rent spend',quotes)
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
   p=new(scenario=scenario);pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'unknown_outcome');before=reservation(c,o,p);assert before['state']=='consumed' and before['modeled_fee_spent_lamports']==0;c.call(r+'/payouts/'+p['id']+'/reconcile',{},expected=202)
   if scenario=='commit_then_timeout':pay.wait(c,o,p['id'],'chain_finalized_fixture');assert reservation(c,o,p)['modeled_fee_spent_lamports']==5000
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
  p=new();packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);policy(c,o,fee_ceiling_lamports=10000);c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);assert reservation(c,o,p)['state']=='reserved'
 check('halt fences queued fee dispatch and policy replacement invalidates prepared grants without releasing signed liability or restoring it on resume',halt_and_revoke)
 def rate():
  c.fixture_budget(35);minute=int(time.time()//60)
  while int(time.time()//60)==minute:time.sleep(1)
  policy(c,o,max_authorizations_per_minute=1);p=new(ttl=5);pay.wait(c,o,p['id'],'expired_fixture');w=free();q=pay.create(c,o,w,asset(w))['payout'];request(c,o,q);pay.approve(c,o,q,expected=403);policy(c,o,max_authorizations_per_minute=1);pay.approve(c,o,q,expected=403);policy(c,o,fee_ceiling_lamports=10000)
 check('fee authorization rate counts released attempts across policy revisions and cannot be reset to refund an abuse allowance',rate)
 def roles_check():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m21-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   rc=a['client'];rc.call(root(o)+'/usage');rc.call(root(o)+'/reservations');rc.call(root(o)+'/control',{},method='PATCH',expected=400 if role in ['owner','admin'] else 403);rc.call(root(o)+'/requests',{},expected=400 if role in ['owner','admin','developer','operator'] else 403)
  k=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(k['secret']);kc.call(root(o)+'/usage');kc.call(root(o)+'/policies',{},expected=403)
  w=free();p=pay.create(c,o,w,asset(w))['payout'];request(kc,o,p);p=pay.approve(c,o,p)['payout'];packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);compose(LOCAL,'stop','worker',capture=True)
  try:c.call(r+'/payouts/'+p['id']+'/signed',packet);c.call(r+'/keys/'+k['id'],{},method='DELETE')
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.wait(c,o,p['id'],'action_required_fixture');assert reservation(c,o,p)['state']=='reserved' and pay.payout(c,o,p['id'])['dispatch_attempts']==0
 check('all seven roles preserve read/write boundaries and revoked sponsorship-requester key authority is checked again before dispatch',roles_check)
 def isolation():
  a=signup('m21-foreign');fc=a['client'];fc.call('/v1/organizations',{'name':'M21 Foreign'},expected=201);s=reservation(c,o,records['success'])
  for suffix in ['/policies','/usage','/requests','/reservations/'+s['id']+'/events']:fc.call(root(o)+suffix,expected=404)
  a=signup('m21-sandbox',SANDBOX);sc=pay.pace(a['client']);so=sc.call('/v1/organizations',{'name':'M21 Sandbox'},expected=201)['organization']['id'];cust='m21_s_'+uuid.uuid4().hex[:9];pub=pay.signer.init(SANDBOX,cust)['public_key'];b=pay.wallets.connect(sc,so,pub,cust,env=SANDBOX,network='solana-mainnet');w=pay.provision(sc,so,b,env=SANDBOX);pay.enabled(sc,so);financial.control(sc,so);financial.policy(sc,so,[w],'USDT_SOL');policy(sc,so);control(sc,so);p=pay.create(sc,so,w,'USDT_SOL')['payout'];request(sc,so,p);p=pay.approve(sc,so,p)['payout'];packet,_=pay.signed(sc,so,p,cust,env=SANDBOX);pay.independent(packet,SANDBOX);pay.wait(sc,so,p['id'],'chain_finalized_fixture');assert reservation(sc,so,p)['modeled_fee_spent_lamports']==5000 and c.call(root(o)+'/capabilities')['fee_payer_public_key']!=sc.call(root(so)+'/capabilities')['fee_payer_public_key']
 check('real reservation identities are tenant-scoped and isolated sandbox sponsors USDT with a different company protocol key and independent ledger',isolation)
 def children():
  w=free();a=asset(w);p=batch.create(c,o,[batch.item(w,a,ref='sponsored_child')])['batch'];child=pay.payout(c,o,p['items'][0]['current_payout_id']);request(c,o,child);child=pay.approve(c,o,child)['payout'];pay.signed(c,o,child,customer);pay.wait(c,o,child['id'],'chain_finalized_fixture');assert reservation(c,o,child)['modeled_fee_spent_lamports']==5000 and batch.batch(c,o,p['id'])['summary']['accounting']['billable_units']==0;records['batch_child']=child
 check('a batch child uses the identical separate sponsor and financial approval gates without a parent fee signature or duplicate billing unit',children)
 def accounting():
  rows=reservations(c,o);total=sum(s['modeled_fee_spent_lamports'] for s in rows if s['state']=='spent_fixture');held=sum(s['fee_ceiling_lamports']+s['rent_ceiling_lamports'] for s in rows if s['state'] in ['reserved','consumed']);u=usage(c,o);assert u['usage']['modeled_fee_spent_lamports']==str(total) and u['usage']['held_lamports']==str(held) and u['usage']['modeled_rent_spent_lamports']=='0'
  s=reservation(c,o,records['success']);events=c.call(root(o)+'/reservations/'+s['id']+'/events')['events'];assert all(hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'] for e in events)
  for q in [f"UPDATE sponsor_reservations SET fee_ceiling_lamports=9999 WHERE id='{s['id']}'",f"UPDATE sponsor_reservations SET state='released',revision=revision+1,modeled_fee_spent_lamports=0 WHERE id='{s['id']}'",f"DELETE FROM sponsor_events WHERE reservation_id='{s['id']}'",f"DELETE FROM sponsor_requests WHERE organization_id='{o}'",f"DELETE FROM sponsor_policies WHERE organization_id='{o}'"]:assert sql(q,ok=False)!=0
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab','signer-fixture',capture=True).stdout.decode();assert all(v not in logs for v in iam.SECRETS if v),'credential leaked (value omitted)'
  assert sql("SELECT count(*) FROM pg_trigger WHERE tgname='m21_approval_fault'")=='0';assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('canonical independent fee sums, immutable obligation snapshots, negative retention guards and secret-free telemetry reconcile only modeled costs with zero real SOL or billing claims',accounting)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m21')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (ROOT/'.local/m21-fixtures.json').write_text(json.dumps({'owner':pay.private(owner),'auditor':pay.private(roles['auditor']),'organization_id':o,'customer':customer,'bindings':bindings,'wallet_ids':ids,'records':{k:v['id'] for k,v in records.items()}},indent=2)+'\n')
 rows=reservations(c,o);events={s['id']:c.call(root(o)+'/reservations/'+s['id']+'/events')['events'] for s in rows};(out/'sponsor-scenarios.json').write_text(json.dumps({'policies':c.call(root(o)+'/policies'),'usage':usage(c,o),'reservations':rows,'events':events,'samples':samples,'race':race,'signed_packets':packets,'actual_sol_spend_verified':False,'actual_rent_verified':False,'customer_principal_charged':False,'billing_enabled':False},indent=2)+'\n')
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M21','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'race':race,'actual_worker_crash':True,'separate_customer_provider_company_protocol_signatures':True,'actual_sol_spend_verified':False,'native_transactions_signed':0,'actual_payouts_verified':0,'customer_principal_charged':False,'billing_enabled':False,'live_broadcast':False},indent=2)+'\n');print(f'M21: {len(CHECKS)} fee sponsorship groups PASS; actual Solana fee-payer, rent and independent financial acceptance remain open.',flush=True)
if __name__=='__main__':main()
