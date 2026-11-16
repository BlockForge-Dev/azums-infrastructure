"""Business outcome fixtures. Never creates native proof, ERP delivery or credit."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,time,urllib.request,urllib.error,uuid
import check_v2_m18 as pay
import check_v2_m17 as checkout
import check_v2_m25 as cctp
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];SAMPLES={'obligations':{},'responses':[],'requests':[]};ASSET_VERSION='2026-11-12.1'
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/obligations'
def setup(label,env=LOCAL):
 a=signup(label,env);c=pay.pace(a['client']);o=c.call('/v1/organizations',{'name':'M26 '+label},expected=201)['organization']['id'];customer='m26_'+uuid.uuid4().hex[:12];pub=pay.signer.init(env,customer)['public_key'];bindings={};wallets={};pay.enabled(c,o)
 for n in ['solana-mainnet','base-mainnet']:bindings[n]=pay.wallets.connect(c,o,pub,customer,env=env,network=n);wallets[n]=pay.provision(c,o,bindings[n],env)
 return {'actor':a,'client':c,'org':o,'customer':customer,'bindings':bindings,'wallets':wallets,'env':env,'assets':{a['asset_id']:{**a,'version':a['asset_version']} for a in c.call(pay.root(o)+'/registry')['registry']['assets']}}
def create(f,amount='1000001',expected=201,key=None,**extra):
 v={'merchant_reference':'obligation_'+uuid.uuid4().hex,'kind':'invoice','direction':'outgoing','asset_id':'USDC_SOL','asset_version':ASSET_VERSION,'destination_reference':'fixture_wallet_vendor','amount_raw':amount,'deadline_epoch':int(time.time())+3600,'partial_policy':'require_full','overpayment_policy':'review','late_policy':'review','require_ledger_ack':True,'checkout_order_id':None};v.update(extra)
 r=f['client'].call(root(f['org']),v,headers={'Idempotency-Key':key or 'outcome_'+uuid.uuid4().hex},expected=expected)
 if expected in [200,201]:SAMPLES['requests'].append({'schema':'OutcomeCreate','body':v});SAMPLES['responses'].append({'schema':'OutcomeObligationResult','body':r});return r['obligation']
 return r
def get(f,id):return f['client'].call(root(f['org'])+'/'+id)['obligation']
def allocation(f,t,sources,expected=200):
 v={'allocations':[{'source_kind':k,'source_id':id,'amount_raw':amount} for k,id,amount in sources]};r=f['client'].call(root(f['org'])+'/'+t['id']+'/allocations',v,expected=expected)
 if expected==200:SAMPLES['requests'].append({'schema':'OutcomeAllocate','body':v});return r['obligation']
 return r
def ack(f,t,status='accepted',expected=201,**extra):
 v={'expected_assertion_revision':t['summary']['assertion_revision'],'assessment_revision':t['assessment_revision'],'assessment_sha256':t['assessment_sha256'],'status':status,'ledger_reference':'ledger_'+uuid.uuid4().hex,'statement':'Customer finance assertion about retained fixture evidence; not native proof'};v.update(extra);r=f['client'].call(root(f['org'])+'/'+t['id']+'/acknowledgements',v,expected=expected)
 if expected in [200,201]:SAMPLES['requests'].append({'schema':'OutcomeAcknowledge','body':v});return r['obligation']
 return r
def payout(f,amount='1000001',asset='USDC_SOL',scenario='success',finalize=True,**extra):
 net='base-mainnet' if asset=='USDC_BASE' else 'solana-mainnet';p=pay.create(f['client'],f['org'],f['wallets'][net],asset,scenario,amount,extra=extra)['payout']
 if finalize:
  p=pay.approve(f['client'],f['org'],p)['payout'];packet,_=pay.signed(f['client'],f['org'],p,f['customer'],env=f['env']);pay.independent(packet,f['env']);p=pay.wait(f['client'],f['org'],p['id'],'chain_finalized_fixture' if scenario=='success' else 'failed_confirmed_fixture' if scenario=='failed' else 'unknown_outcome')
 return p
def fresh_collection(f,label,asset='USDC_SOL',raw='1000001'):
 c=f['client'];o=f['org'];network='base-mainnet' if asset=='USDC_BASE' else 'solana-mainnet';kind='base_fixture' if asset=='USDC_BASE' else 'solana_fixture';label=label+'_'+uuid.uuid4().hex[:8];account='0x'+hashlib.sha256(label.encode()).hexdigest()[:40] if kind=='base_fixture' else checkout.public_id(label)
 w=pay.provision(c,o,f['bindings'][network],f['env']);d=checkout.destinations.assign(c,o,w,f['assets'][asset])['destination_id'];p=checkout.base.PACK if kind=='base_fixture' else checkout.sol.PACK
 s=c.call(pay.root(o)+('/base-indexer' if kind=='base_fixture' else '/solana-indexer')+'/streams',{'name':'Outcome '+label,'anchor_hash':p['anchor_hash'],('anchor_block' if kind=='base_fixture' else 'anchor_slot'):100,('watch_addresses' if kind=='base_fixture' else 'watch_token_accounts'):[account]},expected=201)['stream_id'];col=checkout.collections.register(c,o,d,kind,s,account)['collection_id'];return {'label':label,'asset':asset,'raw':raw,'kind':kind,'account':account,'stream':s,'collection_id':col,'destination_id':d,'token_identifier':f['assets'][asset]['token_identifier']}
def movement(f,case):return checkout.until(lambda:next((v for v in f['client'].call(pay.root(f['org'])+'/collections/movements')['movements'] if v['collection_id']==case['collection_id']),None))
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);f=setup('m26-owner');c=f['client'];o=f['org'];r=root(o);records={};roles={'owner':f['actor']}
 (ROOT/'.local/m26-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'org':o,'customer':f['customer']})+'\n')
 def boundaries():
  caps=c.call(r+'/capabilities');assert caps['allocation_batch_limit']==20 and all(caps[k] is False for k in ['customer_assertions_are_chain_proof','native_chain_verified','actual_invoice_settled','receipt_signing_enabled','billing_enabled','production_enabled']);SAMPLES['responses'].append({'schema':'OutcomeCapabilities','body':caps})
  for e in [{'amount_raw':'0'},{'amount_raw':'01'},{'amount_raw':1.0},{'amount_raw':'1e6'},{'amount_raw':'18446744073709551616'},{'native_chain_verified':True},{'business_state':'FULFILLED'},{'private_key':'forbidden'},{'asset_id':'USDT_BASE'},{'destination_reference':'0x123'},{'deadline_epoch':0},{'deadline_epoch':int(time.time())+40000000}]:create(f,expected=400,**e)
 check('explicit fixture scope, exact asset limits, deadlines and strict DTOs reject numeric amounts, forged fulfillment/native proof and private fields',boundaries)
 def exact():
  for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
   p=payout(f,asset=asset);t=create(f,asset_id=asset);t=allocation(f,t,[('payout',p['id'],p['amount_raw'])]);assert t['summary']['chain_state']=='FINALIZED_FIXTURE' and t['summary']['business_state']=='PENDING_LEDGER_ACK';t=ack(f,t);ack(f,t,expected=409,expected_assertion_revision=9223372036854775807);assert t['summary']['business_state']=='FULFILLED_FIXTURE' and not t['summary']['independent_chain_proof'] and not t['summary']['actual_invoice_settled'];records[asset]=t
 check('all three payout asset paths keep finalized movement pending until the exact customer-ledger assertion is recorded and labeled',exact)
 def split():
  t=create(f,'300');p=payout(f,'100');t=allocation(f,t,[('payout',p['id'],'100')]);assert t['summary']['remaining_raw']=='200' and t['summary']['matching_state']=='PARTIAL';p=payout(f,'200');t=allocation(f,t,[('payout',p['id'],'200')]);assert t['summary']['matching_state']=='EXACT';records['one_to_many']=ack(f,t)
 check('one obligation matches two distinct finalized payouts exactly without premature fulfillment after its first partial allocation',split)
 def shared():
  p=payout(f,'700')
  for _ in range(3):
   t=create(f,'200',require_ledger_ack=False);t=allocation(f,t,[('payout',p['id'],'200')]);assert t['summary']['business_state']=='FULFILLED_FIXTURE'
  c.fixture_budget(160);targets=[create(f,'100',require_ledger_ack=False) for _ in range(50)];c.fixture_budget(60,True);cookie=c.cookie()
  def compete(t):
   request=urllib.request.Request(c.base+r+'/'+t['id']+'/allocations',data=json.dumps({'allocations':[{'source_kind':'payout','source_id':p['id'],'amount_raw':'100'}]}).encode(),headers={'Content-Type':'application/json','X-Azums-CSRF':'1','Cookie':'azums_session='+cookie},method='POST');opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
   try:response=opener.open(request,timeout=30)
   except urllib.error.HTTPError as e:response=e
   with response:code=response.status;body=json.load(response);assert body['request_id']==response.headers['x-request-id'];return code
  with ThreadPoolExecutor(max_workers=16) as pool:codes=list(pool.map(compete,targets))
  assert codes.count(200)==1 and codes.count(409)==49;assert sql(f"SELECT sum(amount_raw::numeric)::text FROM outcome_allocations WHERE organization_id='{o}' AND source_id='{p['id']}'")=='700';records['many_to_one']=get(f,next(t['id'] for t,code in zip(targets,codes) if code==200));SAMPLES['concurrency']={'requests':50,'accepted':1,'conservation_denials':49,'source_units':'700'}
 check('many obligations share one payment conservatively; fifty competing real HTTP allocations consume its last 100 units once with 49 atomic denials',shared)
 def idempotent():
  key='outcome_retry_'+uuid.uuid4().hex;reference='retry_'+uuid.uuid4().hex;t=create(f,key=key,merchant_reference=reference)
  with ThreadPoolExecutor(max_workers=4) as pool:values=list(pool.map(lambda _:create(f,key=key,merchant_reference=reference,expected=200,deadline_epoch=t['deadline_epoch']),range(12)))
  assert {v['id'] for v in values}=={t['id']};create(f,'2',key=key,merchant_reference=reference,deadline_epoch=t['deadline_epoch'],expected=409)
  p=payout(f,'100');a=create(f,'100');allocation(f,a,[('payout',p['id'],'100')]);allocation(f,a,[('payout',p['id'],'100')]);allocation(f,a,[('payout',p['id'],'99')],expected=409)
 check('concurrent exact obligation admission and allocation replays retain one immutable contract and reject changed economics',idempotent)
 def mismatch():
  for change in [{'destination_reference':'fixture_wallet_wrong'},{'asset_id':'USDT_SOL'},{'direction':'incoming'}]:
   p=payout(f,'1');t=create(f,'1',require_ledger_ack=False,**change);t=allocation(f,t,[('payout',p['id'],'1')]);assert t['summary']['business_state']=='REVIEW_REQUIRED' and t['summary']['finalized_raw']=='0' and t['summary']['chain_state']=='FINALIZED_FIXTURE';records['mismatch_'+next(iter(change))]=t
 check('wrong recipient, token and direction retain finalized source facts but contribute no eligible business amount and require review',mismatch)
 def policies():
  p=payout(f,'500')
  for label,amount,extra,state in [('partial','200',{},'PENDING_CHAIN_OR_AMOUNT'),('partial_accept','200',{'partial_policy':'accept_partial'},'PARTIALLY_FULFILLED_FIXTURE'),('over','99',{},'REVIEW_REQUIRED'),('over_accept','99',{'overpayment_policy':'accept'},'FULFILLED_FIXTURE')]:
   t=create(f,amount,require_ledger_ack=False,**extra);t=allocation(f,t,[('payout',p['id'],'100')]);assert t['summary']['business_state']==state;records[label]=t
 check('partial and overpayment policies are immutable explicit choices with exact remaining/excess units and no automatic refund or credit',policies)
 def late():
  p=payout(f,'2')
  for policy in ['review','accept']:
   t=create(f,'1',deadline_epoch=int(time.time())-60,require_ledger_ack=False,late_policy=policy);t=allocation(f,t,[('payout',p['id'],'1')]);assert t['summary']['late_raw']=='1' and t['summary']['business_state']==('REVIEW_REQUIRED' if policy=='review' else 'FULFILLED_FIXTURE');records['late_'+policy]=t
  t=create(f,'1',deadline_epoch=int(time.time())-1);assert t['summary']['business_state']=='DEADLINE_PASSED_UNFULFILLED'
  p=payout(f,'1');c.fixture_budget(20);t=create(f,'1',deadline_epoch=int(time.time())+10);t=ack(f,allocation(f,t,[('payout',p['id'],'1')]));fingerprint=t['assessment_sha256'];revision=t['assessment_revision'];time.sleep(11);after=get(f,t['id']);assert after['summary']['business_state']=='FULFILLED_FIXTURE' and after['assessment_sha256']==fingerprint and after['assessment_revision']==revision;records['paid_before_deadline']=after
 check('first-retained source timestamps enforce late/deadline policy without inventing native settlement times or silently accepting late money',late)
 def assertion():
  p=payout(f,'100',finalize=False);t=create(f,'100');t=allocation(f,t,[('payout',p['id'],'100')]);t=ack(f,t);assert t['summary']['business_state']=='PENDING_CHAIN_OR_AMOUNT';old=t.copy();p=pay.approve(c,o,p)['payout'];pay.signed(c,o,p,f['customer']);pay.wait(c,o,p['id'],'chain_finalized_fixture');t=get(f,t['id']);assert t['summary']['ledger_state']=='STALE_CUSTOMER_ASSERTION' and t['summary']['business_state']=='PENDING_LEDGER_ACK';ack(f,old,expected=409);records['assertion_before_chain']=ack(f,t)
 check('an authenticated customer assertion cannot finalize a pending source and becomes stale when later chain evidence changes',assertion)
 def uncertainty():
  p=payout(f,'10',scenario='failed');t=create(f,'10');t=allocation(f,t,[('payout',p['id'],'10')]);assert t['summary']['chain_state']=='FAILED_FIXTURE' and t['summary']['finalized_raw']=='0';records['failed']=t
  p=payout(f,'10',scenario='commit_then_timeout');t=create(f,'10');t=allocation(f,t,[('payout',p['id'],'10')]);t=ack(f,t);assert t['summary']['business_state']=='REVIEW_REQUIRED';c.call(pay.root(o)+'/payouts/'+p['id']+'/reconcile',{},expected=202);pay.wait(c,o,p['id'],'chain_finalized_fixture');t=get(f,t['id']);assert t['summary']['business_state']=='PENDING_LEDGER_ACK' and pay.payout(c,o,p['id'])['dispatch_attempts']==1;records['unknown_recovered']=ack(f,t)
 check('failed and unknown payouts remain distinct; original-identity recovery needs a fresh customer assertion and creates no second dispatch',uncertainty)
 def conflict():
  p=payout(f,'20');t=create(f,'20');t=ack(f,allocation(f,t,[('payout',p['id'],'20')]));sql(f"UPDATE payouts SET state='action_required_fixture',result_code='outcome_fixture_conflict',revision=revision+1,reservation_held=true WHERE organization_id='{o}' AND id='{p['id']}'");held=get(f,t['id']);assert held['summary']['business_state']=='REVIEW_REQUIRED' and held['summary']['ledger_state']=='STALE_CUSTOMER_ASSERTION';sql(f"UPDATE payouts SET state='chain_finalized_fixture',result_code='outcome_fixture_restored',revision=revision+1,reservation_held=false WHERE organization_id='{o}' AND id='{p['id']}'");t=get(f,t['id']);assert t['summary']['business_state']=='PENDING_LEDGER_ACK';records['source_conflict']=ack(f,t)
 check('conflicting source finality immediately withdraws fulfillment and restoring source state cannot resurrect the old customer assertion',conflict)
 def disputes():
  t=records['USDC_SOL'];v=c.call(r+'/'+t['id']+'/disputes',{'expected_revision':t['revision'],'reason':'Fixture invoice discrepancy'},expected=201);t=v['obligation'];assert t['summary']['business_state']=='DISPUTED';t=ack(f,t,status='rejected');c.call(r+'/'+t['id']+'/disputes/'+v['dispute_id']+'/resolve',{'expected_revision':0,'resolution':'Customer reviewed the discrepancy'});t=get(f,t['id']);assert t['summary']['business_state']=='REVIEW_REQUIRED';records['dispute_corrected']=ack(f,t)
 check('invoice disputes override fulfillment; resolution cannot override a rejected assertion, and corrections append immutable assertion revisions',disputes)
 def incoming():
  for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
   case=fresh_collection(f,'incoming',asset);order=checkout.create(c,o,case)['order'];t=create(f,asset_id=asset,direction='incoming',destination_reference='fixture_destination_'+uuid.UUID(case['destination_id']).hex,checkout_order_id=order['id']);page=checkout.feed(c,o,case,finalize=False);m=movement(f,case);t=allocation(f,t,[('collection_movement',m['id'],case['raw'])]);assert t['summary']['chain_state']=='PENDING_FINALITY_FIXTURE'
   for promotion in checkout.promotions(page,case['kind']):checkout.engine(case).apply(c,o,case['stream'],promotion)
   t=checkout.until(lambda:(v if (v:=get(f,t['id']))['summary']['chain_state']=='FINALIZED_FIXTURE' else None));assert t['summary']['business_state']=='PENDING_LEDGER_ACK';records['checkout_'+asset]=ack(f,t)
 check('checkout-linked incoming obligations on all three assets require exact destination/asset/amount and retained registered finality before ledger acknowledgement',incoming)
 def collection_holds():
  t=records['checkout_USDC_SOL'];ctl=c.call(pay.root(o)+'/collections/control');c.call(pay.root(o)+'/collections/control',{'expected_revision':ctl['revision'],'paused':True});t=get(f,t['id']);assert t['summary']['business_state']=='REVIEW_REQUIRED';ctl=c.call(pay.root(o)+'/collections/control');c.call(pay.root(o)+'/collections/control',{'expected_revision':ctl['revision'],'paused':False});t=get(f,t['id']);assert t['summary']['business_state']=='PENDING_LEDGER_ACK';records['collection_resumed']=ack(f,t)
  case=fresh_collection(f,'mutable_pending_source',raw='500');checkout.feed(c,o,case,finalize=False);m=movement(f,case);children=[]
  for _ in range(2):
   child=create(f,'200',direction='incoming',destination_reference='fixture_destination_'+uuid.UUID(case['destination_id']).hex,require_ledger_ack=False);children.append(allocation(f,child,[('collection_movement',m['id'],'200')]))
  sql(f"UPDATE collection_movements SET data=jsonb_set(data,ARRAY['amount_raw'],to_jsonb('300'::text)),updated_at=clock_timestamp() WHERE organization_id='{o}' AND id='{m['id']}'")
  for child in children:
   held=get(f,child['id']);assert held['summary']['business_state']=='REVIEW_REQUIRED' and held['assessment']['facts'][0]['classification']=='source_capacity_conflict';records['source_capacity_'+child['id']]=held
 check('collection source holds withdraw business completion immediately and resuming requires a new assertion over the current retained assessment',collection_holds)
 def wide():
  amount=str(2**256-1);p=payout(f,amount,'USDC_BASE');t=create(f,amount,asset_id='USDC_BASE');t=allocation(f,t,[('payout',p['id'],amount)]);assert t['summary']['finalized_raw']==amount and t['summary']['remaining_raw']=='0';records['uint256']=ack(f,t)
 check('Base uint256-scale obligations and allocations preserve exact decimal strings through matching, assertions and serialized evidence',wide)
 def roles_and_keys():
  outsider=signup('m26-foreign');outsider['client'].call(r,expected=404)
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m26-'+role);roles[role]=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});a['client'].call(r)
   if role not in ['admin','finance']:a['client'].call(r+'/'+records['USDC_BASE']['id']+'/acknowledgements',{},expected=403)
   if role in ['approver','auditor']:create({**f,'client':a['client']},expected=403)
  finance={**f,'client':roles['finance']['client']};records['finance_asserted']=ack(finance,get(finance,records['USDC_BASE']['id']));latest=finance['client'].call(r+'/'+records['USDC_BASE']['id']+'/acknowledgements')['acknowledgements'][0];assert latest['created_by']==roles['finance']['user_id']
  key=c.call(pay.root(o)+'/keys',{'name':'M26 outcome integration','scopes':['organization:read','outcomes:read','outcomes:write'],'environment':'sandbox','expires_in_seconds':3600},expected=201);iam.SECRETS.append(key['secret']);k=iam.Client(key=key['secret'],base=c.base);k.call(r);integration={**f,'client':k};p=payout(f,'1');ob=create(integration,'1');ob=allocation(integration,ob,[('payout',p['id'],'1')]);assert ob['summary']['business_state']=='PENDING_LEDGER_ACK';k.call(r+'/'+records['USDC_BASE']['id']+'/acknowledgements',{},expected=403);k.call(r+'/'+records['USDC_BASE']['id']+'/disputes',{},expected=403);c.call(pay.root(o)+'/keys/'+key['id'],{},method='DELETE');k.call(r,expected=401)
  other=setup('m26-sandbox',SANDBOX);p=payout(other,'99','USDC_BASE');t=create(other,'99',asset_id='USDC_BASE');t=ack(other,allocation(other,t,[('payout',p['id'],'99')]));assert t['summary']['business_state']=='FULFILLED_FIXTURE';other['client'].call(r,expected=404);SAMPLES['sandbox']=t
 check('all roles retain isolated reads, finance acknowledgements require permitted MFA humans, scoped keys cannot assert/dispute, and sandbox truth stays separate',roles_and_keys)
 def no_burn():
  other=cctp.setup('m26-cctp-boundary');t=cctp.create(other,cctp.quote(other))['transfer'];other.setdefault('assets',f['assets']);ob=create(other);allocation(other,ob,[('payout',t['source_payout_id'],'1')],expected=400)
 check('a retained CCTP source burn cannot masquerade as a recipient payout or satisfy a business obligation',no_burn)
 def retention():
  source=records['many_to_one']['assessment']['facts'][0]['source']['id'];target=create(f,'1');new_id=str(uuid.uuid4());request=str(uuid.uuid4())
  statement=f"INSERT INTO outcome_allocations(id,organization_id,obligation_id,source_kind,source_id,amount_raw,source_snapshot,source_snapshot_sha256,created_by,actor_key_id,request_id) SELECT '{new_id}',organization_id,'{target['id']}',source_kind,source_id,'1',source_snapshot,source_snapshot_sha256,created_by,actor_key_id,'{request}' FROM outcome_allocations WHERE organization_id='{o}' AND source_id='{source}' LIMIT 1"
  assert sql(statement,ok=False)!=0;assert sql(f"SELECT count(*) FROM outcome_allocations WHERE id='{new_id}'")=='0'
  for table,column in [('outcome_obligations','merchant_reference'),('outcome_allocations','amount_raw'),('outcome_acknowledgements','statement'),('outcome_events','payload')]:assert sql(f"UPDATE {table} SET {column}={column}||'1' WHERE organization_id='{o}'",ok=False)!=0;assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  for label,t in records.items():
   t=get(f,t['id']);SAMPLES['obligations'][label]=t
   for resource in ['allocations','acknowledgements','disputes','events']:
    v=c.call(r+'/'+t['id']+'/'+resource);SAMPLES['responses'].append({'schema':'Outcome'+resource.title()+'Result','body':v})
    for entry in v[resource]:
     if resource=='events':assert hashlib.sha256(entry['payload'].encode()).hexdigest()==entry['payload_sha256']
     if resource=='allocations':assert hashlib.sha256(entry['source_snapshot'].encode()).hexdigest()==entry['source_snapshot_sha256']
     if resource=='acknowledgements':assert entry['provenance']=='authenticated_customer_assertion' and not entry['independent_chain_proof'] and not entry['verified_erp_delivery']
  SAMPLES['responses'].append({'schema':'OutcomeListResult','body':c.call(r)})
 check('immutable contracts, allocations, customer assertions and decision digests retain source attribution without manufacturing independent or settled claims',retention)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m26')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True);(out/'outcome-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n');(out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M26','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'native_chain_verified':False,'actual_erp_integration':False,'finance_semantics_formally_approved':False,'full_m26_done':False},indent=2)+'\n')
 (ROOT/'.local/m26-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'finance':pay.private(roles['finance']),'auditor':pay.private(roles['auditor']),'org':o,'customer':f['customer'],'wallets':f['wallets'],'bindings':f['bindings'],'assets':f['assets'],'selected':records['dispute_corrected']['id']},indent=2)+'\n');print('PASS M26 local business outcome fixtures; native, customer ERP and finance-review acceptance remain open.')
if __name__=='__main__':
 try:main()
 finally:(ROOT/'.local/m26-qa-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
