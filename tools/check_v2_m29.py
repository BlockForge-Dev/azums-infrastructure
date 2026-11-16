"""Exact fixture infrastructure billing; never an approved tariff or real PSP."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction
import copy,hashlib,hmac,json,os,time,uuid,urllib.request,urllib.error
import check_v2_m28 as recovery
import check_v2_m27 as receipts
import check_v2_m26 as outcomes
import check_v2_m25 as cctp
import check_v2_m23 as sweep
import check_v2_m24 as risk
import check_v2_m21 as sponsor
import check_v2_m22 as base_sponsor
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
pay=outcomes.pay;checkout=outcomes.checkout;deposits=checkout.collections;sol=checkout.sol
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];SAMPLES={'wires':[],'invoices':[],'replays':[],'sources':{},'callbacks':[]};FIXTURES={}
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/billing'
def api(f,suffix,body=None,expected=200,method=None,headers=None):
 path=root(f['org'])+'/'+suffix;r=f['client'].call(path,body,expected=expected,method=method,headers=headers)
 if expected<300:SAMPLES['wires'].append({'path':path,'method':(method or ('GET' if body is None else 'POST')).lower(),'request':body,'response':r})
 return r
def sub(f):return api(f,'subscription')
def change(f,price='fixture_standard_v2',tax='fixture_tax_zero_v1'):
 return api(f,'subscription',{'expected_revision':sub(f)['revision'],'price_version':price,'tax_version':tax},method='PUT')
def invoice(f,id):return api(f,'invoices/'+id)['invoice']
def close(f,key=None,body=None,expected=201):
 return api(f,'invoices',body or {'expected_revision':sub(f)['revision'],'month_start_ms':sub(f)['month_start_ms']},expected=expected,headers={'Idempotency-Key':key or 'invoice_'+uuid.uuid4().hex})
def reconcile(f):api(f,'reconcile',{});return api(f,'usage')['usage']
def payout(f,scenario='success',asset='USDC_SOL'):
 return outcomes.payout(f,asset=asset,scenario=scenario)
def until(fn):return checkout.until(fn)
def wait_attempt(f,id,state):
 def read():
  v=invoice(f,id)
  return v if v['collection_attempts'] and v['collection_attempts'][-1]['state']==state else None
 return until(read)
def collect(f,t,scenario='success',expected=201,key=None):return api(f,'invoices/'+t['id']+'/collections',{'expected_revision':t['revision'],'scenario':scenario},expected=expected,headers={'Idempotency-Key':key or 'collect_'+uuid.uuid4().hex})
def credit(f,t,amount='1',tax='0',expected=201,key=None):return api(f,'invoices/'+t['id']+'/credits',{'expected_revision':t['revision'],'amount_minor':amount,'tax_minor':tax,'reason':'Test infrastructure fee adjustment, never customer tokens'},expected=expected,headers={'Idempotency-Key':key or 'credit_'+uuid.uuid4().hex})
def pause_workers(env=LOCAL):recovery.pause_workers(env)
def resume_workers(env=LOCAL):recovery.resume_workers(env)
def round_fraction(n,d):return (2*n+d)//(2*d)
def independent(t,previous=()):
 raw=t['document'];doc=json.loads(raw);assert hashlib.sha256(raw.encode()).hexdigest()==t['document_sha256'];assert doc['production_invoice'] is False and doc['customer_principal_used'] is False and doc['finance_approved'] is False
 old={}
 for p in previous:
  for line in json.loads(p['document'])['lines']:
   if line['kind']=='subscription':
    x=old.setdefault(line['subscription_id'],[0,0,0]);x[0]+=int(line['gross_minor']);x[1]+=int(line['discount_minor']);x[2]+=int(line['tax_minor'])
 totals=[0,0,0,0]
 for line in doc['lines']:
  policy=line['policy'];assert policy['commercial_approval'] is False and policy['currency']=='USD' and line['price_version']==policy['price_version'] and line['tax_version']==policy['tax_version'];assert line['source_id'] and line['source_kind']
  if line['kind']=='usage':
   g=int(line['unit_minor'])*(int(line['quantity'])-line['included_quantity']);d=round_fraction(g*policy['discount_bps'],10000);tax=round_fraction((g-d)*policy['tax_bps'],10000)
   assert line['usage_event_id'] and line['source']['id']==line['source_id']
  else:
   p=line['proration'];cg=round_fraction(int(policy['base_minor'])*(p['duration_ms']),p['month_duration_ms']);cd=round_fraction(cg*policy['discount_bps'],10000);ct=round_fraction((cg-cd)*policy['tax_bps'],10000);prev=old.get(line['subscription_id'],[0,0,0]);g,d,tax=cg-prev[0],cd-prev[1],ct-prev[2]
  vals=[g,d,tax,g-d+tax];assert vals==[int(line[k]) for k in ['gross_minor','discount_minor','tax_minor','total_minor']]
  totals=[a+b for a,b in zip(totals,vals)]
 assert totals==[int(doc[k]) for k in ['gross_minor','discount_minor','tax_minor','total_minor']];assert doc['pass_through_minor']=='0';SAMPLES['invoices'].append({'invoice':t,'independent_minor_units':'PASS','previous_invoice_ids':[p['id'] for p in previous]});return doc
def balanced(f):
 entries=api(f,'ledger')['entries'];groups={}
 for e in entries:assert e['currency']=='USD' and isinstance(e['amount_minor'],str);groups[e['journal_id']]=groups.get(e['journal_id'],0)+(1 if e['direction']=='DEBIT' else -1)*int(e['amount_minor'])
 assert groups and set(groups.values())=={0};return entries
def signed_callback(f,doc,expected=200,at=None,wrong=False):
 at=int(time.time()) if at is None else at;raw=json.dumps(doc,separators=(',',':'),ensure_ascii=False).encode();secret=(ROOT/f['env']['AZUMS_SECRET_DIRECTORY']/'billing_psp_key').read_text(encoding='utf-8').strip();key=bytes.fromhex(secret);tag=hmac.new(key,b'azums-fixture-psp-callback-v1\n'+str(at).encode()+b'\n'+raw,hashlib.sha256).hexdigest();tag='00'*32 if wrong else tag
 req=urllib.request.Request(f['client'].base+'/v1/billing/provider-callback',data=raw,headers={'Content-Type':'application/json','X-Azums-PSP-Timestamp':str(at),'X-Azums-PSP-Signature':tag},method='POST');opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
 try:response=opener.open(req,timeout=20)
 except urllib.error.HTTPError as e:response=e
 with response:
  code=response.status;r=json.load(response);assert code==expected,f'provider callback status {code}, expected {expected}';assert r['request_id']==response.headers['x-request-id']
 if expected==200:SAMPLES['callbacks'].append({'document':doc,'response':r})
 return r
def raw_race(f,body,key):
 req=urllib.request.Request(f['client'].base+pay.root(f['org'])+'/payouts',data=json.dumps(body).encode(),headers={'Content-Type':'application/json','X-Azums-CSRF':'1','Cookie':'azums_session='+f['client'].cookie(),'Idempotency-Key':key},method='POST');opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
 try:r=opener.open(req,timeout=35)
 except urllib.error.HTTPError as e:r=e
 with r:return r.status,json.load(r)
def new_fee(f):payout(f);reconcile(f);t=close(f)['invoice'];assert int(t['outstanding_minor'])>0;return t
def main():
 wait_ready(LOCAL);f=outcomes.setup('m29-owner');c=f['client'];o=f['org'];records={};roles={'owner':f['actor']};all_closed=[]
 FIXTURES.update(owner=pay.private(f['actor']),org=o,customer=f['customer'],bindings=f['bindings'],wallets=f['wallets'])
 def defaults():
  caps=api(f,'capabilities');assert caps['authenticated_fixture_psp'] and caps['recovery_and_exports_during_delinquency'] and all(caps[k] is False for k in ['production_invoices','actual_provider_connected','customer_principal_used','finance_approved']);catalog=api(f,'catalog');assert not catalog['commercial_prices_approved'];s=sub(f);assert s['policy']['price_version']=='sandbox_free_v1' and s['policy']['base_minor']=='0';assert all(x=='0' for x in s['policy']['rates'].values())
  for extra in [{'price_version':'commercial_live'},{'tax_version':'real_tax_override'},{'production_invoice':True}]:
   v={'expected_revision':s['revision'],'price_version':'sandbox_free_v1','tax_version':'fixture_tax_zero_v1',**extra};api(f,'subscription',v,method='PUT',expected=400)
 check('free sandbox, explicit illustrative versions, isolated receivable ledger and strict production/price boundaries',defaults)
 def historical_rates():
  change(f,'fixture_standard_v1','fixture_tax_750_v1');ids=[]
  for _ in range(3):ids.append(payout(f)['id'])
  u=reconcile(f);rows=[json.loads(x['document']) for x in u if json.loads(x['document'])['meter']=='payout'];assert len(rows)==3 and all(x['policy']['price_version']=='fixture_standard_v1' for x in rows);assert sorted(x['included_quantity'] for x in rows)==[0,1,1];records['old_usage']=copy.deepcopy(u);records['first_usage']=next(x for x in u if json.loads(x['document'])['meter']=='payout');records['payout_ids']=ids
 check('canonical finalized payouts receive unique source IDs, exact policy snapshots and one shared monthly meter allowance',historical_rates)
 def repricing():
  change(f,'fixture_standard_v2');p=payout(f);u=reconcile(f);old={x['id']:x for x in records['old_usage']};assert all(x==old[x['id']] for x in u if x['id'] in old);v=next(json.loads(x['document']) for x in u if json.loads(x['document'])['source_id']==p['id']);assert v['policy']['price_version']=='fixture_standard_v2' and v['unit_minor']=='40' and v['included_quantity']==0;records['new_payout']=p
 check('mid-cycle price/tax change affects future recognition only and does not reset earlier included units',repricing)
 def replay():
  before=api(f,'usage')['usage'];old=records['first_usage'];r=api(f,'replay',{'usage_event_id':old['id'],'replay_count':10000});after=api(f,'usage')['usage'];assert r['inserted']==0 and before==after;SAMPLES['replays'].append({'logical_usage_event_id':old['id'],'repeated_events':10000,'inserted':0,'before':before,'after':after})
 check('10000 retained canonical event replays preserve identical usage, source prices and eligible charge count',replay)
 def source_scope():
  p=recovery.fresh_payout(f,'commit_then_timeout');pay.wait(c,o,p['id'],'unknown_outcome');records['unknown_payout']=p;case=recovery.create(f,'payout',p['id']);records['recovery_case']=case
  collection=outcomes.fresh_collection(f,'m29-checkout');order=checkout.create(c,o,collection)['order'];checkout.feed(c,o,collection);checkout.until(lambda:checkout.order(c,o,order['id'])['state']=='paid_fixture')
  obligation=outcomes.ack(f,outcomes.allocation(f,outcomes.create(f),[('payout',records['payout_ids'][0],'1000001')]));r=receipts.create(f,obligation);receipts.wait(f,r['id'])
  u=reconcile(f);docs=[json.loads(x['document']) for x in u];assert not any(x['source_id']==p['id'] for x in docs);assert {'wallet','destination','deposit','checkout','evidence'}<=set(x['meter'] for x in docs);records['receipt_id']=r['id'];SAMPLES['sources']['main']=docs
 check('incoming deposits, checkout, destinations, wallets and issuer evidence meter canonically while an unknown payout stays unbilled',source_scope)
 def invoices():
  preview=api(f,'preview')['preview'];body={'expected_revision':sub(f)['revision'],'month_start_ms':preview['month_start_ms']};key='m29_close_'+uuid.uuid4().hex;t=close(f,key,body)['invoice'];assert t['state']=='OPEN_FIXTURE' and int(t['outstanding_minor'])>0;independent(t);all_closed.append(t);again=close(f,key,body,200)['invoice'];assert again['id']==t['id'] and again['document']==t['document'];close(f,key,{**body,'expected_revision':999999},409)
  api(f,'invoices',{**body,'state':'PAID'},expected=400,headers={'Idempotency-Key':'bad_invoice_'+uuid.uuid4().hex});assert sub(f)['dunning_state']=='GRACE';records['invoice']=t;records['invoice_raw']=t['document'];records['invoice_sha']=t['document_sha256']
 check('invoice close freezes original line/source/price evidence, replays the same identity and independently recomputes each smallest currency unit',invoices)
 def accounting():
  t=invoice(f,records['invoice']['id']);entries=balanced(f);assert sum((1 if e['direction']=='DEBIT' else -1)*int(e['amount_minor']) for e in entries if e['invoice_id']==t['id'] and e['account']=='accounts_receivable')==int(t['outstanding_minor']);assert not any(e['account']=='fixture_cash' for e in entries)
  e=api(f,'exports');assert hashlib.sha256(e['usage_csv'].encode()).hexdigest()==e['usage_sha256'] and hashlib.sha256(e['ledger_csv'].encode()).hexdigest()==e['ledger_sha256'];SAMPLES['exports']=e
 check('double-entry invoice journals balance exactly and usage/ledger CSV exports match their raw-byte commitments',accounting)
 def credits_disputes():
  t=invoice(f,records['invoice']['id']);key='credit_'+uuid.uuid4().hex;r=credit(f,t,key=key);again=credit(f,t,key=key,expected=200);assert r['credit_note']==again['credit_note'];t=invoice(f,t['id']);assert t['document']==records['invoice_raw'] and t['document_sha256']==records['invoice_sha'];assert t['outstanding_minor']==str(int(json.loads(t['document'])['total_minor'])-1)
  for resolved in [False,True]:t=api(f,'invoices/'+t['id']+'/disputes',{'expected_revision':t['revision'],'reason':'Fixture billing dispute investigation','resolved':resolved})['invoice']
  balanced(f);records['invoice']=t
 check('credit notes and dispute decisions append history without rewriting issued invoices, token principal or prior tax',credits_disputes)
 def dunning():
  time.sleep(6);assert sub(f)['dunning_state']=='OVERDUE';pay.create(c,o,f['wallets']['solana-mainnet'],expected=402);api(f,'exports');t=invoice(f,records['invoice']['id']);assert t['state']=='OPEN_FIXTURE';change(f,'sandbox_free_v1');pay.create(c,o,f['wallets']['solana-mainnet'],expected=402);change(f,'fixture_standard_v2')
  before=pay.payout(c,o,records['unknown_payout']['id']);recovery.action(f,recovery.get(f,records['recovery_case']['id']),'lookup');after=pay.wait(c,o,before['id'],'chain_finalized_fixture');assert before['dispatch_attempts']==after['dispatch_attempts']==1 and before['signed_sha256']==after['signed_sha256'];recovery.action(f,recovery.get(f,records['recovery_case']['id']),'resolve');receipts.get(f,records['receipt_id'],True);balanced(f)
 check('overdue pauses new intents even after downgrade, while original payout recovery, receipts, disputes and exports remain available',dunning)
 def unknown_collection():
  t=invoice(f,records['invoice']['id']);a=collect(f,t,'commit_then_timeout');t=wait_attempt(f,t['id'],'UNKNOWN');assert t['state']=='OPEN_FIXTURE' and t['collection_attempts'][-1]['dispatches']==1;collect(f,t,expected=409);credit(f,t,expected=409);assert sql(f"SELECT effect_count FROM billing_fixture_receipts WHERE attempt_id='{a['attempt_id']}'")=='1';records['attempt']=a['attempt_id'];records['invoice']=t
 check('lost collection acknowledgement retains one original attempt and blocks recollection or credit races without marking the invoice paid',unknown_collection)
 def callback_security():
  doc=json.loads(sql(f"SELECT document FROM billing_fixture_receipts WHERE attempt_id='{records['attempt']}'"));signed_callback(f,doc,401,wrong=True);signed_callback(f,doc,401,at=int(time.time())-1000);signed_callback(f,{**doc,'amount_minor':str(int(doc['amount_minor'])+1)},409);signed_callback(f,{**doc,'environment':'sandbox'},400);signed_callback(f,{**doc,'actual_provider_connected':True},400)
  assert invoice(f,doc['invoice_id'])['state']=='OPEN_FIXTURE';assert sql(f"UPDATE billing_invoices SET state='PAID_FIXTURE',revision=revision+1 WHERE id='{doc['invoice_id']}'",ok=False)!=0;records['provider_doc']=doc
 check('forged, stale, cross-environment, mismatched-amount and false-live callbacks fail, and an unpaid invoice cannot become paid without verified provider evidence',callback_security)
 def verified_lookup():
  t=invoice(f,records['invoice']['id']);api(f,'collections/'+records['attempt']+'/lookup',{});t=wait_attempt(f,t['id'],'CONFIRMED_FIXTURE');assert t['state']=='PAID_FIXTURE' and t['outstanding_minor']=='0' and not t['actual_provider_payment_verified'];assert sql(f"SELECT effect_count FROM billing_fixture_receipts WHERE attempt_id='{records['attempt']}'")=='1';before=balanced(f);signed_callback(f,records['provider_doc']);signed_callback(f,{**records['provider_doc'],'event_id':str(uuid.uuid4()),'result':'declined_fixture'});assert balanced(f)==before and invoice(f,t['id'])['state']=='PAID_FIXTURE';assert sub(f)['dunning_state']=='ACTIVE';records['invoice']=t
 check('lookup redelivers the original authenticated provider event; replay and late contradictory events cannot duplicate cash entries or rewrite paid history',verified_lookup)
 def late_invoice():
  reconcile(f);t=close(f)['invoice'];assert int(t['outstanding_minor'])>0;independent(t,all_closed);all_closed.append(t);doc=json.loads(t['document']);assert any(l.get('source_id')==records['unknown_payout']['id'] for l in doc['lines']);assert not any(l.get('source_id') in records['payout_ids'] for l in doc['lines']);collect(f,t,'callback_lost');t=wait_attempt(f,t['id'],'UNKNOWN');assert t['state']=='OPEN_FIXTURE';a=t['collection_attempts'][-1]['id'];api(f,'collections/'+a+'/lookup',{});t=wait_attempt(f,t['id'],'CONFIRMED_FIXTURE');assert t['outstanding_minor']=='0';records['late_invoice']=t
 check('a recovered late completion appears once on a supplemental invoice; cumulative base proration and HTTP success without callback never duplicate or invent payment',late_invoice)
 def decline_retry():
  t=new_fee(f);independent(t,all_closed);all_closed.append(t);first=collect(f,t,'declined');t=wait_attempt(f,t['id'],'DECLINED_FIXTURE');assert t['state']=='OPEN_FIXTURE';collect(f,t);t=wait_attempt(f,t['id'],'CONFIRMED_FIXTURE');assert len(t['collection_attempts'])==2 and t['state']=='PAID_FIXTURE';assert sql(f"SELECT effect_count FROM billing_fixture_receipts WHERE attempt_id='{first['attempt_id']}'")=='0';balanced(f)
 check('authoritative decline permits a new collection attempt while retaining both attempts and exactly one successful fixture effect',decline_retry)
 def queued_revocation():
  t=new_fee(f);independent(t,all_closed);all_closed.append(t);a=signup('m29-revoked-collector');c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':'finance'},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});rf={**f,'client':pay.pace(a['client'])}
  pause_workers()
  try:
   attempt=collect(rf,t);sql(f"UPDATE iam_memberships SET active=false WHERE organization_id='{o}' AND user_id='{a['user_id']}'")
  finally:resume_workers()
  t=wait_attempt(f,t['id'],'BLOCKED_AUTHORITY');assert t['collection_attempts'][-1]['dispatches']==0;assert sql(f"SELECT count(*) FROM billing_fixture_receipts WHERE attempt_id='{attempt['attempt_id']}'")=='0';collect(f,t);t=wait_attempt(f,t['id'],'CONFIRMED_FIXTURE');assert t['outstanding_minor']=='0'
 check('revoked queued finance authority blocks provider dispatch; an authorized replacement request retains the blocked attempt and one successful collection',queued_revocation)
 def pending_absent():
  for scenario in ['absent','pending','crash_after_dispatch']:
   t=new_fee(f);independent(t,all_closed);all_closed.append(t);a=collect(f,t,scenario);t=wait_attempt(f,t['id'],'UNKNOWN');api(f,'collections/'+a['attempt_id']+'/lookup',{});time.sleep(2);t=wait_attempt(f,t['id'],'UNKNOWN');assert t['state']=='OPEN_FIXTURE';collect(f,t,expected=409)
   # A later authenticated terminal decline is a separate provider fact; only then can finance waive the fee.
   request=json.loads(sql(f"SELECT request_document FROM billing_collection_attempts WHERE id='{a['attempt_id']}'"));sha=sql(f"SELECT request_sha256 FROM billing_collection_attempts WHERE id='{a['attempt_id']}'");late={'protocol':'azums-fixture-psp-event-v1','environment':f['env']['AZUMS_ENVIRONMENT'],'organization_id':o,'invoice_id':t['id'],'attempt_id':a['attempt_id'],'event_id':str(uuid.uuid4()),'request_sha256':sha,'amount_minor':request['amount_minor'],'currency':'USD','result':'declined_fixture','occurred_at_epoch':int(time.time()),'actual_provider_connected':False};signed_callback(f,late);t=invoice(f,t['id']);credit(f,t,t['outstanding_minor'],json.loads(t['document'])['tax_minor']);assert invoice(f,t['id'])['state']=='CREDITED_FIXTURE'
 check('absent, pending and crashed provider dispatch stays unknown without a paid invoice, blind retry or new economic collection',pending_absent)
 def quota():
  q=outcomes.setup('m29-quota');change(q,'fixture_standard_v1');before=sub(q);p={'merchant_reference':'quota_'+uuid.uuid4().hex,'wallet_id':q['wallets']['solana-mainnet'],'asset_id':'USDC_SOL','asset_version':outcomes.ASSET_VERSION,'recipient_reference':'fixture_wallet_quota','amount_raw':'1000001','max_fee_raw':'5000','scenario':'success'};key='admission_'+uuid.uuid4().hex
  q['client'].fixture_budget(140)
  with ThreadPoolExecutor(max_workers=12) as pool:codes=list(pool.map(lambda _:raw_race(q,p,key),range(100)))
  assert sum(code==201 for code,_ in codes)==1 and sum(code==200 for code,_ in codes)==99;assert sub(q)['admitted_new_intents']==before['admitted_new_intents']+1
  used=sub(q)['admitted_new_intents'];constraint='m29_admission_fault_'+uuid.uuid4().hex[:12]
  sql(f"ALTER TABLE payouts ADD CONSTRAINT {constraint} CHECK(organization_id<>'{q['org']}'::uuid OR merchant_reference<>'m29_rollback_fault') NOT VALID")
  try:assert raw_race(q,{**p,'merchant_reference':'m29_rollback_fault'},'rollback_'+uuid.uuid4().hex)[0]==503
  finally:sql(f"ALTER TABLE payouts DROP CONSTRAINT {constraint}")
  assert sub(q)['admitted_new_intents']==used
  remaining=sub(q)['policy']['quota']-sub(q)['admitted_new_intents'];q['client'].fixture_budget(70)
  def one(_):v={**p,'merchant_reference':'quota_'+uuid.uuid4().hex};return raw_race(q,v,'admission_'+uuid.uuid4().hex)[0]
  with ThreadPoolExecutor(max_workers=12) as pool:codes=list(pool.map(one,range(20)))
  assert codes.count(201)==remaining and codes.count(409)==20-remaining;assert sub(q)['admitted_new_intents']==10;change(q,'fixture_standard_v2');one(0);change(q,'fixture_standard_v1');assert sub(q)['admitted_new_intents']==11;assert one(0)==409;SAMPLES['quota']={'idempotent_calls':100,'unique_admissions':1,'competing_calls':20,'accepted':remaining,'retained_after_plan_change':11}
 check('canonical admission atomically enforces quota under concurrent distinct requests and 100 exact retries, with no plan-change reset',quota)
 def sweep_classification():
  sf=sweep.setup('m29-sweep');change(sf);sweep.index(sf);sweep.index(sf,True);source=next(x for x in sf['sources'] if x['asset']=='USDT_SOL');rule=sweep.newrule(sf['client'],sf['org'],source,sf['treasuries']['solana-mainnet']);proposal=sweep.evaluate(sf['client'],sf['org'],rule)['proposal'];p,_=sweep.execute(sf['client'],sf['org'],proposal,sf['customer']);pay.wait(sf['client'],sf['org'],p['id'],'chain_finalized_fixture');until(lambda:sweep.proposal(sf['client'],sf['org'],proposal['id'])['state']=='settled');rows=[json.loads(x['document']) for x in reconcile(sf)];assert sum(x['meter']=='sweep' and x['source_id']==proposal['id'] for x in rows)==1 and not any(x['meter']=='payout' and x['source_id']==p['id'] for x in rows);SAMPLES['sources']['sweep']=rows
 check('a settled treasury sweep meters its logical proposal once and excludes its underlying ordinary payout charge',sweep_classification)
 def crosschain_classification():
  cf=cctp.setup('m29-cctp');change(cf);t=cctp.create(cf,cctp.quote(cf))['transfer'];cctp.burn(cf,t);cctp.until(cf['client'],cf['org'],t['id'],lambda v:v['attestation'] is not None);cctp.submit_mint(cf,t,cctp.mint(cf,t));cctp.until(cf['client'],cf['org'],t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE');rows=[json.loads(x['document']) for x in reconcile(cf)];assert sum(x['meter']=='crosschain' and x['source_id']==t['id'] for x in rows)==1 and not any(x['meter']=='payout' and x['source_id']==t['source_payout_id'] for x in rows);SAMPLES['sources']['cctp']=rows
 check('completed CCTP meters the logical transfer once and excludes its original source burn from ordinary payout fees',crosschain_classification)
 def costs():
  sf=outcomes.setup('m29-cost');change(sf);sponsor.financial.control(sf['client'],sf['org']);sponsor.financial.policy(sf['client'],sf['org'],[sf['wallets']['solana-mainnet']]);sponsor.policy(sf['client'],sf['org']);sponsor.control(sf['client'],sf['org']);p=pay.create(sf['client'],sf['org'],sf['wallets']['solana-mainnet'])['payout'];sponsor.request(sf['client'],sf['org'],p);p=pay.approve(sf['client'],sf['org'],p)['payout'];pay.signed(sf['client'],sf['org'],p,sf['customer']);pay.wait(sf['client'],sf['org'],p['id'],'chain_finalized_fixture');until(lambda:sponsor.reservation(sf['client'],sf['org'],p)['state']=='spent_fixture');reconcile(sf);cost=api(sf,'costs')['costs'];assert cost and all(not json.loads(x['document'])['conversion_approved'] and json.loads(x['document'])['invoice_pass_through_minor']=='0' for x in cost);assert json.loads(cost[0]['document'])['modeled_cost_raw']=='5000'
  bc=sf['client'];bo=sf['org'];bw=sf['wallets']['base-mainnet'];aid=bc.call(base_sponsor.root(bo)+'/accounts',{'wallet_id':bw,'account_model':'fixture_erc4337_v0_7_transfer_only'},expected=201)['account_id'];base_sponsor.ACCOUNTS[bo]=[aid];sponsor.financial.policy(bc,bo,[bw],asset='USDC_BASE');base_sponsor.policy(bc,bo);base_sponsor.control(bc,bo);p=pay.create(bc,bo,bw,'USDC_BASE')['payout'];base_sponsor.request(bc,bo,p);p=pay.approve(bc,bo,p)['payout'];pay.signed(bc,bo,p,sf['customer']);pay.wait(bc,bo,p['id'],'chain_finalized_fixture');until(lambda:base_sponsor.reservation(bc,bo,p)['state']=='spent_fixture');reconcile(sf);cost=api(sf,'costs')['costs'];assert {json.loads(x['document'])['unit'] for x in cost}=={'lamports','wei'};assert all(json.loads(x['document'])['invoice_pass_through_minor']=='0' for x in cost);SAMPLES['sources']['costs']=cost
 check('sponsorship keeps exact modeled native cost units separate from contracted fixture fees and never invents FX or principal deductions',costs)
 def roles_and_revocation():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m29-'+role);roles[role]=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});rf={**f,'client':pay.pace(a['client'])};s=sub(rf);api(rf,'exports');api(rf,'subscription',{'expected_revision':-1,'price_version':'fixture_standard_v2','tax_version':'fixture_tax_zero_v1'},method='PUT',expected=409 if role in ['admin','finance'] else 403)
  k=c.call(pay.root(o)+'/keys',{'name':'M29 billing read-only','scopes':['organization:read','billing:read'],'environment':'sandbox','expires_in_seconds':3600},expected=201);rf={**f,'client':iam.Client(key=k['secret'],base=c.base)};sub(rf);api(rf,'reconcile',{},expected=403);c.call(pay.root(o)+'/keys/'+k['id'],{},method='DELETE');api(rf,'usage',expected=401);foreign=signup('m29-foreign');foreign['client'].call(root(o)+'/invoices/'+records['invoice']['id'],expected=404)
  FIXTURES.update({role:pay.private(a) for role,a in roles.items()})
 check('all seven roles and scoped read-only keys retain tenant-isolated billing reads; mutation requires owner/admin/finance MFA and revocation is immediate',roles_and_revocation)
 def retention():
  for table in ['billing_usage_events','billing_subscriptions','billing_credit_notes','billing_provider_events','billing_journals','billing_ledger_entries']:
   assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  assert sql(f"UPDATE billing_invoices SET document=document||'x',revision=revision+1 WHERE organization_id='{o}'",ok=False)!=0;assert sql(f"UPDATE billing_invoices SET state='OPEN_FIXTURE',revision=revision+1 WHERE id='{records['invoice']['id']}'",ok=False)!=0
  j=str(uuid.uuid4());assert sql(f"BEGIN; INSERT INTO billing_journals(id,organization_id,invoice_id,source_kind,source_id,currency) VALUES('{j}','{o}','{records['invoice']['id']}','fault','{j}','USD'); INSERT INTO billing_ledger_entries(id,organization_id,journal_id,account,direction,amount_minor) VALUES('{uuid.uuid4()}','{o}','{j}','fixture_cash','DEBIT',1); COMMIT;",ok=False)!=0;balanced(f)
 check('database guards retain issued history, paid state and balanced journals and reject unbalanced or rewritten accounting evidence',retention)
 if not os.environ.get('AZUMS_M29_NATIVE_PROBE'):
  other=outcomes.setup('m29-sandbox',SANDBOX);other['client'].call(root(o)+'/invoices',expected=404);caps=api(other,'capabilities');assert not caps['actual_provider_connected'];change(other,'fixture_standard_v1')
  for _ in range(3):payout(other,asset='USDT_SOL')
  reconcile(other);t=close(other)['invoice'];independent(t);collect(other,t);t=wait_attempt(other,t['id'],'CONFIRMED_FIXTURE');assert t['state']=='PAID_FIXTURE' and t['outstanding_minor']=='0';signed_callback({**f,'client':other['client']},records['provider_doc'],401);balanced(other);CHECKS.append({'name':'separate sandbox authenticates its own fixture PSP payment and rejects local invoice access and the local provider MAC key','status':'PASS'})
 FIXTURES['records']={k:v for k,v in records.items() if k in ['invoice','late_invoice','unknown_payout','provider_doc','payout_ids','receipt_id']};FIXTURES['all_closed']=all_closed
 out=Path(os.environ.get('AZUMS_EVIDENCE_DIRECTORY',str(ROOT/'evidence/v2/m29')));out.mkdir(parents=True,exist_ok=True);report={'milestone':'V2 M29','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'replayed_events':10000,'production_invoices':False,'actual_psp_verified':False,'finance_sample_approved':False,'customer_principal_used':False,'full_m29_done':False};(out/'api-checks.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');(out/'billing-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n',encoding='utf-8');(ROOT/'.local/m29-fixtures.json').write_text(json.dumps(FIXTURES,indent=2)+'\n',encoding='utf-8');print('PASS M29 fixture billing API and exact independent invoice reconstruction.',flush=True)
def entry():
 try:main()
 finally:(ROOT/'.local'/('m29-'+uuid.uuid4().hex+'-secret-values.json')).write_text(json.dumps({'secret':iam.SECRETS})+'\n',encoding='utf-8')
if __name__=='__main__':entry()
