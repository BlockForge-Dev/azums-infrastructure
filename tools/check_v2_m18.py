"""M18 DEVELOPMENT payout envelopes. Never signs/broadcasts native transactions."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,subprocess,threading,time,uuid
import check_v2_m11 as signer
import check_v2_m12 as wallets
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from check_v2_m17 import until
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return '/v1/organizations/'+o
def private(a):return {k:a[k] for k in ['email','password','seed','recovery','user_id']}
def payout(c,o,id):return c.call(root(o)+'/payouts/'+id)['payouts'][0]
def wait(c,o,id,state):return until(lambda:(v if (v:=payout(c,o,id))['state']==state else False),100)
def create(c,o,wallet,asset='USDC_SOL',scenario='success',amount='1000001',key=None,expected=201,extra=None):
 body={'wallet_id':wallet,'merchant_reference':'payout_'+uuid.uuid4().hex[:16],'asset_id':asset,'asset_version':'2026-11-12.1','recipient_reference':'fixture_wallet_vendor','amount_raw':amount,'max_fee_raw':'100000000000000','scenario':scenario};body.update(extra or {})
 return c.call(root(o)+'/payouts',body,headers={'Idempotency-Key':key or 'payout_'+uuid.uuid4().hex},expected=expected)
def approve(c,o,p,ttl=300,expected=200):return c.call(root(o)+'/payouts/'+p['id']+'/approve',{'expected_revision':p['revision'],'ttl_seconds':ttl},expected=expected)
def signed(c,o,p,customer,env=LOCAL,expected=200):
 packet=signer.complete(env,customer,p['template'],payout=True)
 return packet,c.call(root(o)+'/payouts/'+p['id']+'/signed',packet,expected=expected)
def provision(c,o,binding,env=LOCAL):
 id=wallets.create(c,o,binding)['wallet_id'];wallets.wait(c,o,id);return id
def enabled(c,o,paused=False):
 v=c.call(root(o)+'/payouts/control')['control'];return c.call(root(o)+'/payouts/control',{'expected_revision':v['revision'],'paused':paused},method='PATCH')['control']
def independent(packet,env=LOCAL,ok=True):
 public=(ROOT/env['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip()
 r=subprocess.run(['node','tools/verify_payout_fixture.cjs'],input=json.dumps({'packet':packet,'provider_public_key':public}).encode(),cwd=ROOT,capture_output=True)
 assert (r.returncode==0)==ok,'independent payout verifier result differs (payload omitted)'
 return json.loads(r.stdout) if ok else None
def pace(c):
 original=c.call;lock=threading.Lock();counter={'window':int(time.time()//60),'count':0}
 def budget(n=50,charge=False):
  while True:
   with lock:
    w=int(time.time()//60)
    if counter['window']!=w:counter.update(window=w,count=0)
    if counter['count']+n<235:
     if charge:counter['count']+=n
     return
   time.sleep(min(1,60-time.time()%60+.05))
 def call(path,*args,**kwargs):
  if path.startswith('/v1/organizations'):budget(1,True)
  return original(path,*args,**kwargs)
 c.call=call;c.fixture_budget=budget;return c
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX)
 owner=signup('m18-owner');c=pace(owner['client']);o=c.call('/v1/organizations',{'name':'M18 Payout Sandbox'},expected=201)['organization']['id'];r=root(o)
 outsider=signup('m18-foreign');f=outsider['client'];other=f.call('/v1/organizations',{'name':'M18 Foreign Tenant'},expected=201)['organization']['id']
 customer='m18_'+uuid.uuid4().hex[:12];public=signer.init(LOCAL,customer)['public_key'];bindings={};sources={};records={};packets={};roles={'owner':owner}
 def boundaries():
  assert c.call('/v1/system')['milestone'] in ['V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'];caps=c.call(r+'/payouts/capabilities');assert caps['assets']==['USDC_SOL','USDT_SOL','USDC_BASE'];assert not any(caps[k] for k in ['live_signing','live_broadcast','risk_cleared','financial_policy_certified','gas_sponsorship'])
  control=c.call(r+'/payouts/control')['control'];assert control['paused'];enabled(c,o);c.call(r+'/payouts/control',{'expected_revision':control['revision'],'paused':True},method='PATCH',expected=409)
  for n in ['solana-mainnet','base-mainnet']:bindings[n]=wallets.connect(c,o,public,customer,network=n);sources[n]=provision(c,o,bindings[n])
 check('exact three-asset scope, paused-by-default revisioned controls and separate customer-approved provisioned source wallets',boundaries)
 def validation():
  w=sources['solana-mainnet']
  for amount in ['0','01','1.2','1e6','-1','18446744073709551616']:create(c,o,w,amount=amount,expected=400)
  for extra in [{'amount_raw':1.5},{'recipient_reference':'0x1234'},{'private_key':'forbidden'},{'asset_id':'USDT_BASE'},{'asset_version':'unknown'},{'max_fee_raw':'1e6'},{'scenario':'live'}]:create(c,o,w,expected=400,extra=extra)
  create(c,o,w,'USDC_BASE',expected=400);create(c,o,str(uuid.uuid4()),expected=404)
 check('strict integer amounts, native fee caps, token versions, wallet/network matches and fixture-only references reject ambiguous or live inputs',validation)
 def admissions():
  body={'wallet_id':sources['solana-mainnet'],'merchant_reference':'race_'+uuid.uuid4().hex,'asset_id':'USDC_SOL','asset_version':'2026-11-12.1','recipient_reference':'fixture_wallet_vendor','amount_raw':'9007199254740993','max_fee_raw':'10000','scenario':'success'};key='race_'+uuid.uuid4().hex;c.fixture_budget(150)
  c.fixture_budget(100,True)
  # The first committed admission returns 201; exact concurrent replays return 200.
  def retry(_):
   # Each request uses its own opener to avoid mutable cookie processing across threads.
   client=iam.Client(base=c.base)
   for cookie in c.jar:client.jar.set_cookie(copy.copy(cookie))
   import urllib.request,urllib.error
   req=urllib.request.Request(c.base+r+'/payouts',data=json.dumps(body).encode(),headers={'Content-Type':'application/json','X-Azums-CSRF':'1','Idempotency-Key':key})
   try:response=client.opener.open(req,timeout=30)
   except urllib.error.HTTPError as e:response=e
   with response:assert response.status in [200,201];return json.load(response)['payout']
  with ThreadPoolExecutor(max_workers=16) as pool:values=list(pool.map(retry,range(100)))
  assert len({v['id'] for v in values})==1;records['race']=values[0]
  assert sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}' AND merchant_reference='{body['merchant_reference']}'")=='1'
  c.call(r+'/payouts',{**body,'amount_raw':'1'},headers={'Idempotency-Key':key},expected=409)
  c.call(r+'/payouts',body,headers={'Idempotency-Key':'other_'+uuid.uuid4().hex},expected=409)
 check('100 simultaneous actual HTTP admissions retain one immutable economic instruction and conflicting economics/reference reuse fail',admissions)
 def staged():
  p=records['race'];c.call(r+'/payouts/'+p['id']+'/signed',{},expected=400)
  p=approve(c,o,p)['payout'];records['race']=p;assert p['state']=='awaiting_customer_approval' and p['dispatch_attempts']==0 and p['reservation_held']
  approve(c,o,{**p,'revision':0},expected=409)
  assert sql(f"SELECT count(*) FROM payout_dispatches WHERE payout_id='{p['id']}'")=='0'
  q=create(c,o,p['wallet_id'])['payout'];approve(c,o,q,expected=409)
 check('revision-locked operator approval prepares an expiring immutable template and holds one source wallet without signing or submission',staged)
 def signatures():
  p=records['race'];packet=signer.complete(LOCAL,customer,p['template'],payout=True);proof=independent(packet);assert proof['fixture_tx_id'].startswith('fixture_payout_');packets['race']=packet
  for field,value in [('amount_raw','1'),('recipient_reference','fixture_wallet_attacker'),('max_fee_raw','20000'),('sequence',99),('control_revision',99),('environment','sandbox')]:
   bad=copy.deepcopy(packet);bad['proof']['template'][field]=value;independent(bad,ok=False);c.call(r+'/payouts/'+p['id']+'/signed',bad,expected=400);signer.provider(LOCAL,'/v1/payouts/sign',bad['proof'],expected=400)
  c.call(r+'/payouts/'+p['id']+'/signed',{**packet,'private_key':'forbidden'},expected=400)
  result=c.call(r+'/payouts/'+p['id']+'/signed',packet)['payout'];assert result['signed_sha256']==proof['signed_sha256'] and result['fixture_tx_id']==proof['fixture_tx_id']
  for _ in range(3):assert c.call(r+'/payouts/'+p['id']+'/signed',packet)['replayed']
  final=wait(c,o,p['id'],'chain_finalized_fixture');assert final['dispatch_attempts']==1 and not final['reservation_held'] and not final['actual_payout_verified'];records['race']=final
 check('independent Node/OpenSSL verifies customer/provider signatures and byte identity; economic, fee, sequence, environment and authority mutations fail',signatures)
 def assets():
  for asset,net in [('USDC_SOL','solana-mainnet'),('USDT_SOL','solana-mainnet'),('USDC_BASE','base-mainnet')]:
   amount='115792089237316195423570985008687907853269984665640564039457584007913129639935' if asset=='USDC_BASE' else '18446744073709551615'
   p=approve(c,o,create(c,o,sources[net],asset,amount=amount)['payout'])['payout'];packet,_=signed(c,o,p,customer);independent(packet);v=wait(c,o,p['id'],'chain_finalized_fixture');records[asset]=v;packets[asset]=packet
   assert v['amount_raw']==amount and v['evidence']['template']['amount_raw']==amount and v['dispatch_attempts']==1 and not v['financial_credit_created'];assert (p['template']['fixture_blockhash'] is None)==(net=='base-mainnet')
   history=c.call(r+'/payouts/'+p['id']+'/events')['events'];assert any(e['state']=='dispatching_fixture' for e in history)
 check('all three eligible assets reach modeled fixture finality with full u64/uint256 precision and explicit Solana blockhash versus Base sequence context',assets)
 def fees():
  p=create(c,o,sources['solana-mainnet'],extra={'max_fee_raw':'4999'})['payout'];assert p['state']=='fee_required_fixture' and not p['reservation_held'];approve(c,o,p,expected=409);records['fee']=p
 check('insufficient native fee cap remains a distinct non-signable instruction without silently reducing principal or sponsoring gas',fees)
 def expiry():
  c.fixture_budget(35);p=approve(c,o,create(c,o,sources['solana-mainnet'])['payout'],ttl=1)['payout'];wait(c,o,p['id'],'expired_fixture');signer.complete(LOCAL,customer,p['template'],payout=True,ok=False);assert payout(c,o,p['id'])['dispatch_attempts']==0;records['expired']=payout(c,o,p['id'])
 check('actual short approval expiry blocks external protocol signing and releases only an undispatched fixture reservation',expiry)
 def uncertain():
  p=approve(c,o,create(c,o,sources['solana-mainnet'],scenario='commit_then_timeout')['payout'])['payout'];packet,_=signed(c,o,p,customer);v=wait(c,o,p['id'],'unknown_outcome');assert v['reservation_held'] and v['dispatch_attempts']==1
  q=create(c,o,p['wallet_id'])['payout'];approve(c,o,q,expected=409)
  assert sql(f"SELECT count(*) FROM fixture_payout_chain WHERE payout_id='{p['id']}'")=='1';c.call(r+'/payouts/'+p['id']+'/reconcile',{},expected=202);v=wait(c,o,p['id'],'chain_finalized_fixture');assert v['fixture_tx_id']==independent(packet)['fixture_tx_id'] and v['dispatch_attempts']==1;records['timeout']=v
 check('actual HTTP timeout after fixture network commit stays unknown with reservation held until original-identity lookup resolves one submission',uncertain)
 def absent():
  p=approve(c,o,create(c,o,sources['solana-mainnet'],scenario='unavailable_before_submit')['payout'])['payout'];signed(c,o,p,customer);v=wait(c,o,p['id'],'unknown_outcome');c.call(r+'/payouts/'+p['id']+'/reconcile',{},expected=202);time.sleep(3);v=payout(c,o,p['id']);assert v['state']=='unknown_outcome' and v['dispatch_attempts']==1 and v['reservation_held'];assert sql(f"SELECT count(*) FROM fixture_payout_chain WHERE payout_id='{p['id']}'")=='0';records['absent']=v
 check('missing network record never proves failure or authorizes another submission; unresolved outcome keeps source reservation',absent)
 def outcomes():
  for scenario,state in [('failed','failed_confirmed_fixture'),('reorg','action_required_fixture'),('pending','submitted_fixture')]:
   w=provision(c,o,bindings['base-mainnet']);p=approve(c,o,create(c,o,w,'USDC_BASE',scenario)['payout'])['payout'];signed(c,o,p,customer);v=wait(c,o,p['id'],state);assert v['reservation_held']==(scenario!='failed');assert v['dispatch_attempts']==1;records[scenario]=v
 check('pending, confirmed failure and unfinalized reorg remain distinct with truthful reservation and recovery behavior',outcomes)
 def crash():
  w=provision(c,o,bindings['base-mainnet']);p=approve(c,o,create(c,o,w,'USDC_BASE','crash_after_dispatch')['payout'])['payout'];signed(c,o,p,customer);v=wait(c,o,p['id'],'unknown_outcome');assert v['dispatch_attempts']==1 and v['reservation_held'];assert sql(f"SELECT count(*) FROM payout_dispatches WHERE payout_id='{p['id']}'")=='1';assert sql(f"SELECT count(*) FROM fixture_payout_chain WHERE payout_id='{p['id']}'")=='0';c.call(r+'/payouts/'+p['id']+'/reconcile',{},expected=202);time.sleep(2);assert payout(c,o,p['id'])['state']=='unknown_outcome';records['crash']=v
 check('actual worker exit after durable dispatch is fenced; lease recovery keeps one dispatch identity and never blindly submits again',crash)
 def roles_check():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m18-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   rc=a['client'];rc.call(r+'/payouts');rc.call(r+'/payouts',{},expected=400 if role in ['owner','admin','developer','operator'] else 403)
   rc.call(r+'/payouts/'+records['race']['id']+'/approve',{},expected=400 if role in ['owner','admin','approver'] else 403)
  read=iam.Client(iam.key(c,o,['organization:read','payouts:read'])['secret']);read.call(r+'/payouts');read.call(r+'/payouts',{},expected=403)
  k=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(k['secret']);kc.call(r+'/payouts/'+records['race']['id']+'/approve',{},expected=403);c.call(r+'/keys/'+k['id'],{},method='DELETE');kc.call(r+'/payouts',expected=401)
 check('all seven roles, separate human approval authority, scoped keys and immediate key revocation protect the payout flow',roles_check)
 def queued_revocation():
  w=provision(c,o,bindings['base-mainnet']);k=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(k['secret']);p=approve(c,o,create(kc,o,w,'USDC_BASE')['payout'])['payout'];packet=signer.complete(LOCAL,customer,p['template'],payout=True)
  compose(LOCAL,'stop','worker',capture=True)
  try:
   kc.call(r+'/payouts/'+p['id']+'/signed',packet);c.call(r+'/keys/'+k['id'],{},method='DELETE')
  finally:compose(LOCAL,'up','-d','--scale','worker=2','worker',capture=True)
  v=wait(c,o,p['id'],'action_required_fixture');assert v['dispatch_attempts']==0 and v['reservation_held'];records['revoked']=v
 check('revoked creator API key is rechecked before durable dispatch and queued authority cannot become a network submission',queued_revocation)
 def isolation():
  for suffix in ['', '/events']:
   f.call(root(other)+'/payouts/'+records['race']['id']+suffix,expected=404)
  create(f,other,sources['base-mainnet'],'USDC_BASE',expected=404);f.call(r+'/payouts',expected=404)
  s=signup('m18-sandbox',SANDBOX);sc=s['client'];so=sc.call('/v1/organizations',{'name':'M18 Separate Sandbox'},expected=201)['organization']['id'];name='m18_'+uuid.uuid4().hex[:12];key=signer.init(SANDBOX,name)['public_key'];b=wallets.connect(sc,so,key,name,SANDBOX,network='base-mainnet');w=provision(sc,so,b,SANDBOX);enabled(sc,so);p=approve(sc,so,create(sc,so,w,'USDC_BASE')['payout'])['payout'];packet,_=signed(sc,so,p,name,SANDBOX);independent(packet,SANDBOX);wait(sc,so,p['id'],'chain_finalized_fixture');c.call(r+'/payouts/'+p['id'],expected=404)
 check('actual payout, wallet and event identifiers remain tenant-scoped; isolated sandbox completes its own customer-signed fixture flow',isolation)
 def controls():
  w=provision(c,o,bindings['base-mainnet']);p=approve(c,o,create(c,o,w,'USDC_BASE')['payout'])['payout'];packet=signer.complete(LOCAL,customer,p['template'],payout=True);enabled(c,o,True);c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);enabled(c,o,False);c.call(r+'/payouts/'+p['id']+'/signed',packet,expected=403);assert payout(c,o,p['id'])['dispatch_attempts']==0
 check('pause/control revisions invalidate prepared authority even after resuming; a stale signed envelope cannot bypass the new control revision',controls)
 def retention():
  p=records['race'];id=p['id'];events=c.call(r+'/payouts/'+id+'/events')['events']
  for e in events:assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'];assert not json.loads(e['payload'])['actual_payout_verified']
  for statement in [f"UPDATE payouts SET amount_raw='1' WHERE id='{id}'",f"UPDATE payouts SET template='{{}}' WHERE id='{id}'",f"UPDATE payouts SET signed_envelope='{{}}' WHERE id='{id}'",f"DELETE FROM payouts WHERE id='{id}'",f"UPDATE payout_events SET payload='{{}}' WHERE payout_id='{id}'",f"DELETE FROM payout_dispatches WHERE payout_id='{id}'",f"DELETE FROM fixture_payout_chain WHERE payout_id='{id}'"]:assert sql(statement,ok=False)!=0
  c.call(r+'/production/activate',{},expected=403);assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('immutable economics, approved templates, signed bytes, dispatches and event digests survive negative retention and production-bypass checks',retention)
 def telemetry():
  actions=[e['action'] for e in c.call(r+'/audit')['events']];assert 'payout.fixture_operator_approved' in actions and 'payout.fixture_signed_envelope_accepted' in actions
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab','signer-fixture',capture=True).stdout.decode();assert all(v not in logs for v in iam.SECRETS if v),'credential leaked (value omitted)'
 check('separate operator/signature audit attribution and credential-free service telemetry retain explicit fixture-only financial boundaries',telemetry)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m18')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (ROOT/'.local/m18-fixtures.json').write_text(json.dumps({'owner':private(owner),'auditor':private(roles['auditor']),'approver':private(roles['approver']),'organization_id':o,'customer':customer,'bindings':bindings,'sources':sources},indent=2)+'\n')
 samples=[{'scenario':name,'payout':payout(c,o,v['id']),'events':c.call(r+'/payouts/'+v['id']+'/events')['events']} for name,v in records.items()]
 (out/'payout-scenarios.json').write_text(json.dumps({'source_mode':'signed_development_envelope','scenarios':samples,'packets':packets,'actual_payouts_verified':0},indent=2)+'\n')
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M18','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'actual_native_transactions':0,'actual_payouts_verified':0,'financial_credits':0,'live_broadcast':False,'actual_worker_exit_after_dispatch':True,'actual_http_timeout_after_network_commit':True,'duplicate_admission_requests':100},indent=2)+'\n')
 print(f'M18: {len(CHECKS)} DEVELOPMENT payout groups PASS; actual signing, broadcast, chain verification and production gates remain open.',flush=True)
if __name__=='__main__':main()
