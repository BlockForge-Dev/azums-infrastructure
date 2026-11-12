"""Retained fixture collection pipeline; never verifies or credits real funds.

Secrets are kept only in ignored .local. Independent Python HMAC checks use the
exact Rust-produced payload bytes, not a reconstructed JSON object.
"""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import base64,copy,hashlib,hmac,json,os,time,urllib.request,urllib.error,uuid
import check_v2_m11 as signer
import check_v2_m12 as wallets
import check_v2_m13 as destinations
import check_v2_m14 as sol
import check_v2_m15 as base
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[]
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return '/v1/organizations/'+o
def idem():return {'Idempotency-Key':'m16_'+uuid.uuid4().hex}
def until(fn,timeout=100):
 end=time.monotonic()+timeout
 while time.monotonic()<end:
  v=fn()
  if v:return v
  time.sleep(.6)
 raise AssertionError('M16 retained fixture state timed out')
def count(table,o,extra=''):return int(sql(f"SELECT count(*) FROM {table} WHERE organization_id='{uuid.UUID(o)}' "+extra))
def register(c,o,d,kind,s,account,key=None,expected=201):return c.call(root(o)+'/collections',{'destination_id':d,'source_kind':kind,'stream_id':s,'observed_account':account},headers=key or idem(),expected=expected)
def endpoint(c,o,name='Fixture receiver',key=None,expected=201):return c.call(root(o)+'/webhooks',{'name':name,'receiver':'local_fixture'},headers=key or idem(),expected=expected)
def control(c,o,e,scenario='accept',enabled=True,expected=200,revision=None):
 row=next(x for x in c.call(root(o)+'/webhooks')['endpoints'] if x['id']==e)
 return c.call(root(o)+'/webhooks/'+e+'/control',{'expected_revision':row['revision'] if revision is None else revision,'enabled':enabled,'scenario':scenario},expected=expected)
def delivery(c,o,id):return c.call(root(o)+'/webhooks/deliveries/'+id)['deliveries'][0]
def replay(c,o,id,expected=202,revision=None):
 d=delivery(c,o,id)
 return c.call(root(o)+'/webhooks/deliveries/'+id+'/replay',{'expected_revision':d['revision'] if revision is None else revision},expected=expected)
def signed(secret,id,raw,t=None):
 t=str(int(time.time()) if t is None else t);key=base64.b64decode(secret.removeprefix('whsec_'))
 return {'webhook-id':id,'webhook-timestamp':t,'webhook-signature':'v1,'+base64.b64encode(hmac.new(key,(id+'.'+t+'.').encode()+raw,hashlib.sha256).digest()).decode()}
def receive(e,secret,id,raw,env=LOCAL,expected=200,headers=None):
 token=(ROOT/env['AZUMS_SECRET_DIRECTORY']/'lab_token').read_text().strip()
 h={'Authorization':'Bearer '+token,'Content-Type':'application/json',**(headers or signed(secret,id,raw))}
 request=urllib.request.Request('http://127.0.0.1:'+env['AZUMS_LAB_PORT']+'/v1/fixture/webhooks/'+e,data=raw,headers=h)
 try:r=urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request,timeout=5)
 except urllib.error.HTTPError as error:r=error
 with r:status=r.status;value=json.load(r)
 assert status==expected,'fixture receiver status mismatch (body omitted)'
 return value
