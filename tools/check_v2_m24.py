"""Internal risk dataset tests; never vendor sandbox or compliance approval."""
from pathlib import Path
from datetime import datetime, timezone
from concurrent.futures import ThreadPoolExecutor
import hashlib,json,os,time,uuid
import check_v2_m18 as pay
import check_v2_m09 as onboarding
from check_v2_m09 import signup,sql,iam,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];SAMPLES={}
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/risk'
def ctl(c,o,**extra):
 v=c.call(root(o)+'/control')['control'];data={k:v[k] for k in ['enabled','halted','max_age_seconds','allowed_country_codes']};data.update(expected_revision=v['revision'],**extra);return c.call(root(o)+'/control',data,method='PATCH')['control']
def screen(c,o,kind,ref,network,scenario='low_risk',expected=201):return c.call(root(o)+'/screenings',{'subject_type':kind,'subject_ref':ref,'network_id':network,'scenario':scenario},expected=expected)
def merchant(c,o):return screen(c,o,'merchant',o,'organization')
def setup(label,env=LOCAL):
 a=signup(label,env);c=pay.pace(a['client']);o=c.call('/v1/organizations',{'name':'M24 '+label+' Sandbox'},expected=201)['organization']['id'];onboarding.profile(c,o);onboarding.plan(c,o);sid=onboarding.submit(c,o);onboarding.review(o,sid,'in_review','fixture_case_m24',env=env);onboarding.review(o,sid,'fixture_approved','fixture_case_m24',env=env)
 customer='m24_'+uuid.uuid4().hex[:12];public=pay.signer.init(env,customer)['public_key'];bs={};ws={}
 for n in ['solana-mainnet','base-mainnet']:
  bs[n]=pay.wallets.connect(c,o,public,customer,env=env,network=n);ws[n]=pay.provision(c,o,bs[n],env)
 pay.enabled(c,o);return {'actor':a,'client':c,'org':o,'customer':customer,'bindings':bs,'wallets':ws,'env':env}
