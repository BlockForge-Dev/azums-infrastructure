"""Fixture checkout scenarios. Never constructs a payment address or signs funds."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import base64,copy,hashlib,hmac,json,os,threading,time,uuid
import check_v2_m11 as signer
import check_v2_m12 as wallets
import check_v2_m13 as destinations
import check_v2_m14 as sol
import check_v2_m15 as base
import check_v2_m16 as collections
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return '/v1/organizations/'+o
def idem():return {'Idempotency-Key':'checkout_'+uuid.uuid4().hex}
def until(fn,timeout=100):
 end=time.monotonic()+timeout
 while time.monotonic()<end:
  value=fn()
  if value:return value
  time.sleep(.7)
 raise AssertionError('checkout fixture state timed out')
def pace(c):
 original=c.call;lock=threading.Lock();counter={'window':int(time.time()//60),'count':0}
 def reserve(n=50):
  while True:
   with lock:
    w=int(time.time()//60)
    if counter['window']!=w:counter.update(window=w,count=0)
    if counter['count']+n<235:return
   time.sleep(min(1,60-time.time()%60+.05))
 def call(path,*args,**kwargs):
  if path.startswith('/v1/organizations'):
   while True:
    with lock:
     w=int(time.time()//60)
     if counter['window']!=w:counter.update(window=w,count=0)
     if counter['count']<235:counter['count']+=1;break
    time.sleep(min(1,60-time.time()%60+.05))
  return original(path,*args,**kwargs)
 c.call=call;c.fixture_budget=reserve;return c
def b58(raw):
 alphabet='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';n=int.from_bytes(raw,'big');result=''
 while n:n,r=divmod(n,58);result=alphabet[r]+result
 return '1'*(len(raw)-len(raw.lstrip(b'\0')))+result
def public_id(label,size=32):
 raw=hashlib.sha512(('PUBLIC-NON-KEY-CHECKOUT-FIXTURE|'+label).encode()).digest()[:size]
 return b58(raw) if size in [32,64] else '0x'+raw[:20].hex()
def replace(v,changes):
 if isinstance(v,dict):return {k:replace(x,changes) for k,x in v.items()}
 if isinstance(v,list):return [replace(x,changes) for x in v]
 return changes.get(v,v) if isinstance(v,str) else v
def sol_amount(p,amount_raw,number=101):
 for peer in ['primary','secondary']:
  tx=p['blocks'][0][peer]['block']['result']['transactions'][0];info=tx['transaction']['message']['instructions'][0]['parsed']['info'];info['tokenAmount']['amount']=amount_raw;info['tokenAmount']['uiAmountString']=decimal(amount_raw);keys=[k['pubkey'] if isinstance(k,dict) else k for k in tx['transaction']['message']['accountKeys']];source=keys.index(info['source']);destination=keys.index(info['destination']);prior=(number-101)*int(amount_raw)
  for field,after in [('preTokenBalances',False),('postTokenBalances',True)]:
   for balance in tx['meta'][field]:
    if balance['accountIndex']==source:value=2**64-1-prior-(int(amount_raw) if after else 0)
    elif balance['accountIndex']==destination:value=prior+(int(amount_raw) if after else 0)
    else:continue
    balance['uiTokenAmount']['amount']=str(value);balance['uiTokenAmount']['uiAmountString']=decimal(str(value))
 return p
def page(case,amount_raw=None,number=101,parent=None,revision=0):
 """One incoming observation. Synthetic hashes are not transaction signatures."""
 amount_raw=amount_raw or case['raw'];label=case['label']+':'+str(number)+':'+amount_raw
 if case['kind']=='solana_fixture':
  original=next(x['page'] for x in sol.PACK['cases'] if x['valid'] and x['event_count']==1);example=sol.PACK['expected_transfers'][0]
  original_hash=original['blocks'][0]['primary']['block']['result']['blockhash'];newhash=public_id(label+':block');p=replace(copy.deepcopy(original),{example['destination_token_account']:case['account'],example['signature']:public_id(label+':transaction',64),original_hash:newhash,example['amount_raw']:amount_raw,example['mint']:case['token_identifier']})
  p.update(expected_revision=revision,anchor_slot=number-1,anchor_hash=parent or sol.PACK['anchor_hash']);obs=p['blocks'][0];obs['slot']=number
  for peer in ['primary','secondary']:
   q=obs[peer];q['produced_slots']['result']=[number];block=q['block']['result'];block.update(previousBlockhash=p['anchor_hash'],parentSlot=number-1,blockHeight=number);q['statuses']['result']['context']['slot']=number+10
   for status in q['statuses']['result']['value']:status['slot']=number
  return sol_amount(p,amount_raw,number)
 original=base.PACK['stream_pages'][0];p=copy.deepcopy(original);p.update(expected_revision=revision,anchor_block=number-1,anchor_hash=parent or base.PACK['anchor_hash']);obs=p['blocks'][0];newhash='0x'+hashlib.sha256((label+':block').encode()).hexdigest();newtx='0x'+hashlib.sha256((label+':transaction').encode()).hexdigest()
 for peer in ['primary','secondary']:
  q=obs[peer];oldblock=q['block']['result'];oldtx=oldblock['transactions'][0];oldreceipt=q['receipts'][0];q=replace(q,{oldblock['hash']:newhash,oldtx['hash']:newtx});obs[peer]=q;block=q['block']['result'];block.update(number=hex(number),parentHash=p['anchor_hash']);block['transactions']=block['transactions'][:1];tx=block['transactions'][0];tx.update(blockNumber=hex(number),nonce=hex(number-101));q['receipts']=q['receipts'][:1];receipt=q['receipts'][0]['result'];receipt['blockNumber']=hex(number)
  for log in receipt['logs']:log['blockNumber']=hex(number)
  receipt['logs'][1]['topics'][2]='0x'+case['account'][2:].rjust(64,'0');receipt['logs'][1]['data']='0x'+hex(int(amount_raw))[2:].zfill(64);receipt['logs'][2]['data']='0x'+'0'*64
  q['logs']['result']=[copy.deepcopy(log) for log in receipt['logs'] if log['address'].lower()==case['token_identifier'].lower()];q['level_block']['result']=copy.deepcopy(block)
 return p
def promotions(p,kind):
 result=[];q=copy.deepcopy(p)
 if kind=='solana_fixture':
  q.update(expected_revision=p['expected_revision']+1,mode='finalize',anchor_slot=p['blocks'][0]['slot'],anchor_hash=p['blocks'][0]['primary']['block']['result']['blockhash']);q['blocks'][0]['commitment']='finalized'
  for peer in ['primary','secondary']:
   for s in q['blocks'][0][peer]['statuses']['result']['value']:s.update(confirmationStatus='finalized',confirmations=None)
  return [q]
 q.update(expected_revision=p['expected_revision']+1,mode='promote',anchor_block=int(p['blocks'][0]['primary']['block']['result']['number'],16),anchor_hash=p['blocks'][0]['primary']['block']['result']['hash'])
 for i,level in enumerate(['safe','finalized']):
  q=copy.deepcopy(q);q['expected_revision']=p['expected_revision']+1+i;q['blocks'][0]['finality']=level
  for peer in ['primary','secondary']:q['blocks'][0][peer]['level_tag']=level
  result.append(q)
 return result
def engine(case):return sol if case['kind']=='solana_fixture' else base
def feed(c,o,case,raw=None,number=101,parent=None,revision=0,finalize=True):
 p=page(case,raw,number,parent,revision);e=engine(case);e.apply(c,o,case['stream'],p)
 if finalize:
  for q in promotions(p,case['kind']):e.apply(c,o,case['stream'],q)
 return p
def order(c,o,id):return c.call(root(o)+'/payment-orders/'+id)['orders'][0]
def await_order(c,o,id,state):return until(lambda:v if (v:=order(c,o,id))['state']==state else None)
def public(path,env=LOCAL,status=200):return iam.Client(base='http://127.0.0.1:'+env['AZUMS_API_PORT']).call(path.replace('/checkout/','/v1/checkout/'),expected=status)
def decimal(raw):
 s=raw.zfill(7);fraction=s[-6:].rstrip('0');return s[:-6]+('.'+fraction if fraction else '')
def create(c,o,case,amount=None,seconds=3600,key=None,status=201,reference=None,extra=None):
 body={'collection_id':case['collection_id'],'merchant_reference':reference or case['label'],'amount':amount or decimal(case['raw']),'title':'Sandbox '+case['label'],'expires_in_seconds':seconds};body.update(extra or {})
 return c.call(root(o)+'/payment-orders',body,headers=key or idem(),expected=status)
def private(a):return {k:a[k] for k in ['email','password','seed','recovery','user_id']}
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);owner=signup('m17-owner');c=pace(owner['client']);o=c.call('/v1/organizations',{'name':'M17 Merchant Sandbox'},expected=201)['organization']['id'];r=root(o)
 stranger=signup('m17-stranger');f=stranger['client'];other=f.call('/v1/organizations',{'name':'M17 Other Tenant'},expected=201)['organization']['id']
 assets={a['asset_id']:{**a,'version':a['asset_version']} for a in c.call(r+'/registry')['registry']['assets']};name='m17_'+uuid.uuid4().hex[:12];pub=signer.init(LOCAL,name)['public_key'];bindings={n:wallets.connect(c,o,pub,name,network=n) for n in ['solana-mainnet','base-mainnet']};cases={};orders={};roles={'owner':owner};hook=collections.endpoint(c,o,'Checkout events');gap={}
 def fresh(label,asset='USDC_SOL',raw='1000000',client=c,org=o,env=LOCAL,binding=None):
  network='base-mainnet' if asset=='USDC_BASE' else 'solana-mainnet';kind='base_fixture' if asset=='USDC_BASE' else 'solana_fixture';account=('0x'+hashlib.sha256((label+uuid.uuid4().hex).encode()).hexdigest()[:40]) if asset=='USDC_BASE' else public_id(label+uuid.uuid4().hex)
  w=wallets.create(client,org,binding or bindings[network],customer='m17_private_'+uuid.uuid4().hex[:16])['wallet_id'];wallets.wait(client,org,w);d=destinations.assign(client,org,w,assets[asset])['destination_id']
  p=base.PACK if kind=='base_fixture' else sol.PACK;body={'name':'Checkout '+label,'anchor_hash':p['anchor_hash'],('anchor_block' if kind=='base_fixture' else 'anchor_slot'):100,('watch_addresses' if kind=='base_fixture' else 'watch_token_accounts'):[account]};s=client.call(root(org)+('/base-indexer' if kind=='base_fixture' else '/solana-indexer')+'/streams',body,expected=201)['stream_id'];col=collections.register(client,org,d,kind,s,account)['collection_id'];value={'label':label,'asset':asset,'raw':raw,'kind':kind,'account':account,'stream':s,'collection_id':col,'destination_id':d,'token_identifier':assets[asset]['token_identifier']};cases[label]=value;return value
 def caps():
  assert 'clock_timestamp' in sql("SELECT column_default FROM information_schema.columns WHERE table_name='collection_movements' AND column_name='created_at'")
  caps=c.call(r+'/checkout/capabilities');assert caps['assets']==['USDC_SOL','USDT_SOL','USDC_BASE'] and caps['single_exact_asset_per_order'] and not caps['implicit_fiat_conversion'] and not caps['wallet_connection_enabled'] and not caps['live_payments_enabled']
  assert c.call(r+'/checkout/settings')['merchant']['display_name']=='M17 Merchant Sandbox'
  c.call(r+'/checkout/settings',{'expected_revision':0,'display_name':'M17 First Merchant','accent':'purple'},method='PATCH');c.call(r+'/checkout/settings',{'expected_revision':0,'display_name':'Stale','accent':'green'},method='PATCH',expected=409)
 check('exact three-asset checkout capabilities, unverified merchant identity and revision-fenced branding expose no real address, wallet, credit or FX',caps)
 def create_three():
  for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
   case=fresh('eligible_'+asset,asset);orders[asset]=create(c,o,case)['order'];v=public(orders[asset]['checkout_path'])['checkout'];assert v['amount_raw']=='1000000' and v['asset_id']==asset and v['merchant']['display_name']=='M17 First Merchant'
   for field in ['organization_id','collection_id','merchant_reference','checkout_path','public_token_hash','public_token_cipher','observed_account','customer_reference']:assert field not in v
   assert v['receiving_address'] is None and v['payment_qr'] is None and not v['wallet_connection_enabled'] and not v['actual_deposit_verified']
 check('three fresh immutable customer collection claims create read-only public checkout links with minimal payer data',create_three)
 def snapshot():
  c.call(r+'/checkout/settings',{'expected_revision':1,'display_name':'M17 Updated Merchant','accent':'blue'},method='PATCH')
  for v in orders.values():assert order(c,o,v['id'])['merchant']['display_name']=='M17 First Merchant'
  assert json.loads(sql(f"SELECT asset_snapshot::text FROM payment_orders WHERE id='{orders['USDC_SOL']['id']}'"))['asset_version']==assets['USDC_SOL']['asset_version']
 check('existing orders retain merchant and complete asset metadata snapshots after branding changes',snapshot)
 def positive():
  for asset,v in orders.items():
   case=cases['eligible_'+asset];p=feed(c,o,case,finalize=False);pending=await_order(c,o,v['id'],'pending_finality_fixture');assert pending['summary']['finalized_on_time_raw']=='0' and pending['summary']['pending_on_time_raw']=='1000000'
   qs=promotions(p,case['kind'])
   for i,q in enumerate(qs):
    engine(case).apply(c,o,case['stream'],q)
    if len(qs)==2 and i==0:assert order(c,o,v['id'])['state']=='pending_finality_fixture'
   done=await_order(c,o,v['id'],'paid_fixture');assert done['summary']['remaining_raw']=='0' and not done['merchant_invoice_settled'] and not done['financial_credit_created']
 check('Solana USDC/USDT and Base USDC move from observed/pending to paid_fixture only after exact registered fixture finality; Base safe is insufficient',positive)
 def partial():
  case=fresh('split_payment',raw='1000000');v=orders['partial']=create(c,o,case,amount='2')['order'];p=feed(c,o,case);first=await_order(c,o,v['id'],'partially_paid_fixture');assert first['summary']['remaining_raw']=='1000000'
  h=p['blocks'][0]['primary']['block']['result']['blockhash'];q=feed(c,o,case,number=102,parent=h,revision=2,finalize=False);await_order(c,o,v['id'],'pending_finality_fixture')
  for promotion in promotions(q,case['kind']):engine(case).apply(c,o,case['stream'],promotion)
  done=await_order(c,o,v['id'],'paid_fixture');assert done['summary']['finalized_on_time_raw']=='2000000' and len(c.call(r+'/payment-orders/'+v['id']+'/allocations')['allocations'])==2
 check('two distinct partial transfers add exactly once; a pending second part never prematurely completes the order',partial)
 def excess():
  case=fresh('overpayment',raw='1000001');v=orders['overpaid']=create(c,o,case,amount='1')['order'];feed(c,o,case);done=await_order(c,o,v['id'],'overpaid_fixture');assert done['summary']['overpaid_raw']=='1' and done['summary']['review_required'] and not done['merchant_invoice_settled']
 check('overpayment exposes the exact excess and requires review without automatic refund or invoice settlement',excess)
 def huge():
  maximum=str(2**256-1);case=fresh('uint256_cumulative','USDC_BASE',maximum);v=orders['huge']=create(c,o,case)['order'];p=feed(c,o,case);await_order(c,o,v['id'],'paid_fixture');h=p['blocks'][0]['primary']['block']['result']['hash'];feed(c,o,case,number=102,parent=h,revision=3);done=await_order(c,o,v['id'],'overpaid_fixture');assert done['summary']['finalized_on_time_raw']==str(2*(2**256-1)) and done['summary']['overpaid_raw']==maximum
 check('Base checkout preserves uint256-scale requested amounts and a cumulative sum above uint256 without floating-point conversion',huge)
 def expiry_late():
  case=fresh('late_payment');v=orders['late']=create(c,o,case,seconds=2)['order'];await_order(c,o,v['id'],'expired_fixture');feed(c,o,case);late=await_order(c,o,v['id'],'late_payment_fixture');assert late['summary']['finalized_on_time_raw']=='0' and late['summary']['late_observed_raw']=='1000000' and late['summary']['remaining_raw']=='1000000' and late['summary']['link_expired'] and late['summary']['review_required']
 check('actual link expiry remains distinct from late retained funds; late amounts remain visible and never silently mark an order paid',expiry_late)
 def pending_expiry():
  c.fixture_budget(60)
  case=fresh('pending_at_expiry');v=orders['pending_expiry']=create(c,o,case,seconds=15)['order'];p=feed(c,o,case,finalize=False);await_order(c,o,v['id'],'pending_finality_fixture');until(lambda:int(time.time())>v['expires_at_epoch']);assert order(c,o,v['id'])['state']=='pending_finality_fixture'
  for q in promotions(p,case['kind']):engine(case).apply(c,o,case['stream'],q)
  done=await_order(c,o,v['id'],'paid_fixture');assert done['summary']['link_expired'] and done['summary']['late_observed_raw']=='0'
 check('a transfer first retained before expiry may finalize afterward under the explicit timing policy, with expiry still visible as a separate fact',pending_expiry)
 def wrong():
  case=fresh('wrong_token');v=orders['wrong']=create(c,o,case)['order'];other_asset=copy.deepcopy(case);other_asset['token_identifier']=assets['USDT_SOL']['token_identifier'];feed(c,o,other_asset);done=await_order(c,o,v['id'],'wrong_asset_fixture');assert done['summary']['wrong_asset_movements']==1 and done['summary']['finalized_on_time_raw']=='0';a=c.call(r+'/payment-orders/'+v['id']+'/allocations')['allocations'][0];assert a['transfer']['asset_id']=='USDT_SOL' and a['classification']=='wrong_asset'
 check('an allowlisted wrong Solana token enters its own review state and is never converted into requested USDC',wrong)
 def history():
  case=fresh('historical_account');ctl=c.call(r+'/collections/control');c.call(r+'/collections/control',{'expected_revision':ctl['revision'],'paused':True})
  try:feed(c,o,case);create(c,o,case,status=409)
  finally:
   ctl=c.call(r+'/collections/control');c.call(r+'/collections/control',{'expected_revision':ctl['revision'],'paused':False})
  case=cases['eligible_USDC_SOL'];create(c,o,case,status=409,reference='reserved_again')
 check('already indexed history cannot be claimed even while matching is paused; dedicated accounts and references remain reserved after use',history)
 duplicate={}
 def duplicates():
  case=fresh('duplicate_admission');key=idem();v=duplicate['order']=create(c,o,case,key=key)['order']
  with ThreadPoolExecutor(max_workers=8) as pool:rows=list(pool.map(lambda _:create(c,o,case,key=key,status=200)['order'],range(100)))
  assert all(x['id']==v['id'] and x['checkout_path']==v['checkout_path'] and x['expires_at_epoch']==v['expires_at_epoch'] for x in rows)
  create(c,o,case,key=key,status=409,amount='2');create(c,o,case,status=409,reference='another_reference')
  for extra in [{'amount':1},{'amount':'0'},{'amount':'1e6'},{'amount':'1.0000001'},{'network_id':'base-mainnet'},{'receiving_address':'0x123'},{'private_key':'forbidden'},{'expires_in_seconds':0}]:create(c,o,case,status=400,extra=extra)
  assert sql(f"SELECT count(*) FROM payment_orders WHERE organization_id='{o}' AND merchant_reference='duplicate_admission'")=='1'
 check('100 concurrent exact admissions return one order/link/deadline; changed economics, reused accounts, floats, precision loss and address/key injection fail',duplicates)
 def worker_recovery():
  case=fresh('worker_gap');v=orders['gap']=create(c,o,case)['order'];compose(LOCAL,'stop','worker',capture=True)
  try:feed(c,o,case);assert order(c,o,v['id'])['state']=='awaiting_payment_fixture'
  finally:compose(LOCAL,'up','-d','--no-build','--pull','never','--scale','worker=2','worker',capture=True)
  done=await_order(c,o,v['id'],'paid_fixture');assert done['summary']['finalized_on_time_raw']=='1000000';gap.update(actual_worker_disconnect=True,retained_source_recovered=True,actual_hour_gap_elapsed=False)
 check('retained chain history survives an actual collection/checkout worker disconnect and resumes into one exact allocation',worker_recovery)
 def signatures():
  event=c.call(r+'/payment-orders/'+orders['USDC_SOL']['id']+'/events')['events'][0];event_id=event['id'];until(lambda:sql(f"SELECT count(*) FROM webhook_deliveries WHERE organization_id='{o}' AND event_id='{event_id}' AND state='delivered'")=='1')
  receipt=next(x for x in c.call(r+'/webhooks/receipts')['receipts'] if x['event_id']==event_id);expected=collections.signed(hook['secret'],event_id,receipt['payload'].encode(),receipt['webhook_timestamp'])['webhook-signature'];assert hmac.compare_digest(expected,receipt['webhook_signature'])
  detail=c.call(r+'/payment-orders/'+orders['USDC_SOL']['id']+'/events/'+event_id)['events'][0];assert hashlib.sha256(detail['allocation_snapshot'].encode()).hexdigest()==detail['allocation_snapshot_sha256'];assert hashlib.sha256(event['payload'].encode()).hexdigest()==event['payload_sha256'];assert json.loads(event['payload'])['type']=='checkout.updated_fixture'
  duplicate.update(event=event,receipt=receipt,detail=detail)
  assert sql("SELECT count(*) FROM collection_events c LEFT JOIN fixture_webhook_events g ON g.id=c.id WHERE g.id IS NULL OR c.payload<>g.payload OR c.payload_sha256<>g.payload_sha256")=='0'
 check('independent Python HMAC and snapshot SHA-256 verify signed order events; M16 envelopes migrate byte-for-byte without changing old IDs or payloads',signatures)
 def duplicate_delivery():
  event=duplicate['event'];before=order(c,o,orders['USDC_SOL']['id']);raw=event['payload'].encode()
  with ThreadPoolExecutor(max_workers=8) as pool:acks=list(pool.map(lambda _:collections.receive(hook['endpoint_id'],hook['secret'],event['id'],raw),range(100)))
  assert all(x['duplicate'] and x['fixture_effect_count']==1 for x in acks);after=order(c,o,before['id']);assert after['summary']==before['summary'] and after['revision']==before['revision']
  forged=json.loads(raw);forged['type']='checkout.paid';collections.receive(hook['endpoint_id'],hook['secret'],event['id'],json.dumps(forged).encode(),expected=400)
 check('100 actual duplicate order-webhook requests keep one inbox effect and unchanged order totals/revision; a real checkout.paid claim is rejected',duplicate_delivery)
 def delivery_recovery():
  event=duplicate['event'];d=next(x for x in c.call(r+'/webhooks/deliveries')['deliveries'] if x['event_id']==event['id']);collections.control(c,o,hook['endpoint_id'],'outage');collections.replay(c,o,d['id']);until(lambda:collections.delivery(c,o,d['id'])['state']=='dead_letter',50);collections.control(c,o,hook['endpoint_id']);collections.replay(c,o,d['id']);until(lambda:collections.delivery(c,o,d['id'])['state']=='delivered');assert c.call(r+'/payment-orders/'+orders['USDC_SOL']['id']+'/events/'+event['id'])['events'][0]['payload']==event['payload']
 check('signed checkout notification outages retain bounded retries/dead-letter history and recover the same immutable event on replay',delivery_recovery)
 def access():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m17-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   a['client'].call(r+'/payment-orders');a['client'].call(r+'/checkout/settings');a['client'].call(r+'/payment-orders',{},headers=idem(),expected=400 if role in ['owner','admin','developer','operator'] else 403)
  read=iam.Client(iam.key(c,o,['organization:read','orders:read'])['secret']);read.call(r+'/payment-orders');read.call(r+'/payment-orders',{},headers=idem(),expected=403)
  key=iam.key(c,o,['organization:read','orders:read','orders:write']);writer=iam.Client(key['secret']);writer.call(r+'/payment-orders/'+orders['USDC_SOL']['id']+'/reconcile',{},expected=202);c.call(r+'/keys/'+key['id'],{},method='DELETE');writer.call(r+'/payment-orders',expected=401)
 check('all seven roles, explicit orders scopes and immediate API-key revocation protect merchant configuration, order creation and rescan',access)
 def isolation():
  id=orders['USDC_SOL']['id'];f.call(root(other)+'/payment-orders/'+id,expected=404);f.call(root(other)+'/payment-orders/'+id+'/events',expected=404);f.call(root(other)+'/payment-orders/'+id+'/allocations',expected=404);create(f,other,cases['eligible_USDC_SOL'],status=404);c.call(root(other)+'/payment-orders',expected=404);assert not f.call(root(other)+'/payment-orders')['orders']
  public(orders['USDC_SOL']['checkout_path'],SANDBOX,status=404);public('/checkout/'+uuid.uuid4().hex*2,status=404)
 check('foreign order/collection/evidence identifiers remain tenant-isolated; a public link grants only its minimal read view and cannot cross physical environments',isolation)
 sandbox={}
 def environment():
  a=signup('m17-sandbox',SANDBOX);s=a['client'];so=s.call('/v1/organizations',{'name':'M17 Separate Sandbox'},expected=201)['organization']['id'];customer='m17_'+uuid.uuid4().hex[:12];public_key=signer.init(SANDBOX,customer)['public_key'];binding=wallets.connect(s,so,public_key,customer,SANDBOX);case=fresh('sandbox_order',client=s,org=so,env=SANDBOX,binding=binding);v=create(s,so,case)['order'];feed(s,so,case);await_order(s,so,v['id'],'paid_fixture');assert public(v['checkout_path'],SANDBOX)['checkout']['state']=='paid_fixture';public(v['checkout_path'],LOCAL,status=404);sandbox.update(account=private(a),organization_id=so,order_id=v['id'],checkout_path=v['checkout_path'])
 check('the independently isolated sandbox completes its own order/collection/checkout flow without sharing local public links or tenant records',environment)
 def conflict():
  case=cases['eligible_USDC_SOL'];old=duplicate['event'];stream=c.call(r+'/solana-indexer/streams',{'name':'Conflicting checkout observer','anchor_slot':100,'anchor_hash':sol.PACK['anchor_hash'],'watch_token_accounts':[case['account']]},expected=201)['stream_id'];p=sol_amount(page(case),'999999');sol.apply(c,o,stream,p);held=await_order(c,o,orders['USDC_SOL']['id'],'review_fixture');assert held['summary']['conflicting_movements']>=1 and held['summary']['review_required'];assert c.call(r+'/payment-orders/'+orders['USDC_SOL']['id']+'/events/'+old['id'])['events'][0]['payload']==old['payload']
 check('conflicting later source evidence moves the checkout to review while preserving earlier immutable signed state and allocation snapshots',conflict)
 def retention():
  id=orders['USDC_SOL']['id'];event=duplicate['event']['id']
  for statement in [f"UPDATE payment_orders SET amount_raw='2' WHERE id='{id}'",f"UPDATE payment_orders SET brand_snapshot='{{}}'::jsonb WHERE id='{id}'",f"UPDATE payment_orders SET asset_snapshot=jsonb_set(asset_snapshot,'{{symbol}}','\"FAKE\"'::jsonb) WHERE id='{id}'",f"UPDATE payment_orders SET public_token_hash='changed' WHERE id='{id}'",f"UPDATE payment_orders SET summary=jsonb_set(summary,'{{financial_credit_created}}','true'::jsonb),revision=revision+1 WHERE id='{id}'",f"DELETE FROM payment_orders WHERE id='{id}'",f"UPDATE payment_order_events SET allocation_snapshot='[]' WHERE id='{event}'",f"UPDATE fixture_webhook_events SET payload='{{}}' WHERE id='{event}'",f"DELETE FROM payment_order_events WHERE id='{event}'"]:assert sql(statement,ok=False)!=0
  c.call(r+'/production/activate',{},expected=403);assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('database guards retain order economics, asset/merchant snapshots, public link identity and signed history; even direct credit/production claims remain blocked',retention)
 fresh_cases={asset:fresh('browser_'+asset,asset) for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']}
 for case in fresh_cases.values():case['page']=page(case);case['promotions']=promotions(case['page'],case['kind'])
 def telemetry():
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab',capture=True).stdout.decode();assert all(x not in logs for x in iam.SECRETS+[hook['secret']] if x),'credential leaked (values omitted)'
  assert any(e['action']=='checkout.fixture_state_changed' for e in c.call(r+'/audit')['events'])
 check('attributable state audit and credential-free telemetry cover the complete fixture checkout flow without enabling real payments or settlement',telemetry)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m17')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 fixture={'owner':private(owner),'auditor':private(roles['auditor']),'organization_id':o,'other_organization_id':other,'customer':name,'bindings':bindings,'secret':hook['secret'],'endpoint_id':hook['endpoint_id'],'cases':cases,'orders':orders,'fresh_cases':fresh_cases,'sandbox':sandbox};(ROOT/'.local/m17-fixtures.json').write_text(json.dumps(fixture,indent=2)+'\n')
 report={'milestone':'V2 M17','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'source_mode':'rpc_shaped_fixture','actual_deposits_verified':0,'financial_credits':0,'wallet_connections':0,'merchant_invoice_settlement':False,'live_payments_enabled':False,'public_checkout_privacy':'minimal read-only capability; no customer identity, organization/collection IDs or observed account','timing_policy':'first_retained_fixture_movement','actual_worker_gap':gap}
 (out/'api-checks.json').write_text(json.dumps(report,indent=2)+'\n');samples=[]
 for label,v in orders.items():
  current_order=order(c,o,v['id']);events=c.call(r+'/payment-orders/'+v['id']+'/events')['events'];samples.append({'scenario':label,'order':current_order,'public_checkout':public(v['checkout_path'])['checkout'],'events':events})
 (out/'checkout-scenarios.json').write_text(json.dumps({'mode':'fixture_only','scenarios':samples,'financial_credits':0},indent=2)+'\n');(out/'signed-order-sample.json').write_text(json.dumps({'event':duplicate['event'],'receipt':duplicate['receipt'],'detail':duplicate['detail'],'financial_credits':0},indent=2)+'\n')
 print(f'M17: {len(CHECKS)} fixture checkout groups PASS; real address, payer wallet and verified payment/settlement gates remain open.',flush=True)
if __name__=='__main__':main()
