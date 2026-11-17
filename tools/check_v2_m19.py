"""M19 batch certification within the development-envelope trust domain only."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,time,uuid,urllib.request,urllib.error
import check_v2_m11 as signer
import check_v2_m12 as wallets
import check_v2_m18 as payouts
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return '/v1/organizations/'+o
def item(wallet,asset='USDC_SOL',scenario='success',amount='1000001',ref=None,**extra):
 value={'item_reference':ref or 'item_'+uuid.uuid4().hex[:12],'wallet_id':wallet,'asset_id':asset,'asset_version':'2026-11-12.1','recipient_reference':'fixture_wallet_vendor','amount_raw':amount,'max_fee_raw':'100000000000000','scenario':scenario};value.update(extra);return value
def create(c,o,items,key=None,reference=None,expected=201):return c.call(root(o)+'/payout-batches',{'merchant_reference':reference or 'batch_'+uuid.uuid4().hex[:16],'items':items},headers={'Idempotency-Key':key or 'batch_'+uuid.uuid4().hex},expected=expected)
def batch(c,o,id):return c.call(root(o)+'/payout-batches/'+id)['batches'][0]
def current(c,o,b,reference=None):
 v=batch(c,o,b['id']);return next(i for i in v['items'] if reference is None or i['item_reference']==reference)
def retry(c,o,b,key=None,expected=200,revision=None):return c.call(root(o)+'/payout-batches/'+b['id']+'/retry-safe',{'expected_revision':b['revision'] if revision is None else revision},headers={'Idempotency-Key':key or 'retry_'+uuid.uuid4().hex},expected=expected)
def ready(c,o,id,counts):
 def matches():
  b=batch(c,o,id);return b if not b['snapshot_stale'] and all(b['summary']['counts'][k]==v for k,v in counts.items()) else False
 return payouts.until(matches,120)
def settle(c,o,id,customer,env=LOCAL,state='chain_finalized_fixture'):
 p=payouts.payout(c,o,id);p=payouts.approve(c,o,p)['payout'];packet,_=payouts.signed(c,o,p,customer,env);payouts.independent(packet,env);return payouts.wait(c,o,id,state)
def concurrent(c,path,body,key,n=100,statuses=(200,201)):
 c.fixture_budget(n,True)
 def request(_):
  client=iam.Client(base=c.base)
  for cookie in c.jar:client.jar.set_cookie(copy.copy(cookie))
  req=urllib.request.Request(c.base+path,data=json.dumps(body).encode(),headers={'Content-Type':'application/json','X-Azums-CSRF':'1','Idempotency-Key':key})
  try:response=client.opener.open(req,timeout=40)
  except urllib.error.HTTPError as e:response=e
  with response:
   assert response.status in statuses,'concurrent batch status mismatch (body omitted)';value=json.load(response);assert value['request_id']==response.headers['x-request-id'];return value
 with ThreadPoolExecutor(max_workers=16) as pool:return list(pool.map(request,range(n)))
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX)
 owner=signup('m19-owner');c=payouts.pace(owner['client']);o=c.call('/v1/organizations',{'name':'M19 Batch Sandbox'},expected=201)['organization']['id'];r=root(o)
 foreign=signup('m19-foreign');f=foreign['client'];other=f.call('/v1/organizations',{'name':'M19 Foreign Tenant'},expected=201)['organization']['id']
 customer='m19_'+uuid.uuid4().hex[:12];public=signer.init(LOCAL,customer)['public_key'];bindings={};sources={};records={};roles={'owner':owner}
 def source(net):return payouts.provision(c,o,bindings[net])
 def capabilities():
  assert c.call('/v1/system')['milestone'] in ['V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'];caps=c.call(r+'/payout-batches/capabilities');assert caps['maximum_items']==50 and caps['maximum_admission_tries']==8 and not caps['combined_transaction'] and not caps['live_broadcast'] and caps['billable_units']==0
  for net in ['solana-mainnet','base-mainnet']:bindings[net]=wallets.connect(c,o,public,customer,network=net);sources[net]=source(net)
  payouts.enabled(c,o)
 check('bounded three-asset batch capabilities reuse separate M18 customer approval with no combined transaction, live broadcast or billing',capabilities)
 def envelope():
  w=sources['solana-mainnet'];a=item(w)
  for items in [[],[a]*51,[a,a]]:create(c,o,items,expected=400)
  for patch in [{'private_key':'forbidden'},{'recipient_reference':'0x1234'},{'amount_raw':1.1},{'scenario':'mainnet'}]:create(c,o,[{**a,**patch}],expected=400)
  c.call(r+'/payout-batches',{'merchant_reference':'bad','items':[a],'private_key':'forbidden'},headers={'Idempotency-Key':'bad_'+uuid.uuid4().hex},expected=400)
  c.call(r+'/payout-batches',{'merchant_reference':'large_body','items':[a],'padding':'x'*33000},headers={'Idempotency-Key':'large_'+uuid.uuid4().hex},expected=400)
 check('strict envelope bounds, unique references and nested types reject secrets, real addresses and oversized payloads before retaining a batch',envelope)
 def partial_admission():
  items=[item(sources['solana-mainnet'],ref='accepted'),item(str(uuid.uuid4()),ref='missing_wallet'),item(sources['solana-mainnet'],asset='USDT_BASE',ref='wrong_token'),item(sources['solana-mainnet'],amount='0',ref='zero'),item(sources['solana-mainnet'],asset='USDC_BASE',ref='wrong_network')]
  b=create(c,o,items)['batch'];assert b['summary']['counts']=={'total':5,'successful':0,'failed':0,'denied':4,'unknown':0,'pending':1};assert b['summary']['accounting']['logical_instruction_units']==1;assert all(i['current_payout_id'] is None for i in b['items'][1:]);records['admission']=b
 check('per-item business validation preserves valid children while denied wallet, token, amount and network items retain distinct immutable identities',partial_admission)
 def admission_race():
  body={'merchant_reference':'race_'+uuid.uuid4().hex,'items':[item(sources['solana-mainnet'],ref='sol_usdc'),item(sources['solana-mainnet'],'USDT_SOL',ref='sol_usdt'),item(sources['base-mainnet'],'USDC_BASE',ref='base_usdc')]};key='race_'+uuid.uuid4().hex;c.fixture_budget(150)
  values=concurrent(c,r+'/payout-batches',body,key);assert len({v['batch']['id'] for v in values})==1;assert len({tuple(i['id'] for i in v['batch']['items']) for v in values})==1;assert len({tuple(i['current_payout_id'] for i in v['batch']['items']) for v in values})==1
  b=values[0]['batch'];assert b['summary']['accounting']['logical_instruction_units']==3;assert b['summary']['accounting']['dispatch_attempt_units']==0
  changed=copy.deepcopy(body);changed['items'][0]['amount_raw']='1';c.call(r+'/payout-batches',changed,headers={'Idempotency-Key':key},expected=409);create(c,o,body['items'],reference=body['merchant_reference'],expected=409);records['race']=b
 check('100 simultaneous actual batch admissions produce one envelope and the same stable child/payout IDs; changed economics and reference reuse conflict',admission_race)
 def atomic_failure():
  reference='atomic_'+uuid.uuid4().hex;items=[item(sources['base-mainnet'],'USDC_BASE',ref='one'),item(sources['base-mainnet'],'USDC_BASE',ref='two')];before=sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}'")
  sql(f"CREATE FUNCTION m19_admission_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.created_by='{owner['user_id']}'::uuid AND NEW.merchant_reference ~ '^batch_[0-9a-f]{{32}}_1_a1$' THEN RAISE EXCEPTION 'intentional batch admission fault'; END IF; RETURN NEW; END; $$; CREATE TRIGGER m19_admission_fault BEFORE INSERT ON payouts FOR EACH ROW EXECUTE FUNCTION m19_admission_fault();")
  key='atomic_'+uuid.uuid4().hex
  try:create(c,o,items,key,reference,expected=503)
  finally:sql('DROP TRIGGER m19_admission_fault ON payouts; DROP FUNCTION m19_admission_fault();')
  assert sql(f"SELECT count(*) FROM payout_batches WHERE organization_id='{o}' AND merchant_reference='{reference}'")=='0';assert sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}'")==before
  b=create(c,o,items,key,reference)['batch'];assert b['summary']['counts']['pending']==2;records['atomic']=b
 check('an actual database fault on the second child rolls back the entire envelope and all prior child admissions; exact retry commits one complete batch',atomic_failure)
 def all_assets():
  b=records['race']
  for child in b['items']:
   p=payouts.payout(c,o,child['current_payout_id']);assert p['state']=='received_fixture' and p['template'] is None
   settle(c,o,p['id'],customer)
  v=ready(c,o,b['id'],{'successful':3,'pending':0});assert v['summary']['state']=='all_successful_fixture';assert v['summary']['accounting']['logical_instruction_units']==3 and v['summary']['accounting']['dispatch_attempt_units']==3;records['race']=v
 check('each eligible asset requires its own human/customer approval and reaches modeled fixture success without a parent signature or combined transaction',all_assets)
 def mixed_outcomes():
  entries=[]
  for ref,net,asset,scenario in [('success','solana-mainnet','USDC_SOL','success'),('failed','base-mainnet','USDC_BASE','failed'),('unknown','solana-mainnet','USDT_SOL','unavailable_before_submit'),('pending','base-mainnet','USDC_BASE','pending'),('reorg','solana-mainnet','USDC_SOL','reorg')]:entries.append(item(source(net),asset,scenario,ref=ref))
  entries.extend([item(sources['base-mainnet'],'USDT_BASE',ref='denied'),item(source('solana-mainnet'),ref='fee_required',max_fee_raw='4999')]);b=create(c,o,entries)['batch']
  for i in b['items']:
   if i['item_reference'] in ['denied','fee_required']:continue
   state={'success':'chain_finalized_fixture','failed':'failed_confirmed_fixture','unknown':'unknown_outcome','pending':'submitted_fixture','reorg':'action_required_fixture'}[i['item_reference']];settle(c,o,i['current_payout_id'],customer,state=state)
  v=ready(c,o,b['id'],{'total':7,'successful':1,'failed':2,'denied':1,'unknown':2,'pending':1});assert v['summary']['state']=='action_required_fixture';records['mixed']=v
 check('successful, failed, denied, unknown and pending buckets exactly partition a genuinely mixed seven-item fixture batch',mixed_outcomes)
 def precision_and_size():
  amount='115792089237316195423570985008687907853269984665640564039457584007913129639935';items=[item(sources['base-mainnet'],'USDC_BASE',amount=amount,ref='item_'+str(n)) for n in range(50)];assert len(json.dumps(items))>4096;b=create(c,o,items)['batch'];a=b['summary']['accounting'];assert a['logical_instruction_units']==50 and a['dispatch_attempt_units']==0 and a['principal_by_asset'][0]['admitted_raw']==str(int(amount)*50);assert a['billable_units']==0;records['large']=b
 check('a real fifty-item body above the single-payout limit preserves exact cumulative amounts above uint256 without truncation or floating point',precision_and_size)
 def shared_wallet():
  w=source('solana-mainnet');b=create(c,o,[item(w,ref='first'),item(w,'USDT_SOL',ref='second')])['batch'];one,two=b['items'];p=payouts.approve(c,o,payouts.payout(c,o,one['current_payout_id']))['payout'];payouts.approve(c,o,payouts.payout(c,o,two['current_payout_id']),expected=409);payouts.signed(c,o,p,customer);payouts.wait(c,o,p['id'],'chain_finalized_fixture');settle(c,o,two['current_payout_id'],customer);v=ready(c,o,b['id'],{'successful':2});assert v['summary']['accounting']['modeled_terminal_fees']==[{'network_id':'solana-mainnet','unit':'lamports','modeled_terminal_fee_raw':'10000'}];records['shared']=v
 check('shared-wallet children serialize approval and sequence ownership while distinct assets retain separate logical identities and exact native fee accounting',shared_wallet)
 def expired():
  c.fixture_budget(45);b=create(c,o,[item(source('solana-mainnet'),ref='unsigned')])['batch'];i=b['items'][0];old=payouts.approve(c,o,payouts.payout(c,o,i['current_payout_id']),ttl=1)['payout'];payouts.wait(c,o,old['id'],'expired_fixture');b=ready(c,o,b['id'],{'failed':1});v=retry(c,o,b)['batch'];new=v['items'][0];assert new['id']==i['id'] and new['current_payout_id']!=old['id'] and new['attempt_no']==2 and len(new['attempts'])==2;assert v['summary']['accounting']['logical_instruction_units']==1 and v['summary']['accounting']['dispatch_attempt_units']==0;settle(c,o,new['current_payout_id'],customer);records['expired']=ready(c,o,b['id'],{'successful':1})
 check('safe unsigned expiry re-preparation keeps the logical item ID and old attempt, requires a new approval and never adds another logical instruction unit',expired)
 def retry_race():
  c.fixture_budget(100);b=create(c,o,[item(source('solana-mainnet'),ref='success'),item(source('base-mainnet'),'USDC_BASE',ref='expired'),item(source('solana-mainnet'),scenario='unavailable_before_submit',ref='unknown')])['batch'];one,two,three=b['items'];settle(c,o,one['current_payout_id'],customer);settle(c,o,three['current_payout_id'],customer,state='unknown_outcome');payouts.approve(c,o,payouts.payout(c,o,two['current_payout_id']),ttl=1);payouts.wait(c,o,two['current_payout_id'],'expired_fixture');b=ready(c,o,b['id'],{'successful':1,'failed':1,'unknown':1});key='retry_'+uuid.uuid4().hex
  values=concurrent(c,r+'/payout-batches/'+b['id']+'/retry-safe',{'expected_revision':b['revision']},key,statuses=(200,));assert len({v['retry_receipt']['id'] for v in values})==1;v=batch(c,o,b['id']);assert v['items'][0]['current_payout_id']==one['current_payout_id'] and v['items'][2]['current_payout_id']==three['current_payout_id'];assert v['items'][1]['attempt_no']==2;assert v['summary']['accounting']['logical_instruction_units']==3 and v['summary']['accounting']['dispatch_attempt_units']==2
  c.call(r+'/payout-batches/'+b['id']+'/retry-safe',{'expected_revision':b['revision']+1},headers={'Idempotency-Key':key},expected=409);records['retry_race']=v
 check('100 simultaneous safe-retry requests record one immutable retry receipt and one new unsigned attempt while successful/unknown payout IDs and dispatches stay unchanged',retry_race)
 def crash():
  b=create(c,o,[item(source('solana-mainnet'),ref='done'),item(source('base-mainnet'),'USDC_BASE','crash_after_dispatch',ref='crash'),item(source('solana-mainnet'),ref='expired')])['batch'];one,two,three=b['items'];settle(c,o,one['current_payout_id'],customer);settle(c,o,two['current_payout_id'],customer,state='unknown_outcome');c.fixture_budget(25);payouts.approve(c,o,payouts.payout(c,o,three['current_payout_id']),ttl=1);payouts.wait(c,o,three['current_payout_id'],'expired_fixture');b=ready(c,o,b['id'],{'successful':1,'unknown':1,'failed':1});v=retry(c,o,b)['batch'];assert v['items'][0]['current_payout_id']==one['current_payout_id'];assert v['items'][1]['current_payout_id']==two['current_payout_id'];assert payouts.payout(c,o,one['current_payout_id'])['dispatch_attempts']==payouts.payout(c,o,two['current_payout_id'])['dispatch_attempts']==1;assert v['items'][2]['attempt_no']==2;records['crash']=v
 check('actual worker crash after child dispatch preserves successful/uncertain children and permits only an independent expired unsigned item to be re-prepared',crash)
 def signed_expiry():
  c.fixture_budget(40);b=create(c,o,[item(source('base-mainnet'),'USDC_BASE',ref='signed')])['batch'];id=b['items'][0]['current_payout_id'];p=payouts.approve(c,o,payouts.payout(c,o,id),ttl=30)['payout'];packet=signer.complete(LOCAL,customer,p['template'],payout=True);compose(LOCAL,'stop','worker',capture=True)
  try:c.call(r+'/payouts/'+id+'/signed',packet);time.sleep(max(0,p['template']['expires_at']-time.time()+1))
  finally:compose(LOCAL,'up','-d','--scale','worker=2','worker',capture=True)
  payouts.wait(c,o,id,'expired_fixture');b=ready(c,o,b['id'],{'failed':1});v=retry(c,o,b)['batch'];assert v['items'][0]['current_payout_id']==id and v['items'][0]['attempt_no']==1 and not v['items'][0]['safe_reprepare'];records['signed_expiry']=v
 check('an expired signed envelope is never treated as an unsigned retry even when no network dispatch occurred',signed_expiry)
 def provisioning_recheck():
  compose(LOCAL,'stop','worker',capture=True)
  try:w=wallets.create(c,o,bindings['base-mainnet'])['wallet_id'];b=create(c,o,[item(w,'USDC_BASE',ref='waiting_wallet')])['batch'];assert b['summary']['counts']['denied']==1 and b['summary']['accounting']['logical_instruction_units']==0
  finally:compose(LOCAL,'up','-d','--scale','worker=2','worker',capture=True)
  wallets.wait(c,o,w);v=retry(c,o,b)['batch'];assert v['items'][0]['id']==b['items'][0]['id'] and v['items'][0]['attempt_no']==1 and v['summary']['accounting']['logical_instruction_units']==1;records['provisioning']=v
 check('unadmitted provisioning-dependent items can be revalidated later with the same item/economics and exactly one first payout admission',provisioning_recheck)
 def revoked_origin():
  key=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(key['secret']);compose(LOCAL,'stop','worker',capture=True)
  try:w=wallets.create(c,o,bindings['base-mainnet'])['wallet_id'];b=create(kc,o,[item(w,'USDC_BASE',ref='revoked_origin')])['batch'];c.call(r+'/keys/'+key['id'],{},method='DELETE')
  finally:compose(LOCAL,'up','-d','--scale','worker=2','worker',capture=True)
  wallets.wait(c,o,w);v=retry(c,o,b);assert v['retry_receipt']['items'][0]['disposition']=='original_authority_denied' and v['batch']['items'][0]['current_payout_id'] is None;kc.call(r+'/payout-batches',expected=401);records['revoked']=v['batch']
 check('a later operator cannot use batch retry to replace revoked original creator-key authority with their own authority',revoked_origin)
 def permissions():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m19-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   rc=a['client'];rc.call(r+'/payout-batches');rc.call(r+'/payout-batches',{},headers={'Idempotency-Key':'roles_check'},expected=400 if role in ['owner','admin','developer','operator'] else 403);rc.call(r+'/payout-batches/'+records['race']['id']+'/retry-safe',{},headers={'Idempotency-Key':'roles_retry'},expected=400 if role in ['owner','admin','developer','operator'] else 403)
  key=iam.key(c,o,['organization:read','payouts:read']);read=iam.Client(key['secret']);read.call(r+'/payout-batches');create(read,o,[item(sources['base-mainnet'],'USDC_BASE')],expected=403);read.call(r+'/payouts/'+records['race']['items'][0]['current_payout_id']+'/approve',{},expected=403);c.call(r+'/keys/'+key['id'],{},method='DELETE');read.call(r+'/payout-batches',expected=401)
 check('all seven roles and reused payout read/write scopes enforce batch visibility, mutation and immediate revocation without granting a bulk signing authority',permissions)
 def isolation():
  id=records['race']['id'];f.call(root(other)+'/payout-batches/'+id,expected=404);f.call(root(other)+'/payout-batches/'+id+'/events',expected=404);retry(f,other,records['race'],expected=404);denied=create(f,other,[item(sources['base-mainnet'],'USDC_BASE')])['batch'];assert denied['summary']['counts']['denied']==1 and denied['items'][0]['current_payout_id'] is None
  account=signup('m19-sandbox',SANDBOX);sc=account['client'];so=sc.call('/v1/organizations',{'name':'M19 Independent Sandbox'},expected=201)['organization']['id'];name='m19_'+uuid.uuid4().hex[:12];pk=signer.init(SANDBOX,name)['public_key'];binding=wallets.connect(sc,so,pk,name,SANDBOX,network='base-mainnet');w=payouts.provision(sc,so,binding,SANDBOX);payouts.enabled(sc,so);b=create(sc,so,[item(w,'USDC_BASE')])['batch'];settle(sc,so,b['items'][0]['current_payout_id'],name,SANDBOX);ready(sc,so,b['id'],{'successful':1});c.call(r+'/payout-batches/'+b['id'],expected=404);records['sandbox_reference']={'id':b['id'],'environment':'sandbox'}
 check('actual batch/event/wallet identities stay tenant-scoped and a physically isolated sandbox independently completes a Base batch child',isolation)
 def canonical():
  b=create(c,o,[item(source('solana-mainnet'),ref='canonical')])['batch'];old=c.call(r+'/payout-batches/'+b['id']+'/events')['events'][0];sql(f"UPDATE payout_batches SET next_due_at=clock_timestamp()+interval '1 hour' WHERE id='{b['id']}'");settle(c,o,b['items'][0]['current_payout_id'],customer);v=batch(c,o,b['id']);assert v['summary']['counts']['successful']==1 and v['snapshot_stale'] and v['summary_source']=='canonical_child_payouts_and_retained_attempts';same=c.call(r+'/payout-batches/'+b['id']+'/events/'+old['id'])['events'][0];assert same==old
  sql(f"UPDATE payout_batches SET next_due_at=clock_timestamp() WHERE id='{b['id']}'");payouts.until(lambda:not batch(c,o,b['id'])['snapshot_stale']);records['canonical']=batch(c,o,b['id'])
 check('delayed batch projection cannot hide canonical child success; earlier complete snapshots remain byte-identical while a fresh snapshot is appended',canonical)
 def retained():
  b=records['race'];id=b['id'];child=b['items'][0];events=c.call(r+'/payout-batches/'+id+'/events')['events']
  for e in events:assert hashlib.sha256(e['snapshot'].encode()).hexdigest()==e['snapshot_sha256'];assert json.loads(e['snapshot'])['financial_credits']==0
  for stmt in [f"UPDATE payout_batches SET merchant_reference='changed' WHERE id='{id}'",f"UPDATE payout_batch_items SET instruction='{{}}' WHERE id='{child['id']}'",f"UPDATE payout_batch_items SET current_payout_id=NULL,attempt_no=0,admission_tries=admission_tries+1,revision=revision+1 WHERE id='{child['id']}'",f"DELETE FROM payout_batch_items WHERE batch_id='{id}'",f"DELETE FROM payout_batch_attempts WHERE item_id='{child['id']}'",f"UPDATE payout_batch_events SET snapshot='{{}}' WHERE batch_id='{id}'",f"DELETE FROM payout_batch_actions WHERE batch_id='{records['retry_race']['id']}'"]:assert sql(stmt,ok=False)!=0
  c.call(r+'/production/activate',{},expected=403);assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('database retention guards preserve envelope economics, successful child links, all attempts, retry receipts and immutable snapshot digests',retained)
 def audit():
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab','signer-fixture',capture=True).stdout.decode();assert all(value not in logs for value in iam.SECRETS if value),'credential leaked (value omitted)'
  actions=[e['action'] for e in c.call(r+'/audit')['events']];assert 'batch.fixture_created' in actions and 'batch.fixture_safe_retry' in actions;assert sql("SELECT count(*) FROM pg_trigger WHERE tgname='m19_admission_fault'")=='0'
 check('batch/retry audit attribution and credential-free service telemetry retain explicit zero real-payment, fee-verification and billing boundaries',audit)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m19')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (ROOT/'.local/m19-fixtures.json').write_text(json.dumps({'owner':payouts.private(owner),'auditor':payouts.private(roles['auditor']),'approver':payouts.private(roles['approver']),'organization_id':o,'customer':customer,'bindings':bindings,'sources':sources,'records':{k:v['id'] for k,v in records.items() if k!='sandbox_reference'}},indent=2)+'\n')
 samples=[{'scenario':label,'batch':batch(c,o,b['id']),'events':c.call(r+'/payout-batches/'+b['id']+'/events')['events']} for label,b in records.items() if label!='sandbox_reference']
 (out/'batch-scenarios.json').write_text(json.dumps({'mode':'development_only','scenarios':samples,'actual_payouts_verified':0,'billable_units':0},indent=2)+'\n')
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M19','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'duplicate_batch_admissions':100,'duplicate_safe_retry_requests':100,'actual_child_worker_crash':True,'actual_admission_database_fault':True,'native_transactions_signed':0,'actual_payouts_verified':0,'billable_units':0,'live_broadcast':False},indent=2)+'\n');print(f'M19: {len(CHECKS)} development batch groups PASS; native payout, real fee/billing and hosted acceptance remain open.',flush=True)
if __name__=='__main__':main()