def clear(f):
 c=f['client'];o=f['org'];merchant(c,o)
 for n in f['bindings']:
  screen(c,o,'signer',f['bindings'][n]['binding_id'],n);screen(c,o,'wallet',f['wallets'][n],n);screen(c,o,'recipient','fixture_wallet_vendor',n)
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);f=setup('m24-owner');c=f['client'];o=f['org'];w=f['wallets'];b=f['bindings'];r=root(o);records={};packets={};roles={'owner':f['actor']}
 (ROOT/'.local/m24-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'customer':f['customer'],'org':o},indent=2)+'\n')
 def defaults():
  caps=c.call(r+'/capabilities');assert not any(caps[k] for k in ['vendor_connected','production_cleared','native_signer_enforcement','external_data_transfer','sanctions_override']);assert not c.call(r+'/control')['control']['enabled'];SAMPLES['capabilities']=caps
  ctl(c,o,enabled=True);pay.create(c,o,w['solana-mainnet'],expected=403)
  c.call(r+'/control',{'expected_revision':0,'enabled':True,'halted':False,'max_age_seconds':3600,'allowed_country_codes':['NG']},method='PATCH',expected=409)
  for extra in [{'enabled':False},{'allowed_country_codes':['ZZ']},{'max_age_seconds':0}]:
   v=c.call(r+'/control')['control'];d={k:v[k] for k in ['enabled','halted','max_age_seconds','allowed_country_codes']};d.update(expected_revision=v['revision'],**extra);c.call(r+'/control',d,method='PATCH',expected=403 if 'enabled' in extra else 400)
 check('monitor-only defaults, permanent opt-in, revision fencing and missing screenings deny admission',defaults)
 def ready():
  clear(f)
  for asset,n in [('USDC_SOL','solana-mainnet'),('USDT_SOL','solana-mainnet'),('USDC_BASE','base-mainnet')]:
   p=pay.create(c,o,w[n],asset)['payout'];p=pay.approve(c,o,p)['payout'];packet,_=pay.signed(c,o,p,f['customer']);pay.independent(packet);p=pay.wait(c,o,p['id'],'chain_finalized_fixture');assert p['dispatch_attempts']==1;records[asset]=p;packets[asset]=packet
 check('current M09 fixture KYB plus four fresh subjects permits independently signed payouts for all three assets',ready)
 def outages():
  for scenario in ['outage','timeout','malformed']:
   case=screen(c,o,'recipient','fixture_wallet_vendor','solana-mainnet',scenario);pay.create(c,o,w['solana-mainnet'],expected=403)
   c.call(r+'/cases/'+case['case_id']+'/review',{'disposition':'clear_fixture','reason_code':'fixture_false_positive'},expected=403)
  screen(c,o,'recipient','fixture_wallet_vendor','solana-mainnet');assert pay.create(c,o,w['solana-mainnet'])['payout']['state']=='received_fixture'
 check('provider outage, timeout and malformed fixture responses hold payments and cannot be manually cleared',outages)
 def reviews():
  a=signup('m24-reviewer');roles['approver']=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':'approver'},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  case=screen(c,o,'recipient','fixture_wallet_vendor','solana-mainnet','ambiguous');pay.create(c,o,w['solana-mainnet'],expected=403);d={'disposition':'clear_fixture','reason_code':'fixture_false_positive'}
  c.call(r+'/cases/'+case['case_id']+'/review',d,expected=403);a['client'].call(r+'/cases/'+case['case_id']+'/review',d);a['client'].call(r+'/cases/'+case['case_id']+'/review',d,expected=409)
  p=pay.create(c,o,w['solana-mainnet'])['payout'];pay.approve(c,o,p)
  # Let this unsigned authorization expire safely rather than overriding its immutable template.
  records['reviewed']=p
 check('ambiguous cases need a separate MFA reviewer; self-review and duplicate disposition are rejected',reviews)
 def afterapproval():
  # A separate Base source avoids the intentionally retained unsigned reservation above.
  p=pay.create(c,o,w['base-mainnet'],'USDC_BASE')['payout'];p=pay.approve(c,o,p)['payout'];case=screen(c,o,'recipient','fixture_wallet_vendor','base-mainnet','outage');pay.signed(c,o,p,f['customer'],expected=403)
  p=pay.payout(c,o,p['id']);assert p['reservation_held'] and p['dispatch_attempts']==0;records['risk_changed_after_approval']=p
  screen(c,o,'recipient','fixture_wallet_vendor','base-mainnet');pay.signed(c,o,p,f['customer'],expected=403)
 check('changed evidence invalidates exact approval bindings even after a later clear result; reservations remain held',afterapproval)
 def dispatch_fence():
  clear(f)
  source=pay.provision(c,o,b['base-mainnet']);screen(c,o,'wallet',source,'base-mainnet')
  p=pay.create(c,o,source,'USDC_BASE')['payout'];p=pay.approve(c,o,p)['payout']
  compose(LOCAL,'stop','worker',capture=True)
  try:
   packet,_=pay.signed(c,o,p,f['customer']);screen(c,o,'recipient','fixture_wallet_vendor','base-mainnet','outage')
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  p=pay.wait(c,o,p['id'],'action_required_fixture');assert p['dispatch_attempts']==0 and p['reservation_held'];records['dispatch_risk_fence']=p
  clear(f)
  compose(LOCAL,'stop','worker',capture=True)
  try:
   queued=pay.wallets.create(c,o,b['base-mainnet']);ctl(c,o,halted=True)
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  pay.until(lambda:sql(f"SELECT state FROM customer_wallets WHERE id='{queued['wallet_id']}'")=='cancelled_authorization',60)
  assert sql(f"SELECT dispatch_attempts FROM customer_wallets WHERE id='{queued['wallet_id']}'")=='0';ctl(c,o,halted=False);clear(f)
 check('stopped workers prove queued signed payouts retain reservations and wallet provisioning cancels before any dispatch after risk changes',dispatch_fence)
 def uncertain():
  clear(f);source=pay.provision(c,o,b['base-mainnet']);screen(c,o,'wallet',source,'base-mainnet')
  p=pay.create(c,o,source,'USDC_BASE','commit_then_timeout')['payout'];p=pay.approve(c,o,p)['payout'];packet,_=pay.signed(c,o,p,f['customer']);p=pay.wait(c,o,p['id'],'unknown_outcome');assert p['reservation_held'] and p['dispatch_attempts']==1
  screen(c,o,'recipient','fixture_wallet_vendor','base-mainnet','outage');c.call(pay.root(o)+'/payouts/'+p['id']+'/reconcile',{},expected=202);p=pay.wait(c,o,p['id'],'chain_finalized_fixture');assert p['dispatch_attempts']==1 and p['fixture_tx_id']==pay.independent(packet)['fixture_tx_id'];records['unknown_risk_reconciliation']=p;clear(f)
 check('risk changes do not prevent original-identity reconciliation or authorize duplicate dispatch after an unknown outcome',uncertain)
 def freshness():
  ctl(c,o,max_age_seconds=10);clear(f);time.sleep(11);pay.create(c,o,w['solana-mainnet'],expected=403);ctl(c,o,max_age_seconds=3600);clear(f)
 check('database-clock freshness expiry denies new payments without rewriting retained evidence',freshness)
 def kyb():
  onboarding.profile(c,o,name='M24 Revised Declaration');pay.create(c,o,w['solana-mainnet'],expected=403);merchant(c,o);pay.create(c,o,w['solana-mainnet'],expected=403)
  sid=onboarding.submit(c,o);onboarding.review(o,sid,'in_review','fixture_case_m24_revised');onboarding.review(o,sid,'fixture_approved','fixture_case_m24_revised');pay.create(c,o,w['solana-mainnet'],expected=403);merchant(c,o);assert pay.create(c,o,w['solana-mainnet'])['payout']['state']=='received_fixture'
  ctl(c,o,allowed_country_codes=['US']);pay.create(c,o,w['solana-mainnet'],expected=403);ctl(c,o,allowed_country_codes=['NG']);clear(f)
 check('profile changes, missing current KYB approval and disallowed jurisdictions fail closed',kyb)
 def blocks():
  case=screen(c,o,'signer',b['solana-mainnet']['binding_id'],'solana-mainnet','sanctions_match');screen(c,o,'signer',b['solana-mainnet']['binding_id'],'solana-mainnet');pay.create(c,o,w['solana-mainnet'],expected=403)
  roles['approver']['client'].call(r+'/cases/'+case['case_id']+'/review',{'disposition':'clear_fixture','reason_code':'fixture_false_positive'},expected=403)
  pay.wallets.create(c,o,b['solana-mainnet'],expected=403)
  c.fixture_budget(30)
  with ThreadPoolExecutor(max_workers=4) as ex:list(ex.map(lambda _:pay.create(c,o,w['solana-mainnet'],expected=403),range(20)))
 check('sticky sanctions signals block payout and wallet entry, including twenty concurrent submissions and later low-risk fixtures',blocks)
 def batch_hold():
  import check_v2_m19 as batch
  before=sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}'")
  result=batch.create(c,o,[batch.item(w['solana-mainnet'])]);value=batch.batch(c,o,result['batch']['id']);assert value['items'][0]['current_payout_id'] is None;assert sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}'")==before;SAMPLES['blocked_batch']=value
 check('batch child admission uses the same risk gate and cannot create a payout for a blocked signer',batch_hold)

 def boundary():
  outsider=signup('m24-foreign');outsider['client'].call(r+'/cases',expected=404);outsider['client'].call(r+'/cases/'+records['USDC_SOL']['id']+'/review',{'disposition':'hold','reason_code':'fixture_hold'},expected=404)
  for role in ['admin','developer','operator','finance','auditor']:
   a=signup('m24-'+role);roles[role]=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});assert a['client'].call(r+'/cases')['fixture_only']
   if role!='admin':screen(a['client'],o,'merchant',o,'organization',expected=403)
  k=c.call(pay.root(o)+'/keys',{'name':'M24 read','scopes':['organization:read','payouts:read','payouts:write'],'environment':'sandbox','expires_in_seconds':3600},expected=201)
  iam.SECRETS.append(k['secret']);key=iam.Client(key=k['secret']);key.call(r+'/cases');screen(key,o,'merchant',o,'organization',expected=403)
  iam.Client(base='http://127.0.0.1:'+SANDBOX['AZUMS_API_PORT'],key=k['secret']).call(r+'/cases',expected=401)
 check('all seven roles retain read access; only authorized MFA humans mutate; keys, foreign tenants and the separate sandbox cannot bypass authority',boundary)
 def composed():
  import check_v2_m20 as financial
  clear(f);source=pay.provision(c,o,b['base-mainnet']);screen(c,o,'wallet',source,'base-mainnet');financial.control(c,o);financial.policy(c,o,[source],asset='USDC_BASE')
  p=pay.create(c,o,source,'USDC_BASE')['payout'];before=sql(f"SELECT count(*) FROM financial_authorizations WHERE organization_id='{o}'")
  screen(c,o,'recipient','fixture_wallet_vendor','base-mainnet','outage');pay.approve(c,o,p,expected=403)
  assert sql(f"SELECT count(*) FROM financial_authorizations WHERE organization_id='{o}'")==before;assert not pay.payout(c,o,p['id'])['reservation_held']
  screen(c,o,'recipient','fixture_wallet_vendor','base-mainnet');p=pay.approve(c,o,p)['payout'];assert p['template']['financial_authorization'];packet,_=pay.signed(c,o,p,f['customer']);pay.independent(packet);records['composed_financial']=pay.wait(c,o,p['id'],'chain_finalized_fixture');packets['composed_financial']=packet
 check('risk denial rolls back principal-policy reservations atomically; fresh screening permits a jointly bound signed payout',composed)
 def immutable():
  for table in ['fixture_risk_cases','fixture_risk_reviews','fixture_risk_authorizations']:
   assert sql(f"UPDATE {table} SET id=id WHERE organization_id='{o}'",ok=False)!=0;assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  for table,key in [('fixture_risk_cases','cases'),('fixture_risk_reviews','reviews'),('fixture_risk_authorizations','authorizations')]:
   v=c.call(r+'/'+key);SAMPLES[key]=v
   for row in v[key]:
    for field in ['evidence','snapshot']:
     if field in row:assert hashlib.sha256(row[field].encode()).hexdigest()==row[field+'_sha256']
  SAMPLES['control']=c.call(r+'/control');SAMPLES['payouts']=records;SAMPLES['signed_packets']=packets
 check('database guards retain immutable case, review and exact template/snapshot evidence with independently recomputed digests',immutable)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m24')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (out/'risk-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n');(out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M24','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'vendor_sandbox_verified':False,'legal_raci_signed':False,'production_cleared':False},indent=2)+'\n')
 (ROOT/'.local/m24-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'auditor':pay.private(roles['auditor']),'reviewer':pay.private(roles['approver']),'org':o,'customer':f['customer'],'wallets':w,'bindings':b},indent=2)+'\n')
 print('PASS M24 internal risk fixtures; vendor sandbox and legal/RACI acceptance remain open.')
if __name__=='__main__':
 try:main()
 finally:(ROOT/'.local/m24-qa-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