def private(a):return {k:a[k] for k in ['email','password','seed','recovery','user_id']}
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX)
 owner=signup('m16-owner');c=owner['client'];o=c.call('/v1/organizations',{'name':'M16 Collection Sandbox'},expected=201)['organization']['id'];r=root(o)
 stranger=signup('m16-foreign');f=stranger['client'];other=f.call('/v1/organizations',{'name':'M16 Foreign Tenant'},expected=201)['organization']['id']
 assets={a['asset_id']:{**a,'version':a['asset_version']} for a in c.call(r+'/registry')['registry']['assets']}
 customer='m16_'+uuid.uuid4().hex[:12];pub=signer.init(LOCAL,customer)['public_key'];bindings={n:wallets.connect(c,o,pub,customer,network=n) for n in ['solana-mainnet','base-mainnet']}
 ss=sol.create(c,o);bs=base.create(c,o);records=[];hook={};samples=[];roles={'owner':owner}
 def setup():
  caps=c.call(r+'/collections/capabilities');assert caps['assets']==['USDC_SOL','USDT_SOL','USDC_BASE'] and caps['event_type']=='deposit.finalized_fixture' and caps['financial_credits']==0 and not caps['deposit_verified_events'] and not caps['live_webhook_urls']
  groups={}
  for kind,stream,pack in [('solana_fixture',ss,sol.PACK),('base_fixture',bs,base.PACK)]:
   for e in pack['expected_transfers']:groups[(kind,stream,e['asset_id'],e.get('destination_token_account',e.get('recipient')))]=e
  for i,((kind,stream,asset,account),example) in enumerate(groups.items()):
   name=f'm16_customer_{i}';network='base-mainnet' if kind=='base_fixture' else 'solana-mainnet';w=wallets.create(c,o,bindings[network],customer=name)['wallet_id'];wallets.wait(c,o,w)
   d=destinations.assign(c,o,w,assets[asset])['destination_id'];records.append({'kind':kind,'stream':stream,'asset':asset,'account':account,'destination':d,'customer':name,'example':example})
  assert len(records)==4
 check('three-asset capabilities and four immutable customer/destination mappings retain fixture and no-credit boundaries',setup)
 def gap():
  c.call(r+'/collections/control',{'expected_revision':0,'paused':True});sol.apply(c,o,ss,sol.PACK['backfill_page']);base.apply(c,o,bs,base.PACK['backfill_page'])
  # This is a modeled one-hour consumer gap, not one hour of wall-clock transport evidence.
  gap_report.update(simulated_gap_seconds=3600,actual_hour_elapsed=False,indexed_while_matching_paused=200)
  time.sleep(1);assert count('collection_movements',o)==0
  c.call(r+'/collections/control',{'expected_revision':0,'paused':False},expected=409)
  c.call(r+'/collections/control',{'expected_revision':1,'paused':False});until(lambda:count('collection_movements',o)==200)
  assert count('collection_events',o)==0 and len(c.call(r+'/collections/unmatched')['movements'])==200
 gap_report={}
 check('simulated one-hour matching gap recovers all 200 retained observations without a timestamp cursor; unknown customers remain unmatched',gap)
 first_key=idem()
 def pending():
  for i,x in enumerate(records):x['collection_id']=register(c,o,x['destination'],x['kind'],x['stream'],x['account'],key=first_key if i==0 else None)['collection_id']
  until(lambda:count('collection_movements',o,"AND state='pending_finality_fixture'")==200)
  assert count('collection_events',o)==0
  x=records[0];assert register(c,o,x['destination'],x['kind'],x['stream'],x['account'],key=first_key,expected=200)['collection_id']==x['collection_id']
  register(c,o,records[1]['destination'],x['kind'],x['stream'],x['account'],key=first_key,expected=409)
  register(c,o,x['destination'],x['kind'],x['stream'],x['account'],expected=409)
  c.call(r+'/collections',{**{'destination_id':x['destination'],'source_kind':x['kind'],'stream_id':x['stream'],'observed_account':x['account']},'customer_reference':'changed'},headers=idem(),expected=400)
 check('late registration preserves customer identity; pending finality emits no event; exact retry deduplicates and changed/reused mappings fail',pending)
 def finalize():
  p=copy.deepcopy(sol.PACK['finalize_page']);p['expected_revision']=1;sol.apply(c,o,ss,p)
  p=copy.deepcopy(base.PACK['safe_backfill_page']);p['expected_revision']=1;base.apply(c,o,bs,p);assert count('collection_events',o)<=100
  p=copy.deepcopy(base.PACK['finalize_backfill_page']);p['expected_revision']=2;base.apply(c,o,bs,p);until(lambda:count('collection_events',o)==200)
  rows=c.call(r+'/collections/events')['events'];assert len(rows)==200 and count('collection_movements',o,"AND state='attributed_fixture'")==200
  lookup={(x['asset'],x['account']):x for x in records};expected={e['event_key']:e for p in [sol.PACK,base.PACK] for e in p['expected_transfers']}
  for e in rows:
   payload=json.loads(e['payload']);t=payload['data']['transfer'];x=lookup[(t['asset_id'],t['observed_account'])];source=payload['data']['source_evidence'][0];oracle=expected[source['event_key']]
   assert payload['type']=='deposit.finalized_fixture' and not payload['financial_credit_created'] and not payload['chain_signature_verified']
   assert payload['data']['customer_reference']==x['customer'] and payload['data']['destination_id']==x['destination'] and t['amount_raw']==oracle['amount_raw'] and t['asset_version']==oracle['asset_version']
   assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256']
  samples.extend(rows)
 check('200 finality-gated events match independent Solana USDC/USDT and Base USDC raw-unit/customer/asset oracles exactly',finalize)
 def source_dedup():
  duplicate=sol.create(c,o,'Duplicate observer');sol.apply(c,o,duplicate,sol.PACK['backfill_page']);p=copy.deepcopy(sol.PACK['finalize_page']);p['expected_revision']=1;sol.apply(c,o,duplicate,p)
  c.call(r+'/collections/reconcile',{},expected=202);until(lambda:count('collection_movements',o)==200 and count('collection_events',o)==200)
  until(lambda:int(sql(f"SELECT count(*) FROM collection_movements WHERE organization_id='{o}' AND jsonb_array_length(source_evidence)>1"))==100)
  assert {x['id']:x['payload'] for x in c.call(r+'/collections/events')['events']}=={x['id']:x['payload'] for x in samples}
 check('a second retained source stream converges to one logical event per movement and preserves exact signed payload bytes',source_dedup)
 def dispatch_crash():
  compose(LOCAL,'stop','worker',capture=True)
  try:
   key=idem();hook.update(endpoint(c,o,key=key));control(c,o,hook['endpoint_id'],'crash_after_dispatch')
   again=endpoint(c,o,key=key,expected=200);assert again['endpoint_id']==hook['endpoint_id'] and not again['secret_available'] and 'secret' not in again
   c.call(r+'/webhooks',{'name':'Changed','receiver':'local_fixture'},headers=key,expected=409)
  finally:compose(LOCAL,'up','-d','--no-build','--pull','never','--scale','worker=2','worker',capture=True)
  until(lambda:count('webhook_deliveries',o,"AND state='delivered'")==200,160)
  assert count('webhook_deliveries',o)==200
  assert count('webhook_delivery_attempts',o,"AND state='unknown' AND result_code='dispatch_lease_expired'")==1
  assert int(sql(f"SELECT count(DISTINCT lease_owner) FROM webhook_delivery_attempts WHERE organization_id='{o}'"))>=2
  assert count('webhook_fixture_receipts',o)==200
  control(c,o,hook['endpoint_id'])
 check('durable outbox survives an actual worker crash after dispatch; expired claim becomes unknown and two workers deliver 200 unique events',dispatch_crash)
 def verify():
  receipts=c.call(r+'/webhooks/receipts')['receipts'];secret=hook['secret'];assert len(receipts)==200
  for receipt in receipts:
   expected=signed(secret,receipt['event_id'],receipt['payload'].encode(),receipt['webhook_timestamp'])['webhook-signature'];assert hmac.compare_digest(expected,receipt['webhook_signature']) and receipt['fixture_effect_count']==1
 check('independent Python HMAC-SHA256 verifies every Rust receiver signature against exact event ID, timestamp and raw payload',verify)
 chosen=samples[0];e=hook
 def duplicates():
  raw=chosen['payload'].encode();id=chosen['id']
  with ThreadPoolExecutor(max_workers=8) as pool:acks=list(pool.map(lambda _:receive(e['endpoint_id'],e['secret'],id,raw),range(100)))
  assert all(a['duplicate'] and a['fixture_effect_count']==1 for a in acks)
  receipt=next(x for x in c.call(r+'/webhooks/receipts')['receipts'] if x['event_id']==id);assert receipt['request_count']>=101 and receipt['fixture_effect_count']==1 and count('collection_events',o)==200
 check('100 concurrent repeated HTTP deliveries retain one inbox effect, one immutable event and zero financial credits',duplicates)
 def hostile_wire():
  raw=chosen['payload'].encode();id=chosen['id'];h=signed(e['secret'],id,raw)
  receive(e['endpoint_id'],e['secret'],id,raw+b' ',headers=h,expected=400)
  for t in [int(time.time())-600,int(time.time())+600]:receive(e['endpoint_id'],e['secret'],id,raw,headers=signed(e['secret'],id,raw,t),expected=400)
  receive(e['endpoint_id'],e['secret'],id,raw,headers={**h,'webhook-id':str(uuid.uuid4())},expected=400)
  receive(e['endpoint_id'],e['secret'],id,raw,headers={**h,'webhook-signature':'v1,AAAA'},expected=400)
  changed=json.loads(raw);changed['data']['transfer']['amount_raw']='2';changed_raw=json.dumps(changed).encode();receive(e['endpoint_id'],e['secret'],id,changed_raw,expected=400)
  changed=json.loads(raw);changed['environment']='sandbox';receive(e['endpoint_id'],e['secret'],id,json.dumps(changed).encode(),expected=400)
  receive(e['endpoint_id'],e['secret'],id,raw,env=SANDBOX,expected=400)
  c.call(r+'/webhooks',{'name':'External','receiver':'https://example.com/'},headers=idem(),expected=400)
 check('changed bytes, stale/future timestamps, forged ID/MAC, changed duplicate payload, wrong environment and arbitrary URLs fail before effects',hostile_wire)
 selected=c.call(r+'/webhooks/deliveries')['deliveries'][0]['id']
 def outage():
  control(c,o,e['endpoint_id'],'outage');replay(c,o,selected)
  until(lambda:delivery(c,o,selected)['state']=='dead_letter',45);d=delivery(c,o,selected);assert d['cycle_attempts']==5 and d['attempt_history'][0]['result_code']=='fixture_receiver_unavailable'
  control(c,o,e['endpoint_id']);replay(c,o,selected);until(lambda:delivery(c,o,selected)['state']=='delivered');assert delivery(c,o,selected)['attempts']>=7
  replay(c,o,selected,expected=409,revision=0);assert count('webhook_deliveries',o)==200 and count('collection_events',o)==200
 check('actual receiver outage uses bounded retry and dead-letter history; revision-checked replay recovers the same event and body',outage)
 def permanent():
  control(c,o,e['endpoint_id'],'permanent_error');replay(c,o,selected);until(lambda:delivery(c,o,selected)['state']=='dead_letter');assert delivery(c,o,selected)['cycle_attempts']==1
  control(c,o,e['endpoint_id'],enabled=False);replay(c,o,selected,expected=409);control(c,o,e['endpoint_id']);replay(c,o,selected);until(lambda:delivery(c,o,selected)['state']=='delivered')
 check('permanent 4xx stops after one attempt and disabled endpoints cannot be replayed; explicit recovery retains identity',permanent)
 def access():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m16-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   reader=a['client'];reader.call(r+'/collections');reader.call(r+'/webhooks/deliveries');reader.call(r+'/collections',{},headers=idem(),expected=400 if role in ['owner','admin','developer','operator'] else 403)
   reader.call(r+'/webhooks',{},headers=idem(),expected=400 if role in ['owner','admin','developer','operator'] else 403)
  read=iam.Client(iam.key(c,o,['organization:read','collections:read','webhooks:read'])['secret']);read.call(r+'/collections/events');read.call(r+'/collections/reconcile',{},expected=403);read.call(r+'/webhooks',{},headers=idem(),expected=403)
  key=iam.key(c,o,['organization:read','collections:read','collections:write','webhooks:read','webhooks:write']);writer=iam.Client(key['secret']);writer.call(r+'/collections/reconcile',{},expected=202);c.call(r+'/keys/'+key['id'],{},method='DELETE');writer.call(r+'/collections',expected=401)
 check('all seven roles, explicit collection/webhook key scopes and immediate revocation enforce the new authority boundaries',access)
 def isolation():
  f.call(root(other)+'/collections/events/'+chosen['id'],expected=404);f.call(root(other)+'/webhooks/deliveries/'+selected,expected=404);f.call(root(other)+'/webhooks/'+e['endpoint_id']+'/control',{'expected_revision':0,'enabled':True,'scenario':'accept'},expected=404)
  x=records[0];register(f,other,x['destination'],x['kind'],x['stream'],x['account'],expected=404);c.call(root(other)+'/collections',expected=404)
  assert not f.call(root(other)+'/webhooks/receipts')['receipts'] and not f.call(root(other)+'/collections/events')['events']
 check('actual foreign destination, stream, event, endpoint and delivery identifiers cannot cross tenant boundaries',isolation)
 small={}
 def ack_lost():
  # Independent sandbox uses a genuine single-transfer fixture, enabling precise timeout evidence.
  a=signup('m16-sandbox',SANDBOX);s=a['client'];so=s.call('/v1/organizations',{'name':'M16 Isolated One Event'},expected=201)['organization']['id'];name='m16_'+uuid.uuid4().hex[:12];public=signer.init(SANDBOX,name)['public_key'];binding=wallets.connect(s,so,public,name,SANDBOX)
  w=wallets.create(s,so,binding,customer='sandbox_customer')['wallet_id'];wallets.wait(s,so,w);d=destinations.assign(s,so,w,assets['USDC_SOL'])['destination_id'];stream=sol.create(s,so)
  p=copy.deepcopy(next(x['page'] for x in sol.PACK['cases'] if x['valid'] and x['event_count']==1));sol.apply(s,so,stream,p);event=sol.events(s,so,stream)[0];register(s,so,d,'solana_fixture',stream,event['destination_token_account'])
  h=endpoint(s,so,'Lost acknowledgement');control(s,so,h['endpoint_id'],'ack_lost_once');p['expected_revision']=1;p['mode']='finalize';p['anchor_slot']=101;p['anchor_hash']=p['blocks'][0]['primary']['block']['result']['blockhash'];p['blocks'][0]['commitment']='finalized'
  for peer in ['primary','secondary']:
   for status in p['blocks'][0][peer]['statuses']['result']['value']:status.update(confirmationStatus='finalized',confirmations=None)
  sol.apply(s,so,stream,p)
  # Use the sandbox DB for counts; local IDs cannot retrieve it.
  def state():
   rows=s.call(root(so)+'/webhooks/deliveries')['deliveries'];return rows[0] if rows and rows[0]['state']=='delivered' else None
  result=until(state);assert result['attempts']==2 and {x['state'] for x in result['attempt_history']}=={'unknown','acknowledged'}
  receipt=s.call(root(so)+'/webhooks/receipts')['receipts'][0];assert receipt['request_count']==2 and receipt['fixture_effect_count']==1
  c.call(r+'/webhooks/deliveries/'+result['id'],expected=404);s.call(root(so)+'/collections/events/'+chosen['id'],expected=404)
  small.update(client=s,account=private(a),organization_id=so,event_id=receipt['event_id'],endpoint_id=h['endpoint_id'],secret=h['secret'],delivery=result,receipt=receipt)
 check('separate sandbox commits the inbox before an actual acknowledgement timeout; retry produces two requests and one effect with environment isolation',ack_lost)
 def queued_authority():
  s=small.pop('client');so=small['organization_id'];sr=root(so)
  compose(SANDBOX,'stop','worker',capture=True)
  try:
   key=iam.key(s,so,['organization:read','webhooks:read','webhooks:write']);writer=iam.Client(key['secret'],base='http://127.0.0.1:'+SANDBOX['AZUMS_API_PORT']);held=endpoint(writer,so,'Revoked creator key');s.call(sr+'/keys/'+key['id'],{},method='DELETE')
  finally:compose(SANDBOX,'up','-d','--no-build','--pull','never','--scale','worker=2','worker',capture=True)
  endpoint_id=held['endpoint_id'];until(lambda:sql(f"SELECT count(*) FROM webhook_deliveries WHERE endpoint_id='{endpoint_id}' AND state='blocked_authority'",SANDBOX)=='1')
  assert sql(f"SELECT count(*) FROM webhook_delivery_attempts WHERE delivery_id IN (SELECT id FROM webhook_deliveries WHERE endpoint_id='{endpoint_id}')",SANDBOX)=='0'
  control(s,so,endpoint_id,enabled=False)
 check('revoked endpoint creator authority blocks already queued deliveries before dispatch and retains explicit operator holds',queued_authority)

 def source_conflict():
  p=copy.deepcopy(base.PACK['backfill_page']);target=base.PACK['expected_transfers'][0];changed=hex(int(target['amount_raw'])-1)[2:].zfill(64)
  def alter(v):
   if isinstance(v,dict):
    if v.get('transactionHash')==target['transaction_hash'] and v.get('data')=='0x'+hex(int(target['amount_raw']))[2:].zfill(64):v['data']='0x'+changed
    for x in v.values():alter(x)
   elif isinstance(v,list):
    for x in v:alter(x)
  alter(p);stream=base.create(c,o,'Conflicting retained observer');base.apply(c,o,stream,p)
  until(lambda:count('collection_movements',o,"AND state='evidence_conflict'")>=1)
  assert count('collection_events',o)==200
  assert {x['id']:x['payload'] for x in c.call(r+'/collections/events')['events']}=={x['id']:x['payload'] for x in samples}
 check('conflicting economic evidence across retained streams enters the review queue without rewriting an emitted event or creating another effect',source_conflict)
 def retention():
  statements=[f"UPDATE collection_registrations SET customer_reference='reassigned' WHERE id='{records[0]['collection_id']}'",f"DELETE FROM collection_registrations WHERE id='{records[0]['collection_id']}'",f"UPDATE collection_events SET payload='{{}}' WHERE id='{chosen['id']}'",f"DELETE FROM collection_events WHERE id='{chosen['id']}'",f"UPDATE webhook_delivery_attempts SET result_code='changed' WHERE delivery_id='{selected}'",f"UPDATE webhook_deliveries SET event_id='{chosen['id']}',revision=revision+1 WHERE id='{selected}'",f"UPDATE webhook_fixture_receipts SET effect_count=2 WHERE organization_id='{o}'",f"DELETE FROM webhook_fixture_receipts WHERE organization_id='{o}'"]
  # Select a different event to ensure identity mutation is actually attempted.
  d=delivery(c,o,selected);other_event=next(x['id'] for x in samples if x['id']!=d['event_id']);statements[5]=f"UPDATE webhook_deliveries SET event_id='{other_event}',revision=revision+1 WHERE id='{selected}'"
  for statement in statements:assert sql(statement,ok=False)!=0
  assert count('collection_events',o)==200 and count('webhook_fixture_receipts',o)==200
 check('database guards retain customer bindings, immutable event/attempt/delivery identities and exactly one fixture inbox effect',retention)
 def boundary():
  c.call(r+'/production/activate',{},expected=403);assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','worker','lab',capture=True).stdout.decode();assert all(secret not in logs for secret in iam.SECRETS+[hook['secret'],small['secret']] if secret),'credential leaked (values omitted)'
  assert any(x['action']=='webhook.fixture_replay_queued' for x in c.call(r+'/audit')['events'])
 check('collections create no real deposit verification or production access; replay audit and secret-free service logs remain intact',boundary)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m16')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 fixture={'owner':private(owner),'auditor':private(roles['auditor']),'organization_id':o,'other_organization_id':other,'records':records,'endpoint_id':hook['endpoint_id'],'secret':hook['secret'],'chosen_event':chosen['id'],'sandbox':small};(ROOT/'.local/m16-fixtures.json').write_text(json.dumps(fixture,indent=2)+'\n')
 report={'milestone':'V2 M16','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'source_mode':'rpc_shaped_fixture','fixture_events':200,'duplicate_http_deliveries':100,'actual_deposits_verified':0,'financial_credits':0,'live_webhook_urls':False,'live_deposits_enabled':False}
 (out/'api-checks.json').write_text(json.dumps(report,indent=2)+'\n');(out/'collections-fixture-pack.json').write_text(json.dumps({'source_mode':'rpc_shaped_fixture','events':samples,'financial_credits':0},indent=2)+'\n')
 (out/'webhook-delivery-report.json').write_text(json.dumps({'independent_hmac_implementation':'Python stdlib hashlib/hmac; all 200 Rust signatures verified','deliveries':c.call(r+'/webhooks/deliveries')['deliveries'],'receipts':c.call(r+'/webhooks/receipts')['receipts'],'sandbox_acknowledgement_loss':{'delivery':small['delivery'],'receipt':small['receipt']},'consumer_trust':'same_host_fixture','financial_credits':0},indent=2)+'\n')
 (out/'gap-unmatched-report.json').write_text(json.dumps({**gap_report,'recovered_retained_movements':200,'immutable_events':200,'missing_movements':0,'duplicate_logical_events':0,'live_indexer_gap_certified':False},indent=2)+'\n')
 print(f'M16: {len(CHECKS)} groups PASS; fixture collections only, real verification/credit and external delivery remain gated.',flush=True)
if __name__=='__main__':main()
