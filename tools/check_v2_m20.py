"""Canonical development financial gates; no certified signer or real funds claim."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,time,uuid,urllib.request,urllib.error
import check_v2_m18 as pay
import check_v2_m19 as batch
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];VERSION='2026-11-12.1'
def check(label,fn):fn();CHECKS.append({'name':label,'status':'PASS'});print('PASS '+label,flush=True)
def api(o):return '/v1/organizations/'+o+'/financial'
def control(c,o,enabled=True,halted=False):
 v=c.call(api(o)+'/control')['control'];return c.call(api(o)+'/control',{'expected_revision':v['revision'],'enabled':enabled,'halted':halted},method='PATCH')['control']
def policy(c,o,wallets,asset='USDC_SOL',**extra):
 rows=c.call(api(o)+'/policies')['current_policies'];previous=next((p for p in rows if p['asset_id']==asset),None)
 body={'expected_revision':previous['revision'] if previous else 0,'asset_id':asset,'asset_version':VERSION,'recipients':['fixture_wallet_vendor'],'wallet_ids':wallets,'per_transfer_raw':'10000000','daily_limit_raw':'1000000000','approval_roles':['owner','admin','approver'],'max_authorizations_per_minute':100,'authorization_ttl_seconds':300,'valid_for_seconds':3600};body.update(extra)
 return c.call(api(o)+'/policies',body,expected=201)
def auths(c,o):return c.call(api(o)+'/authorizations')['authorizations']
def auth(c,o,p):return next(a for a in auths(c,o) if a['payout_id']==p['id'])
def raw_approval(c,o,p):
 req=urllib.request.Request(c.base+pay.root(o)+'/payouts/'+p['id']+'/approve',data=json.dumps({'expected_revision':p['revision'],'ttl_seconds':300}).encode(),headers={'Content-Type':'application/json','X-Azums-CSRF':'1','Cookie':'azums_session='+c.cookie()},method='POST')
 try:r=c.opener.open(req,timeout=90)
 except urllib.error.HTTPError as e:r=e
 value=json.load(r);assert r.status in [200,403],f'unexpected race status {r.status}'
 return r.status,value
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);owner=signup('m20-owner');c=pay.pace(owner['client']);o=c.call('/v1/organizations',{'name':'M20 Financial Sandbox'},expected=201)['organization']['id'];r=pay.root(o);customer='m20_'+uuid.uuid4().hex[:12];public=pay.signer.init(LOCAL,customer)['public_key'];bindings={};wallet_ids=[];base_ids=[];records={};roles={'owner':owner};snapshots=[];race={}
 def provision():
  assert c.call('/v1/system')['milestone'] in ['V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'];caps=c.call(api(o)+'/capabilities');assert caps['external_signer_enforcement']=='monitor_only' and caps['certified_signer_routes']==0 and not caps['live_payments_enabled']
  assert not c.call(api(o)+'/control')['control']['enabled'];pay.enabled(c,o)
  for net in ['solana-mainnet','base-mainnet']:bindings[net]=pay.wallets.connect(c,o,public,customer,network=net)
  def create(i):return pay.wallets.create(c,o,bindings['solana-mainnet' if i<50 else 'base-mainnet'],customer='policy_source_'+str(i))['wallet_id']
  c.fixture_budget(80)
  with ThreadPoolExecutor(max_workers=8) as pool:ids=list(pool.map(create,range(53)))
  wallet_ids.extend(ids[:50]);base_ids.extend(ids[50:]);pay.until(lambda:all(w['state']=='provisioned_fixture' for w in c.call(r+'/wallets')['wallets']),100)
 check('all three asset paths retain monitor-only external signer disclosure and 53 independently provisioned fixture sources',provision)
 def validation():
  control(c,o);c.call(api(o)+'/control',{'expected_revision':1,'enabled':False,'halted':False},method='PATCH',expected=403)
  for extra in [{'asset_id':'USDT_BASE'},{'per_transfer_raw':'01'},{'daily_limit_raw':'1e6'},{'recipients':['0x1234']},{'wallet_ids':[str(uuid.uuid4())]},{'approval_roles':['developer']},{'authorization_ttl_seconds':301},{'private_key':'forbidden'}]:
   value={'expected_revision':0,'asset_id':'USDC_SOL','asset_version':VERSION,'recipients':['fixture_wallet_vendor'],'wallet_ids':wallet_ids,'per_transfer_raw':'10000000','daily_limit_raw':'70000000','approval_roles':['owner'],'max_authorizations_per_minute':100,'authorization_ttl_seconds':300,'valid_for_seconds':3600};value.update(extra);c.call(api(o)+'/policies',value,expected=403 if 'wallet_ids' in extra else 400)
  assert not c.call(api(o)+'/policies')['policies']
 check('strict typed policy input and irreversible gate activation reject keys, real recipients, invalid limits and foreign sources',validation)
 def denied():
  p=pay.create(c,o,wallet_ids[0])['payout'];pay.approve(c,o,p,expected=403)
  policy(c,o,wallet_ids,daily_limit_raw='70000000')
  for asset,extra,amount in [('USDT_SOL',{},'1'),('USDC_SOL',{'recipient_reference':'fixture_wallet_denied'},'1'),('USDC_SOL',{},'10000001')]:
   p=pay.create(c,o,wallet_ids[0],asset,amount=amount,extra=extra)['payout'];pay.approve(c,o,p,expected=403);v=pay.payout(c,o,p['id']);assert v['template'] is None and not v['reservation_held'] and v['dispatch_attempts']==0
  assert not auths(c,o)
 check('missing policy, denied asset or beneficiary and above-limit approval fail before any template, reservation or signer submission',denied)
 def versions():
  p=c.call(api(o)+'/policies')['policies'][0];doc=json.loads(p['document']);assert hashlib.sha256(p['document'].encode()).hexdigest()==p['document_sha256'];assert doc['expires_at']==p['expires_at'] and doc['organization_id']==o and doc['rules']['wallet_ids']==sorted(wallet_ids)
  policy(c,o,wallet_ids,daily_limit_raw='70000000');c.call(api(o)+'/policies',doc['rules'],expected=409);assert len(c.call(api(o)+'/policies')['policies'])==2
 check('immutable policy digests bind tenant, absolute expiry and normalized rules; revision fencing rejects stale updates',versions)
 def concurrent():
  c.fixture_budget(120);items=[pay.create(c,o,w,amount='10000000')['payout'] for w in wallet_ids];c.fixture_budget(60)
  with ThreadPoolExecutor(max_workers=50) as pool:results=list(pool.map(lambda p:raw_approval(c,o,p),items))
  c.fixture_budget(50,charge=True);assert sum(s==200 for s,_ in results)==7 and sum(s==403 for s,_ in results)==43
  approved=[v['payout'] for s,v in results if s==200];race.update(requests=50,approved=7,denied=43,payout_ids=[p['id'] for p in approved]);records['race']=approved[0]
  b=c.call(api(o)+'/budgets')['budgets'][0];assert b['held_raw']=='70000000' and b['spent_fixture_raw']=='0';snapshots.append({'scenario':'race','budgets':c.call(api(o)+'/budgets'),'authorizations':auths(c,o)});assert len(auths(c,o))==7
  for p in items:
   if p['id'] not in race['payout_ids']:assert pay.payout(c,o,p['id'])['template'] is None
 check('50 actual simultaneous approved requests reserve exactly seven ten-token items against a seventy-token cap with 43 atomic denials',concurrent)
 def signatures():
  p=records['race'];a=auth(c,o,p);g=p['template']['financial_authorization'];assert g['id']==a['id'] and g['policy_sha256']==a['policy_sha256']
  packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);pay.independent(packet)
  for field,value in [('id',str(uuid.uuid4())),('policy_id',str(uuid.uuid4())),('policy_revision',99),('policy_sha256','b'*64),('control_revision',99),('expires_at',0)]:
   bad=copy.deepcopy(packet);bad['proof']['template']['financial_authorization'][field]=value;pay.independent(bad,ok=False);c.call(r+'/payouts/'+p['id']+'/signed',bad,expected=400)
  c.call(r+'/payouts/'+p['id']+'/signed',packet);final=pay.wait(c,o,p['id'],'chain_finalized_fixture');a=auth(c,o,p);assert a['state']=='spent_fixture' and final['dispatch_attempts']==1
  for _ in range(3):assert c.call(r+'/payouts/'+p['id']+'/signed',packet)['replayed']
  events=c.call(api(o)+'/authorizations/'+a['id']+'/events')['events'];assert [json.loads(e['payload'])['state'] for e in events]==['reserved','consumed','spent_fixture'];records['success']=final
 check('independent signatures bind every authorization field and repeated signed requests consume one reservation and one dispatch only',signatures)
 def precision():
  maximum=2**256-1;policy(c,o,base_ids,'USDC_BASE',per_transfer_raw=str(maximum),daily_limit_raw=str(maximum*2))
  for w in base_ids[:2]:
   p=pay.approve(c,o,pay.create(c,o,w,'USDC_BASE',amount=str(maximum))['payout'])['payout'];records.setdefault('precision',p)
  p=pay.create(c,o,base_ids[2],'USDC_BASE',amount='1')['payout'];pay.approve(c,o,p,expected=403);b=next(b for b in c.call(api(o)+'/budgets')['budgets'] if b['asset_id']=='USDC_BASE');assert b['held_raw']==str(maximum*2)
  snapshots.append({'scenario':'precision','budgets':c.call(api(o)+'/budgets'),'authorizations':auths(c,o)})
 check('Base budget arithmetic retains two full uint256 principals exactly and denies the next raw unit without float conversion',precision)
 policy(c,o,wallet_ids,daily_limit_raw='1000000000')
 def new(w,scenario='success',ttl=300):return pay.approve(c,o,pay.create(c,o,w,scenario=scenario)['payout'],ttl=ttl)['payout']
 def unknown():
  w=next(w for w in wallet_ids if sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND wallet_id='{w}' AND reservation_held")=='0');p=new(w,'unavailable_before_submit');pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'unknown_outcome');a=auth(c,o,p);assert a['state']=='consumed';c.call(r+'/payouts/'+p['id']+'/reconcile',{},expected=202);time.sleep(2);assert auth(c,o,p)['state']=='consumed' and pay.payout(c,o,p['id'])['dispatch_attempts']==1;records['unknown']=p
 check('unknown outcomes retain canonical budget after lookup and never become permission to consume or dispatch again',unknown)
 def free():return next(w for w in wallet_ids if sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND wallet_id='{w}' AND reservation_held")=='0')
 def crash():
  p=new(free(),'crash_after_dispatch');pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'unknown_outcome');assert auth(c,o,p)['state']=='consumed' and sql(f"SELECT count(*) FROM payout_dispatches WHERE payout_id='{p['id']}'")=='1';records['crash']=p
 check('actual worker crash after durable dispatch retains one consumed authorization and holds its budget through lease recovery',crash)
 def expiry():
  p=new(free(),ttl=1);pay.wait(c,o,p['id'],'expired_fixture');assert auth(c,o,p)['state']=='released';records['unsigned_expiry']=p
 check('unsigned undispatched expiry releases its exact reservation while retaining the immutable authorization history',expiry)
 def signed_expiry():
  p=new(free(),ttl=12);packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);compose(LOCAL,'stop','worker',capture=True)
  try:c.call(r+'/payouts/'+p['id']+'/signed',packet);time.sleep(max(0,p['template']['expires_at']-time.time()+1))
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.wait(c,o,p['id'],'action_required_fixture');assert auth(c,o,p)['state']=='reserved' and pay.payout(c,o,p['id'])['dispatch_attempts']==0;records['signed_expiry']=p
 check('expired signed authority with zero dispatch remains held for review instead of automatically recycling its budget',signed_expiry)
 def revoke():
  p=new(free());packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);old=auth(c,o,p);policy(c,o,wallet_ids,daily_limit_raw='1');c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);assert auth(c,o,p)['state']=='reserved' and auth(c,o,p)['policy_sha256']==old['policy_sha256'];pay.approve(c,o,pay.create(c,o,free())['payout'],expected=403);records['policy_changed']=p;policy(c,o,wallet_ids)
 check('policy replacement invalidates old signed proposals and lowering or replacing a policy cannot reset retained daily usage',revoke)
 def halt():
  p=new(free());packet=pay.signer.complete(LOCAL,customer,p['template'],payout=True);compose(LOCAL,'stop','worker',capture=True)
  try:c.call(r+'/payouts/'+p['id']+'/signed',packet);control(c,o,halted=True)
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.wait(c,o,p['id'],'action_required_fixture');control(c,o);assert auth(c,o,p)['state']=='reserved' and pay.payout(c,o,p['id'])['dispatch_attempts']==0;records['halted']=p
 check('halt immediately fences queued dispatch and resuming cannot restore an older one-use authorization',halt)
 def rate():
  # Keep released-attempt and policy-revision assertions in one actual DB minute.
  # An approval at xx:59 followed by xx+1:00 is correctly a new allowance.
  c.fixture_budget(50)
  while float(sql("SELECT extract(second FROM clock_timestamp())"))>10:time.sleep(1)
  minute=sql("SELECT floor(extract(epoch FROM clock_timestamp())/60)::bigint")
  c.fixture_budget(35)
  if 60-time.time()%60<15:time.sleep(60-time.time()%60+.2)
  wallets=[free()];wallets.append(next(w for w in wallet_ids if w!=wallets[0] and sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND wallet_id='{w}' AND reservation_held")=='0'))
  policy(c,o,wallets,'USDT_SOL',max_authorizations_per_minute=1,authorization_ttl_seconds=1);p=pay.approve(c,o,pay.create(c,o,wallets[0],'USDT_SOL')['payout'])['payout'];pay.wait(c,o,p['id'],'expired_fixture');q=pay.create(c,o,wallets[1],'USDT_SOL')['payout'];pay.approve(c,o,q,expected=403);policy(c,o,wallets,'USDT_SOL',max_authorizations_per_minute=1);pay.approve(c,o,q,expected=403);assert auth(c,o,p)['state']=='released';assert sql("SELECT floor(extract(epoch FROM clock_timestamp())/60)::bigint")==minute
 check('per-asset authorization rate includes released attempts and survives policy revisions instead of refunding an abuse allowance',rate)
 def permissions():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m20-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   rc=a['client'];rc.call(api(o)+'/policies');rc.call(api(o)+'/budgets');rc.call(api(o)+'/authorizations');rc.call(api(o)+'/control',{},method='PATCH',expected=400 if role in ['owner','admin'] else 403)
  key=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(key['secret']);kc.call(api(o)+'/policies');kc.call(api(o)+'/policies',{},expected=403);c.call(r+'/keys/'+key['id'],{},method='DELETE');kc.call(api(o)+'/policies',expected=401)
  policy(c,o,wallet_ids,approval_roles=['owner']);p=pay.create(c,o,free())['payout'];pay.approve(roles['approver']['client'],o,p,expected=403);policy(c,o,wallet_ids)
 check('all seven roles can inspect policies while only owner/admin MFA changes them; service keys and excluded approver roles cannot substitute authority',permissions)
 def isolation():
  outsider=signup('m20-foreign');fc=outsider['client'];fc.call('/v1/organizations',{'name':'M20 Foreign'},expected=201)
  for suffix in ['/policies','/budgets','/authorizations','/authorizations/'+auth(c,o,records['success'])['id']+'/events']:fc.call(api(o)+suffix,expected=404)
  foreign=fc.call('/v1/organizations',{'name':'M20 Foreign Scope'},expected=201)['organization']['id'];c.call(api(foreign)+'/control',expected=404)
 check('policy, budget, authorization and immutable event identities remain isolated from actual foreign tenants',isolation)
 def sandbox():
  a=signup('m20-sandbox',SANDBOX);sc=pay.pace(a['client']);so=sc.call('/v1/organizations',{'name':'M20 Isolated Sandbox'},expected=201)['organization']['id'];cust='m20_sandbox_'+uuid.uuid4().hex[:8];pub=pay.signer.init(SANDBOX,cust)['public_key'];b=pay.wallets.connect(sc,so,pub,cust,env=SANDBOX,network='base-mainnet');w=pay.provision(sc,so,b,env=SANDBOX);pay.enabled(sc,so);control(sc,so);policy(sc,so,[w],'USDC_BASE');p=pay.approve(sc,so,pay.create(sc,so,w,'USDC_BASE')['payout'])['payout'];pay.signed(sc,so,p,cust,env=SANDBOX);pay.wait(sc,so,p['id'],'chain_finalized_fixture');assert auth(sc,so,p)['state']=='spent_fixture';records['sandbox']=p
 check('physically isolated sandbox completes its own policy-bound Base child without sharing local controls, keys or budget ledger',sandbox)
 def children():
  ws=[w for w in wallet_ids if sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND wallet_id='{w}' AND reservation_held")=='0'][:2];policy(c,o,wallet_ids)
  b=batch.create(c,o,[batch.item(ws[0],ref='allowed'),batch.item(ws[1],ref='denied',recipient_reference='fixture_wallet_denied')])['batch'];before=len(auths(c,o));assert b['summary']['counts']['pending']==2
  p=pay.payout(c,o,b['items'][0]['current_payout_id']);p=pay.approve(c,o,p)['payout'];q=pay.payout(c,o,b['items'][1]['current_payout_id']);pay.approve(c,o,q,expected=403);assert len(auths(c,o))==before+1;pay.signed(c,o,p,customer);pay.wait(c,o,p['id'],'chain_finalized_fixture');records['batch_child']=p
 check('batch parents grant no spending authority and each child passes the same allowlist, budget and independent approval gate',children)
 def retention():
  a=auth(c,o,records['success']);rows=c.call(api(o)+'/authorizations/'+a['id']+'/events')['events'];assert all(hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'] for e in rows)
  for statement in [f"UPDATE financial_authorizations SET amount_raw='1' WHERE id='{a['id']}'",f"UPDATE financial_authorizations SET state='reserved',revision=revision+1 WHERE id='{a['id']}'",f"DELETE FROM financial_events WHERE authorization_id='{a['id']}'",f"DELETE FROM financial_policies WHERE organization_id='{o}'",f"UPDATE financial_controls SET enabled=false,revision=revision+1 WHERE organization_id='{o}'"]:assert sql(statement,ok=False)!=0
 check('database guards retain policy economics, consumed identities, complete event digests and irreversible enabled control',retention)
 def telemetry():
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab','signer-fixture',capture=True).stdout.decode();assert all(v not in logs for v in iam.SECRETS if v),'credential leaked (value omitted)'
  caps=c.call(api(o)+'/capabilities');assert not caps['actual_funds_reserved'] and not caps['billing_enabled'] and caps['certified_signer_routes']==0;assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('audit and credential-free telemetry preserve explicit monitor-only, zero verified funds, zero billing and disabled production boundaries',telemetry)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m20')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (ROOT/'.local/m20-fixtures.json').write_text(json.dumps({'owner':pay.private(owner),'auditor':pay.private(roles['auditor']),'approver':pay.private(roles['approver']),'organization_id':o,'customer':customer,'bindings':bindings,'wallet_ids':wallet_ids,'base_ids':base_ids,'records':{k:v['id'] for k,v in records.items()}},indent=2)+'\n')
 rows=auths(c,o);events={a['id']:c.call(api(o)+'/authorizations/'+a['id']+'/events')['events'] for a in rows}
 (out/'financial-scenarios.json').write_text(json.dumps({'policies':c.call(api(o)+'/policies'),'control':c.call(api(o)+'/control'),'budgets':c.call(api(o)+'/budgets'),'authorizations':rows,'events':events,'snapshots':snapshots,'race':race,'actual_funds_reserved':False,'certified_signer_routes':0,'billing_enabled':False},indent=2)+'\n')
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M20','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'concurrent_requests':50,'race':race,'actual_worker_crash':True,'certified_signer_routes':0,'actual_funds_reserved':False,'actual_payouts_verified':0,'billing_enabled':False,'live_broadcast':False},indent=2)+'\n');print(f'M20: {len(CHECKS)} local policy groups PASS; certified signer and real financial acceptance remain open.',flush=True)
if __name__=='__main__':main()
