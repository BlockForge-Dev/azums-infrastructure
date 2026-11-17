"""RPC-shaped Base USDC replay checks. No live signatures, funds or credits."""
from pathlib import Path
from datetime import datetime, timezone
from concurrent.futures import ThreadPoolExecutor
import copy, hashlib, json, os, time, uuid
from check_v2_m09 import iam, signup, sql, LOCAL, SANDBOX
from dev_stack import compose, wait_ready

ROOT=Path(__file__).resolve().parents[1]
PACK=json.loads((ROOT/'crates/base/fixtures/certification.json').read_text())
CHECKS=[]
def check(name,work):
 work();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def base(org):return '/v1/organizations/'+org+'/base-indexer'
def create(c,o,name='RPC fixture watch'):
 return c.call(base(o)+'/streams',{'name':name,'anchor_block':PACK['anchor_block'],'anchor_hash':PACK['anchor_hash'],'watch_addresses':PACK['watch_addresses']},expected=201)['stream_id']
def stream(c,o,s):return c.call(base(o)+'/streams/'+s)['streams'][0]
def events(c,o,s):return c.call(base(o)+'/streams/'+s+'/events')['events']
def queue(c,o,s,p,key=None,status=202):
 return c.call(base(o)+'/streams/'+s+'/pages',p,headers={'Idempotency-Key':key or 'page_'+uuid.uuid4().hex},expected=status)
def wait(c,o,p,state='applied'):
 deadline=time.monotonic()+65
 while time.monotonic()<deadline:
  result=c.call(base(o)+'/pages/'+p)
  if result['state']!='queued':
   assert result['state']==state,'unexpected bounded replay outcome: '+str(result['error_code'])
   return result
  time.sleep(.3)
 raise AssertionError('fixture page did not reach durable terminal state')
def apply(c,o,s,p,state='applied'):
 return wait(c,o,queue(c,o,s,p)['page_id'],state)
def control(c,o,s,paused):
 current=stream(c,o,s)
 return c.call(base(o)+'/streams/'+s+'/control',{'expected_control_revision':current['control_revision'],'paused':paused})
