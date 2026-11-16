"""Recovery cases and repeatable financial fault experiments. No native proof."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import argparse,copy,hashlib,json,os,time,uuid
import check_v2_m26 as outcomes
import check_v2_m27 as receipts
import check_v2_m25 as cctp
import check_v2_m23 as sweep
import check_v2_m24 as risk
import check_v2_m21 as sponsor
import check_v2_m15 as base_indexer_api
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
pay=outcomes.pay;checkout=outcomes.checkout;deposits=checkout.collections;sol=checkout.sol
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];SAMPLES={'requests':[],'responses':[],'scenarios':[]}
SCENARIOS=['payout_ack_loss','payout_absent','payout_worker_crash','payout_pending','payout_failed','payout_reorg','signer_rejection','sponsor_denial','cctp_delayed_attestation','sweep_unknown','webhook_ack_loss','outbox_replay','indexer_gap','rpc_outage','receipt_ack_loss','receipt_absent','manual_exception','resolved_source_changes']
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/recovery'
def create(f,kind,subject,reason='Investigate retained fixture evidence',expected=201,key=None):
 body={'subject_kind':kind,'subject_id':subject,'reason':reason};r=f['client'].call(root(f['org'])+'/cases',body,headers={'Idempotency-Key':key or 'case_'+uuid.uuid4().hex},expected=expected)
 if expected in [200,201]:SAMPLES['requests'].append({'schema':'RecoveryCreate','body':body});SAMPLES['responses'].append({'schema':'RecoveryCreateResult','body':r});return r['case']
 return r
def get(f,id):
 r=f['client'].call(root(f['org'])+'/cases/'+id);SAMPLES['responses'].append({'schema':'RecoveryDetailResult','body':r});return r['case']
def action(f,t,kind,note='Local fixture investigation; no new asset attempt',expected=200,**extra):
 body={'expected_revision':t['revision'],'action':kind,'note':note};body.update(extra);r=f['client'].call(root(f['org'])+'/cases/'+t['id']+'/actions',body,expected=expected)
 if expected==200:SAMPLES['requests'].append({'schema':'RecoveryAction','body':body});SAMPLES['responses'].append({'schema':'RecoveryActionResult','body':r});return r['case']
 return r
def pause_workers(env=LOCAL):compose(env,'stop','worker',capture=True)
def resume_workers(env=LOCAL):compose(env,'start','worker',capture=True);wait_ready(env)
def fresh_payout(f,scenario='success',amount='1000001',asset='USDC_SOL',submit=True):
 net='base-mainnet' if asset=='USDC_BASE' else 'solana-mainnet';wallet=pay.provision(f['client'],f['org'],f['bindings'][net],f['env']);p=pay.create(f['client'],f['org'],wallet,asset,scenario,amount)['payout']
 if submit:p=pay.approve(f['client'],f['org'],p)['payout'];pay.signed(f['client'],f['org'],p,f['customer'],env=f['env'])
 return p
def evidence(f,t):
 result=f['client'].call(root(f['org'])+'/cases/'+t['id']+'/events');SAMPLES['responses'].append({'schema':'RecoveryEventsResult','body':result});assert result['immutable'];assert all(hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'] for e in result['events']);return result
def invariant(f,name,t,before,after):
 current=get(f,t['id']);e=evidence(f,current);assert all(current[k]['native_chain_verified'] is False and current[k]['case_changes_financial_truth'] is False for k in ['initial_snapshot','latest_snapshot','current_observation']);assert hashlib.sha256(json.dumps(current['initial_snapshot'],sort_keys=True,separators=(',',':')).encode()).hexdigest()==current['initial_sha256'];SAMPLES['scenarios'].append({'name':name,'status':'PASS','case':current,'events':e['events'],'before':before,'after':after,'duplicate_external_economic_actions':0,'native_chain_verified':False})
def uncertain(f,t):
 t=get(f,t['id']);action(f,t,'resolve',expected=409);action(f,t,'declare_failed',expected=400);action(f,t,'resubmit',expected=400);return action(f,t,'escalate')
def main(selected=None):
 wait_ready(LOCAL);f=outcomes.setup('m28-owner');c=f['client'];o=f['org'];r=root(o);records={};roles={'owner':f['actor']}
 (ROOT/'.local/m28-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'org':o,'customer':f['customer']})+'\n')
 def boundaries():
  caps=c.call(r+'/capabilities');assert caps['human_changes_only'] and caps['original_identity_lookup_only'] and all(caps[k] is False for k in ['automatic_resubmission','case_changes_financial_truth','native_chain_verified','actual_erp_delivery_verified','production_enabled']);SAMPLES['responses'].append({'schema':'RecoveryCapabilities','body':caps})
  p=fresh_payout(f,submit=False);t=create(f,'payout',p['id']);records['ordinary']=t
  for body in [{'subject_kind':'payout','subject_id':p['id'],'reason':'x','native_chain_verified':True},{'subject_kind':'balance_override','subject_id':p['id'],'reason':'x'}]:c.call(r+'/cases',body,headers={'Idempotency-Key':'invalid_'+uuid.uuid4().hex},expected=400)
  action(f,t,'note',expected=409,expected_revision=9999);action(f,t,'release',expected=400);action(f,t,'resolve',expected=409)
  key='case_retry_'+uuid.uuid4().hex;t=create(f,'payout',p['id'],key=key)
  with ThreadPoolExecutor(max_workers=4) as pool:values=list(pool.map(lambda _:create(f,'payout',p['id'],key=key,expected=200),range(8)))
  assert {v['id'] for v in values}=={t['id']};create(f,'payout',p['id'],reason='changed',key=key,expected=409);records['ordinary']=t
 if selected is None:check('strict case scope, no financial overrides, revision fencing and concurrent immutable case admission',boundaries)
 def payout_case(name,scenario,state):
  p=fresh_payout(f,scenario)
  try:p=pay.wait(c,o,p['id'],state)
  except AssertionError:
   last=pay.payout(c,o,p['id']);print('Payout fault observation: '+last['state']+' / '+last['result_code']+' / dispatches '+str(last['dispatch_attempts']),flush=True);raise
  t=create(f,'payout',p['id'],reason=name);before=copy.deepcopy(p)
  if state=='failed_confirmed_fixture':t=action(f,t,'resolve');assert t['state']=='RESOLVED_FIXTURE'
  else:
   t=uncertain(f,t);assert pay.payout(c,o,p['id'])['reservation_held'];t=action(f,t,'lookup')
   if scenario=='commit_then_timeout':pay.wait(c,o,p['id'],'chain_finalized_fixture');t=action(f,get(f,t['id']),'resolve');assert t['state']=='RESOLVED_FIXTURE'
   else:time.sleep(2);action(f,get(f,t['id']),'resolve',expected=409)
  after=pay.payout(c,o,p['id']);assert after['dispatch_attempts']==before['dispatch_attempts']==1 and after['signed_sha256']==before['signed_sha256'] and after['fixture_tx_id']==before['fixture_tx_id'];assert sql(f"SELECT count(*) FROM payout_dispatches WHERE organization_id='{o}' AND payout_id='{p['id']}'")=='1';invariant(f,name,t,before,after)
 def rejected_signer():
  p=fresh_payout(f,submit=False);p=pay.approve(c,o,p)['payout'];packet=pay.signer.complete(f['env'],f['customer'],p['template'],payout=True);packet['proof']['customer_signature']='00'*64;c.call(pay.root(o)+'/payouts/'+p['id']+'/signed',packet,expected=400);before=pay.payout(c,o,p['id']);t=uncertain(f,create(f,'payout',p['id'],reason='signer_rejection'));after=pay.payout(c,o,p['id']);assert before['dispatch_attempts']==after['dispatch_attempts']==0 and after['reservation_held'];invariant(f,'signer_rejection',t,before,after)
 def denied_sponsor():
  p=fresh_payout(f,submit=False);sponsor.request(c,o,p);pay.approve(c,o,p,expected=403);before=pay.payout(c,o,p['id']);t=uncertain(f,create(f,'payout',p['id'],reason='sponsor_denial'));after=pay.payout(c,o,p['id']);assert after['dispatch_attempts']==0 and after['template'] is None and not sponsor.reservations(c,o);invariant(f,'sponsor_denial',t,before,after)
 def delayed_cctp():
  cf=cctp.setup('m28-cctp');cc=cf['client'];co=cf['org'];transfer=cctp.create(cf,cctp.quote(cf),'attestation_delayed')['transfer'];cctp.burn(cf,transfer);pay.wait(cc,co,transfer['source_payout_id'],'chain_finalized_fixture');before=cctp.get(cc,co,transfer['id']);assert before['status']=='IN_TRANSIT';t=create(cf,'cctp',transfer['id'],reason='cctp_delayed_attestation');t=uncertain(cf,t);t=action(cf,t,'lookup');cctp.until(cc,co,transfer['id'],lambda v:v['attestation'] is not None);proof=cctp.mint(cf,transfer);cctp.submit_mint(cf,transfer,proof);after=cctp.until(cc,co,transfer['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE');assert after['source_payout_id']==before['source_payout_id'] and after['source']['dispatch_attempts']==1 and after['mint_dispatches']==1;t=action(cf,get(cf,t['id']),'resolve');invariant(cf,'cctp_delayed_attestation',t,before,after)
 def sweep_unknown():
  sf=sweep.setup('m28-sweep');sc=sf['client'];so=sf['org'];sweep.index(sf);sweep.index(sf,True);source=next(v for v in sf['sources'] if v['asset']=='USDT_SOL');rule=sweep.newrule(sc,so,source,sf['treasuries']['solana-mainnet']);proposal=sweep.evaluate(sc,so,rule)['proposal'];p,_=sweep.execute(sc,so,proposal,sf['customer'],'commit_then_timeout');pay.wait(sc,so,p['id'],'unknown_outcome');checkout.until(lambda:sweep.proposal(sc,so,proposal['id'])['state']=='unknown');before=pay.payout(sc,so,p['id']);t=uncertain(sf,create(sf,'sweep',proposal['id'],reason='sweep_unknown'));sweep.release(sc,so,proposal,expected=409);t=action(sf,t,'lookup');pay.wait(sc,so,p['id'],'chain_finalized_fixture');checkout.until(lambda:sweep.proposal(sc,so,proposal['id'])['state']=='settled');t=action(sf,get(sf,t['id']),'resolve');after=pay.payout(sc,so,p['id']);assert before['dispatch_attempts']==after['dispatch_attempts']==1;invariant(sf,'sweep_unknown',t,before,after)
 def webhook(name,scenario):
  hook=deposits.endpoint(c,o,'M28 '+name);deposits.control(c,o,hook['endpoint_id'],scenario);case=outcomes.fresh_collection(f,name);order=checkout.create(c,o,case)['order'];checkout.feed(c,o,case)
  # Resolve through an event linked to this exact order, never an unbounded org list.
  def target():
   events=c.call(pay.root(o)+'/payment-orders/'+order['id']+'/events')['events']
   ids={e['id'] for e in events};return next((d for d in c.call(pay.root(o)+'/webhooks/deliveries')['deliveries'] if d['endpoint_id']==hook['endpoint_id'] and d['event_id'] in ids),None)
  d=checkout.until(target);did=d['id']
  if scenario=='permanent_error':d=checkout.until(lambda:(v if (v:=deposits.delivery(c,o,did))['state']=='dead_letter' else None))
  t=create(f,'webhook',did,reason=name);before=deposits.delivery(c,o,did)
  if scenario=='permanent_error':
   action(f,t,'resolve',expected=409);deposits.control(c,o,hook['endpoint_id'],'accept');t=action(f,get(f,t['id']),'replay')
  after=checkout.until(lambda:(v if (v:=deposits.delivery(c,o,did))['state']=='delivered' else None));t=action(f,get(f,t['id']),'resolve');ob=get(f,t['id'])['current_observation'];assert ob['source']['receiver_effect_count']==1 and before['event_id']==after['event_id'] and before['endpoint_id']==after['endpoint_id'];action(f,get(f,t['id']),'replay',expected=409);invariant(f,name,t,before,after)
 def indexer(name,outage=False):
  stream=sol.create(c,o,'M28 '+name);p=copy.deepcopy(sol.PACK['stream_pages'][0 if outage else 1]);p['expected_revision']=0;p['anchor_slot']=100;p['anchor_hash']=sol.PACK['anchor_hash']
  if outage:p['blocks'][0]['primary']['block']={'error':{'code':-32000,'message':'modeled_rpc_outage'}}
  if outage:sol.queue(c,o,stream,p,status=400)
  else:sol.apply(c,o,stream,p,'rejected')
  before=sol.stream(c,o,stream);assert before['revision']==0 and not sol.events(c,o,stream);t=uncertain(f,create(f,'solana_stream',stream,reason=name));sol.apply(c,o,stream,sol.PACK['backfill_page']);after=sol.stream(c,o,stream);t=action(f,get(f,t['id']),'resolve');assert len({e['event_key'] for e in sol.events(c,o,stream) if e['canonical']})==100;invariant(f,name,t,before,after)
 def base_indexer_case():
  stream=base_indexer_api.create(c,o,'M28 Base gap recovery');before=base_indexer_api.stream(c,o,stream);case=uncertain(f,create(f,'base_stream',stream,reason='Retained Base indexer backfill required'));base_indexer_api.apply(c,o,stream,base_indexer_api.PACK['backfill_page']);case=action(f,get(f,case['id']),'resolve');current=get(f,case['id']);trace=evidence(f,current);assert case['state']=='RESOLVED_FIXTURE' and len({e['event_key'] for e in base_indexer_api.events(c,o,stream) if e['canonical']})==100;SAMPLES['base_indexer_recovery']={'before':before,'case':current,'events':trace['events'],'native_chain_verified':False}
 def receipt_case(name,scenario):
  t=outcomes.create(f,'1');receipt=receipts.create(f,t,scenario);receipts.wait(f,receipt['id'],'UNKNOWN');before=receipts.get(f,receipt['id']);case=uncertain(f,create(f,'receipt',receipt['id'],reason=name));case=action(f,case,'lookup')
  if scenario=='commit_then_timeout':receipts.wait(f,receipt['id']);case=action(f,get(f,case['id']),'resolve');receipts.independent(receipts.get(f,receipt['id'],True))
  else:time.sleep(2);action(f,get(f,case['id']),'resolve',expected=409)
  after=receipts.get(f,receipt['id']);assert before['dispatches']==after['dispatches']==1;invariant(f,name,case,before,after)
 def manual_exception():
  t=outcomes.create(f,'1');t=c.call(outcomes.root(o)+'/'+t['id']+'/disputes',{'expected_revision':t['revision'],'reason':'Manual invoice exception fixture'},expected=201)['obligation'];case=uncertain(f,create(f,'obligation',t['id'],reason='manual_exception'));case=action(f,case,'note',note='Finance must investigate; no chain or ERP claim supplied');after=outcomes.get(f,t['id']);assert after['summary']['business_state']=='DISPUTED' and not after['summary']['actual_invoice_settled'];invariant(f,'manual_exception',case,t,after)
 def source_changes():
  p=fresh_payout(f);p=pay.wait(c,o,p['id'],'chain_finalized_fixture');case=create(f,'payout',p['id'],reason='resolved_source_changes');case=action(f,case,'resolve');sql(f"UPDATE payouts SET state='action_required_fixture',result_code='m28_modeled_finality_conflict',revision=revision+1,reservation_held=true WHERE organization_id='{o}' AND id='{p['id']}'");current=get(f,case['id']);assert current['state']=='RESOLVED_FIXTURE' and current['resolution_currentness']=='SOURCE_CHANGED_NEW_CASE_REQUIRED' and not current['current_observation']['can_resolve'];action(f,current,'note',expected=409);new=create(f,'payout',p['id'],reason='Investigate later changed evidence');uncertain(f,new);after=pay.payout(c,o,p['id']);assert after['dispatch_attempts']==1 and after['reservation_held'];invariant(f,'resolved_source_changes',case,p,after)
 cases={
 'payout_ack_loss':lambda:payout_case('payout_ack_loss','commit_then_timeout','unknown_outcome'),
 'payout_absent':lambda:payout_case('payout_absent','unavailable_before_submit','unknown_outcome'),
 'payout_worker_crash':lambda:payout_case('payout_worker_crash','crash_after_dispatch','unknown_outcome'),
 'payout_pending':lambda:payout_case('payout_pending','pending','submitted_fixture'),
 'payout_failed':lambda:payout_case('payout_failed','failed','failed_confirmed_fixture'),
 'payout_reorg':lambda:payout_case('payout_reorg','reorg','action_required_fixture'),
 'signer_rejection':rejected_signer,'sponsor_denial':denied_sponsor,'cctp_delayed_attestation':delayed_cctp,'sweep_unknown':sweep_unknown,
 'webhook_ack_loss':lambda:webhook('webhook_ack_loss','ack_lost_once'),'outbox_replay':lambda:webhook('outbox_replay','permanent_error'),
 'indexer_gap':lambda:(indexer('indexer_gap'),base_indexer_case()),'rpc_outage':lambda:indexer('rpc_outage',True),
 'receipt_ack_loss':lambda:receipt_case('receipt_ack_loss','commit_then_timeout'),'receipt_absent':lambda:receipt_case('receipt_absent','issuer_unavailable'),
 'manual_exception':manual_exception,'resolved_source_changes':source_changes}
 for name in SCENARIOS:
  if selected is None or name==selected:check('Failure Lab '+name,cases[name])
 def authority():
  t=records['ordinary'];foreign=signup('m28-foreign');foreign['client'].call(r+'/cases/'+t['id'],expected=404)
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m28-'+role);roles[role]=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});rf={**f,'client':pay.pace(a['client'])};rc=get(rf,t['id']);evidence(rf,rc)
   action(rf,rc,'note',expected=403 if role in ['approver','auditor'] else 200)
   t=get(f,t['id'])
  t=action(f,t,'assign',assigned_to=roles['operator']['user_id']);assert t['assigned_to']==roles['operator']['user_id'];action(f,t,'assign',assigned_to=roles['auditor']['user_id'],expected=403)
  key=c.call(pay.root(o)+'/keys',{'name':'M28 read-only recovery integration','scopes':['organization:read','outcomes:read','outcomes:write'],'environment':'sandbox','expires_in_seconds':3600},expected=201);k=iam.Client(key=key['secret'],base=c.base);rf={**f,'client':k};get(rf,t['id']);create(rf,'payout',t['subject_id'],expected=403);action(rf,t,'note',expected=403);c.call(pay.root(o)+'/keys/'+key['id'],{},method='DELETE');k.call(r+'/cases',expected=401)
  for table,col in [('recovery_cases','reason'),('recovery_cases','initial_snapshot'),('recovery_case_events','payload')]:assert sql(f"UPDATE {table} SET {col}={col}||'1' WHERE organization_id='{o}'",ok=False)!=0;assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  SAMPLES['responses'].append({'schema':'RecoveryListResult','body':c.call(r+'/cases')})
 if selected is None:check('all roles retain isolated evidence reads, writes require MFA humans, assignment is authorized and original evidence is immutable',authority)
 if selected is None and not os.environ.get('AZUMS_M28_NATIVE_PROBE'):
  other=outcomes.setup('m28-sandbox',SANDBOX);p=fresh_payout(other,'commit_then_timeout',asset='USDT_SOL');pay.wait(other['client'],other['org'],p['id'],'unknown_outcome');case=uncertain(other,create(other,'payout',p['id']));case=action(other,case,'lookup');pay.wait(other['client'],other['org'],p['id'],'chain_finalized_fixture');case=action(other,get(other,case['id']),'resolve');other['client'].call(r+'/cases',expected=404);CHECKS.append({'name':'separate sandbox recovers its own USDT intent without local tenant crossover','status':'PASS'})
 out=Path(os.environ.get('AZUMS_EVIDENCE_DIRECTORY',str(ROOT/'evidence/v2/m28')));out=out/('failure-lab/'+selected+'/'+uuid.uuid4().hex) if selected else out;out.mkdir(parents=True,exist_ok=True);report={'milestone':'V2 M28','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'fault_scenarios':len(SAMPLES['scenarios']),'duplicate_external_economic_actions':0,'native_chain_verified':False,'full_m28_done':False};(out/'api-checks.json').write_text(json.dumps(report,indent=2)+'\n');(out/'recovery-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n');(out/'invariant-report.json').write_text(json.dumps({**report,'status':'LOCAL_FIXTURE_INVARIANTS_VERIFIED','unknown_never_declared_failed':True,'case_actions_release_financial_holds':False,'external_or_independent_acceptance':False},indent=2)+'\n')
def entry(selected=None):
 try:main(selected)
 finally:(ROOT/'.local'/('m28-'+uuid.uuid4().hex+'-secret-values.json')).write_text(json.dumps({'secret':iam.SECRETS})+'\n')
if __name__=='__main__':
 parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--scenario',choices=SCENARIOS);entry(parser.parse_args().scenario)