def canonical(rows):return sorted([{k:v for k,v in r.items() if k in PACK['expected_transfers'][0]} for r in rows if r['canonical']],key=lambda r:r['event_key'])
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX)
 owner=signup('m15-owner');c=owner['client'];org=c.call('/v1/organizations',{'name':'M15 RPC Fixture Replay'},expected=201)['organization']['id']
 outsider=signup('m15-outsider');f=outsider['client'];other=f.call('/v1/organizations',{'name':'M15 Foreign Fixture'},expected=201)['organization']['id']
 streams={};samples={};case_results=[]
 def capabilities():
  assert c.call('/v1/system')['milestone'] in ['V2 M15','V2 M16','V2 M17','V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30']
  caps=c.call(base(org)+'/capabilities');assert caps['assets']==['USDC_BASE'] and len(caps['formats'])==3
  assert not any(caps[k] for k in ['transaction_signature_verified','independent_rpc_providers','live_ingestion','customer_address_ownership_verified','deposit_credited','live_deposits_enabled'])
  examples=c.call(base(org)+'/examples');assert examples['stream']['watch_addresses']==PACK['watch_addresses'] and examples['finalize_backfill_page']==PACK['finalize_backfill_page']
 check('Base USDC receipt/log decoding and nonce-history formats expose no signature, provider, ownership, credit or live certification',capabilities)
 def stream_replay():
  s=streams['stream']=create(c,org)
  for p in PACK['stream_pages']:apply(c,org,s,p)
  rows=events(c,org,s);assert canonical(rows)==sorted(PACK['expected_transfers'],key=lambda r:r['event_key'])
  state=stream(c,org,s);assert state['current_block']==108 and state['revision']==8 and state['canonical_events']==100 and state['finalized_block'] is None
  assert {r['asset_id'] for r in rows}=={'USDC_BASE'} and all(r['direction']=='incoming' and isinstance(r['amount_raw'],str) and not r['deposit_credited'] and not r['transaction_signature_verified'] for r in rows)
  assert len(c.call(base(org)+'/streams/'+s+'/transactions')['transactions'])==64
  samples['stream']=rows
 check('eight streamed blocks decode all 100 transfers exactly against the independent Python sender/recipient/contract/uint256 oracle',stream_replay)
 def backfill_replay():
  s=streams['backfill']=create(c,org,'100-transfer backfill');key='backfill_'+uuid.uuid4().hex
  result=queue(c,org,s,PACK['backfill_page'],key);wait(c,org,result['page_id'])
  assert canonical(events(c,org,s))==canonical(samples['stream'])
  assert queue(c,org,s,PACK['backfill_page'],key,status=200)['page_id']==result['page_id']
  changed=copy.deepcopy(PACK['backfill_page']);changed['mode']='stream';queue(c,org,s,changed,key,status=409)
  queue(c,org,s,PACK['backfill_page'],status=409)
  assert stream(c,org,s)['revision']==1 and stream(c,org,s)['canonical_events']==100
 check('backfill converges to identical 100 canonical events; exact retry, changed idempotency reuse and stale revision cannot duplicate observations',backfill_replay)
 def disconnect():
  s=streams['disconnected_indexer']=create(c,org,'Disconnected replay');compose(LOCAL,'stop','indexer',capture=True)
  try:
   apply_id=queue(c,org,s,PACK['backfill_page'])['page_id'];assert c.call(base(org)+'/pages/'+apply_id)['state']=='queued'
   assert stream(c,org,s)['current_block']==100 and not events(c,org,s)
   queue(c,org,s,PACK['backfill_page'],status=409)
   compose(LOCAL,'up','-d','--no-build','--pull','never','--scale','indexer=2','indexer',capture=True)
   wait(c,org,apply_id);assert canonical(events(c,org,s))==canonical(samples['stream']) and stream(c,org,s)['revision']==1
  finally:compose(LOCAL,'up','-d','--no-build','--pull','never','--scale','indexer=1','indexer',capture=True)
 check('queued page survives an indexer disconnect and two competing indexers commit one checkpoint with no missing or duplicate events',disconnect)
 def pauses():
  s=streams['pause']=create(c,org,'Paused replay');control(c,org,s,True)
  p=queue(c,org,s,PACK['stream_pages'][0])['page_id'];time.sleep(1)
  assert c.call(base(org)+'/pages/'+p)['state']=='queued' and stream(c,org,s)['revision']==0
  c.call(base(org)+'/streams/'+s+'/control',{'expected_control_revision':0,'paused':False},expected=409)
  control(c,org,s,False);wait(c,org,p);assert stream(c,org,s)['revision']==1
 check('pause retains durable queued work; independent control revisions preserve data revisions and resume applies the page once',pauses)
 def matrix():
  for case in PACK['cases']:
   s=create(c,org,'Matrix '+case['name']);p=copy.deepcopy(case['page'])
   outcome={'phase':'admission','http_status':400,'page_id':None,'error_code':None}
   if case['valid']:
    accepted=apply(c,org,s,p);outcome={'phase':'replay','state':accepted['state'],'page_id':accepted['id'],'error_code':accepted['error_code']};rows=events(c,org,s);assert len(rows)==case['event_count'];assert stream(c,org,s)['revision']==1
   else:
    if case['name']=='private_material_field':queue(c,org,s,p,status=400)
    else:
     rejected=apply(c,org,s,p,'rejected')
     outcome={'phase':'replay','state':rejected['state'],'page_id':rejected['id'],'error_code':rejected['error_code']}
     if case['name']=='peer_blockhash_disagreement':assert rejected['error_code']=='fixture_peer_disagreement'
    assert stream(c,org,s)['revision']==0 and not events(c,org,s)
   case_results.append({'case':case['name'],'status':'PASS','expected_valid':case['valid'],'expected_events':case['event_count'],'outcome':outcome})
 check('20-case API matrix rejects wrong chain, spoofed contracts, mismatched receipt/log recipient or amount, malformed topics and provider disagreement; failed and zero transfers emit no deposits',matrix)
 def gaps():
  s=create(c,org,'Gap rejection');bad=copy.deepcopy(PACK['stream_pages'][1]);bad['expected_revision']=0;bad['anchor_block']=100;bad['anchor_hash']=PACK['anchor_hash']
  result=apply(c,org,s,bad,'rejected');assert result['error_code']=='source_gap_or_parent_mismatch'
  assert stream(c,org,s)['revision']==0 and not events(c,org,s)
  p=copy.deepcopy(PACK['stream_pages'][0]);p['blocks'][0]['primary']['block']['result']['number']='0x065';apply(c,org,s,p,'rejected')
  # A malformed second parent must roll back the first block too.
  p=copy.deepcopy(PACK['backfill_page']);p['blocks']=p['blocks'][:2]
  for peer in ['primary','secondary']:p['blocks'][1][peer]['block']['result']['parentHash']=PACK['anchor_hash']
  apply(c,org,s,p,'rejected');assert stream(c,org,s)['current_block']==100 and not events(c,org,s)
 check('missing parents, noncanonical block quantities and a later invalid block reject the entire page without partial events or cursor advancement',gaps)
 def reorg():
  s=streams['fork']=create(c,org,'Fork and replacement history');apply(c,org,s,PACK['stream_pages'][0]);p=copy.deepcopy(PACK['reorg_page']);apply(c,org,s,p)
  rows=events(c,org,s);assert len(rows)==32 and sum(r['canonical'] for r in rows)==16 and len({r['event_key'] for r in rows})==18
  txs=c.call(base(org)+'/streams/'+s+'/transactions')['transactions'];assert len(txs)==16 and sum(t['canonical'] for t in txs)==8
  original=PACK['stream_pages'][0]['blocks'][0]['primary']['block']['result']['transactions'][0]['hash'];replacement=PACK['reorg_page']['blocks'][0]['primary']['block']['result']['transactions'][0]['hash']
  assert next(t for t in txs if t['transaction_hash']==original)['replaced_by']==[replacement]
  restored=copy.deepcopy(PACK['stream_pages'][0]);restored.update(mode='reorg',expected_revision=2);apply(c,org,s,restored)
  assert len(events(c,org,s))==32 and stream(c,org,s)['canonical_events']==16
  samples['fork']=events(c,org,s);samples['nonce_history']=txs
 check('replacement by the same sender/nonce retains 32 branch inclusions, 16 canonical transfers and explicit orphan-to-canonical transaction history',reorg)
 def finality():
  s=streams['stream'];p=copy.deepcopy(PACK['safe_backfill_page']);apply(c,org,s,p)
  assert stream(c,org,s)['safe_block']==108 and stream(c,org,s)['finalized_block'] is None and all(r['state']=='safe_fixture' for r in events(c,org,s))
  apply(c,org,s,PACK['finalize_backfill_page']);assert stream(c,org,s)['finalized_block']==108 and all(r['state']=='finalized_fixture' for r in events(c,org,s))
  p=copy.deepcopy(PACK['reorg_page']);p['expected_revision']=10;result=apply(c,org,s,p,'rejected');assert result['error_code']=='cannot_rewind_finalized_ancestry'
  p=copy.deepcopy(PACK['safe_backfill_page']);p['expected_revision']=10;result=apply(c,org,s,p,'rejected');assert result['error_code']=='fixture_finality_downgrade'
  assert stream(c,org,s)['revision']==10 and stream(c,org,s)['current_block']==108 and stream(c,org,s)['canonical_events']==100
  samples['finalized']=events(c,org,s)
 check('unsafe, safe and finalized stay distinct; matching promotions advance watermarks while finalized rewind and downgrade attempts preserve all 100 events',finality)
 def isolation():
  s=streams['stream'];p=c.call(base(org)+'/streams/'+s+'/pages')['pages'][0]['id']
  for path in ['/streams/'+s,'/streams/'+s+'/events','/streams/'+s+'/pages','/pages/'+p]:f.call(base(other)+path,expected=404)
  f.call(base(other)+'/streams/'+s+'/control',{'expected_control_revision':0,'paused':True},expected=404)
  queue(f,other,s,PACK['stream_pages'][0],status=404);c.call(base(other)+'/streams',expected=404)
  assert not f.call(base(other)+'/streams')['streams']
 check('actual stream/page/event identifiers and mutation routes remain tenant-scoped under a foreign organization',isolation)
 roles={'owner':owner}
 def access():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   account=signup('m15-'+role);roles[role]=account;c.call('/v1/organizations/'+org+'/invitations',{'email':account['email'],'role':role},expected=201);account['client'].call('/v1/invitations/accept',{'token':iam.mailbox(account['email'])['token']})
  for role,account in roles.items():
   reader=account['client'];reader.call(base(org)+'/streams');reader.call(base(org)+'/capabilities')
   reader.call(base(org)+'/streams',{},expected=400 if role in ['owner','admin','developer','operator'] else 403)
  read=iam.Client(iam.key(c,org,['organization:read','base:read'])['secret']);read.call(base(org)+'/streams');read.call(base(org)+'/streams',{},expected=403)
  key=iam.key(c,org,['organization:read','base:read','base:write']);writer=iam.Client(key['secret']);s=create(c,org,'Revoked queued key');control(c,org,s,True)
  p=queue(writer,org,s,PACK['stream_pages'][0])['page_id'];c.call('/v1/organizations/'+org+'/keys/'+key['id'],{},method='DELETE');writer.call(base(org)+'/streams',expected=401)
  control(c,org,s,False);result=wait(c,org,p,'rejected');assert result['error_code']=='page_authorization_changed' and stream(c,org,s)['revision']==0 and not events(c,org,s)
 check('all seven roles enforce reader/writer boundaries; scoped API keys and revoked queued authority are rechecked before replay',access)
 def immutability():
  s=uuid.UUID(streams['stream']);p=uuid.UUID(c.call(base(org)+'/streams/'+str(s)+'/pages')['pages'][0]['id'])
  for statement in [f"UPDATE base_fixture_streams SET watch_accounts='[]' WHERE id='{s}'",f"DELETE FROM base_fixture_streams WHERE id='{s}'",f"UPDATE base_fixture_pages SET state='queued',processed_at=NULL WHERE id='{p}'",f"DELETE FROM base_fixture_pages WHERE id='{p}'",f"UPDATE base_fixture_blocks SET active=false WHERE stream_id='{s}'",f"UPDATE base_fixture_blocks SET finality='unsafe_fixture' WHERE stream_id='{s}'",f"UPDATE base_fixture_inclusions SET event='{{}}' WHERE stream_id='{s}'",f"DELETE FROM base_fixture_inclusions WHERE stream_id='{s}'"]:assert sql(statement,ok=False)!=0
 check('database guards retain stream configuration, page input/outcomes, immutable transfer facts and finalized canonical ancestry',immutability)
 def nonce_conflict():
  s=create(c,org,'Canonical sender nonce fence');apply(c,org,s,PACK['stream_pages'][0]);p=copy.deepcopy(PACK['stream_pages'][1])
  for peer in ['primary','secondary']:p['blocks'][0][peer]['block']['result']['transactions'][0]['nonce']='0x0'
  result=apply(c,org,s,p,'rejected');assert result['error_code']=='canonical_sender_nonce_conflict' and stream(c,org,s)['revision']==1 and stream(c,org,s)['canonical_events']==16
  original=PACK['stream_pages'][0]['blocks'][0]['primary']['block']['result']['transactions'][0]['hash'];assert sql(f"UPDATE base_fixture_transactions SET nonce='999' WHERE stream_id='{s}' AND transaction_hash='{original}'",ok=False)!=0
 check('a second canonical transaction for an already included sender/nonce rolls back its entire block; transaction evidence is immutable',nonce_conflict)

 sandbox={}
 def environment():
  account=signup('m15-sandbox',SANDBOX);reader=account['client'];o=reader.call('/v1/organizations',{'name':'M15 Separate RPC Sandbox'},expected=201)['organization']['id'];s=create(reader,o);apply(reader,o,s,PACK['backfill_page']);assert canonical(events(reader,o,s))==canonical(samples['stream'])
  c.call(base(org)+'/streams/'+s,expected=404);reader.call(base(o)+'/streams/'+streams['stream'],expected=404)
  sandbox.update(account,organization_id=o,stream_id=s)
 check('the separate sandbox independently replays 100 exact observations and isolates real stream identifiers from local storage',environment)
 def concurrent():
  s=create(c,org,'Concurrent admission');control(c,org,s,True);key='concurrent_'+uuid.uuid4().hex
  def submit(_):return queue(c,org,s,PACK['stream_pages'][0],key,status=200)
  first=queue(c,org,s,PACK['stream_pages'][0],key)
  with ThreadPoolExecutor(max_workers=8) as pool:again=list(pool.map(submit,range(16)))
  assert all(r['page_id']==first['page_id'] for r in again);control(c,org,s,False);wait(c,org,first['page_id']);assert stream(c,org,s)['canonical_events']==16 and stream(c,org,s)['revision']==1
 check('16 concurrent exact submissions return one durable page and one set of 16 canonical inclusions',concurrent)
 def no_money_or_secrets():
  c.call('/v1/organizations/'+org+'/production/activate',{},expected=403);assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
  assert any(v['action']=='base.fixture_page_processed' for v in c.call('/v1/organizations/'+org+'/audit')['events'])
  for env in [LOCAL,SANDBOX]:
   logs=compose(env,'logs','--no-color','--no-log-prefix','api','indexer',capture=True).stdout.decode()
   assert all(secret not in logs for secret in iam.SECRETS if secret),'credential leaked (values omitted)'
 check('page outcomes remain auditable with no live activation, customer financial credit or credentials in API/indexer logs',no_money_or_secrets)
 def private(account):return {k:account[k] for k in ['email','password','seed','recovery','user_id']}
 (ROOT/'.local/m15-fixtures.json').write_text(json.dumps({'owner':private(owner),'auditor':private(roles['auditor']),'organization_id':org,'other_organization_id':other,'streams':streams,'sandbox':{**private(sandbox),'organization_id':sandbox['organization_id'],'stream_id':sandbox['stream_id']}},indent=2))
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m15')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 common={'milestone':'V2 M15','checked_at_utc':datetime.now(timezone.utc).isoformat(),'source_mode':'rpc_shaped_fixture','actual_deposits_verified':0,'transaction_signatures_verified':0,'independent_rpc_providers':False,'financial_credits':0,'live_deposits_enabled':False}
 (out/'api-checks.json').write_text(json.dumps({**common,'checks':CHECKS,'fixture_transfers_exact':100},indent=2)+'\n')
 (out/'certification-matrix.json').write_text(json.dumps({**common,'fixture_pack_sha256':hashlib.sha256((ROOT/'crates/base/fixtures/certification.json').read_bytes()).hexdigest(),'case_results':case_results,'oracle':'Independent Python construction; no live chain certification','all_100_fields_exact':['event_key','transaction_hash','receipt_log_index','log_index','sender','recipient','contract','asset_id','asset_version','amount_raw','decimals']},indent=2)+'\n')
 (out/'stream-backfill-report.json').write_text(json.dumps({**common,'streams':streams,'stream_events':100,'backfill_events':100,'recovered_events':100,'missing_events':0,'duplicate_canonical_events':0,'competing_indexers':2,'fork_inclusions':32,'fork_canonical':16,'finalized_fixture_block':108,'finalized_rewind_rejected':True,'observations':samples},indent=2)+'\n')
 print(f'M15: {len(CHECKS)} fixture API groups PASS; live provider/finality/signature/customer-deposit certification remains open.',flush=True)
if __name__=='__main__':main()
