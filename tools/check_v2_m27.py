"""M27 signed as-of statements and independently checked fixture exports.

Never certifies native chain settlement, ERP delivery or vendor screening.
"""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime,timezone
import copy,hashlib,json,subprocess,time,uuid
import check_v2_m26 as outcomes
import check_v2_m23 as sweep
import check_v2_m24 as risk
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import compose,wait_ready
pay=outcomes.pay;checkout=outcomes.checkout;ROOT=Path(__file__).resolve().parents[1]
CHECKS=[];SAMPLES={'responses':[],'requests':[],'receipts':{},'cohort':[]}

def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/evidence'
def create(f,t,scenario='success',key=None,expected=202,**extra):
 body={'expected_revision':t['revision'],'scenario':scenario};body.update(extra)
 r=f['client'].call(outcomes.root(f['org'])+'/'+t['id']+'/receipts',body,headers={'Idempotency-Key':key or 'receipt_'+uuid.uuid4().hex},expected=expected)
 if expected in [200,202]:SAMPLES['requests'].append({'schema':'EvidenceCreate','body':body});SAMPLES['responses'].append({'schema':'EvidenceCreateResult','body':r});return r['receipt']
 return r
def get(f,id,export=False):
 response=f['client'].call(root(f['org'])+'/receipts/'+id+('/export' if export else ''))
 if not any(x['schema']=='EvidenceReceiptResult' and ('bundle_document' in x['body']['receipt'])==export for x in SAMPLES['responses']):SAMPLES['responses'].append({'schema':'EvidenceReceiptResult','body':response})
 return response['receipt']
def wait(f,id,state='ISSUED'):
 return checkout.until(lambda:(r if (r:=get(f,id))['state']==state else None),80)
def independent(p,env=LOCAL,good=True,organization=None,receipt_key=None,provider_key=None):
 d=ROOT/'.local/m27-verifier';d.mkdir(parents=True,exist_ok=True);file=d/(uuid.uuid4().hex+'.json');file.write_text(json.dumps({'receipt':p}),encoding='utf-8')
 keys=ROOT/env['AZUMS_SIGNER_KEY_DIRECTORY'];args=['node','tools/verify_evidence_receipt.cjs','--input',str(file),'--receipt-key',str(receipt_key or keys/'receipt_public.hex'),'--provider-key',str(provider_key or keys/'provider_public.hex'),'--environment',env['AZUMS_ENVIRONMENT'],'--organization',organization or p['statement']['organization_id']]
 r=subprocess.run(args,capture_output=True,timeout=30);assert (r.returncode==0)==good,'offline receipt verification disagreed (input omitted); file '+file.name
 return json.loads(r.stdout) if good else None
def pause_workers(env=LOCAL):compose(env,'stop','worker',capture=True)
def resume_workers(env=LOCAL):compose(env,'start','worker',capture=True);wait_ready(env)
def save(name,value):SAMPLES['receipts'][name]=value;return value
def checkout_movement(f,order):
 # Organization movement lists are bounded metadata views. Resolve a linked
 # order through its scoped allocation API, even with >200 treasury deposits.
 def current():
  result=f['client'].call(pay.root(f['org'])+'/payment-orders/'+order['id']+'/allocations');assert result['financial_credit_created'] is False
  return next(({'id':a['movement_id']} for a in result['allocations'] if a['classification']=='finalized_on_time'),None)
 return checkout.until(current)

def main():
 wait_ready(LOCAL);f=outcomes.setup('m27-owner');c=f['client'];o=f['org'];r=root(o);roles={'owner':f['actor']}
 (ROOT/'.local/m27-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'org':o,'customer':f['customer']})+'\n')
 def boundaries():
  assert c.call(outcomes.root(o)+'/capabilities')['receipt_signing_enabled'] is True
  caps=c.call(r+'/capabilities');assert caps['external_trust_anchor_required'] and caps['max_bundle_bytes']==1048576 and all(caps[k] is False for k in ['native_chain_verified','actual_erp_delivery_verified','financial_credit_created','billing_enabled','production_enabled']);SAMPLES['responses'].append({'schema':'EvidenceCapabilities','body':caps})
  issuer=c.call(r+'/issuer-key');assert issuer['issuer_public_key']!=(ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip() and not issuer['production_key_certified'];SAMPLES['responses'].append({'schema':'EvidenceIssuerKey','body':issuer})
  t=outcomes.create(f,'100');SAMPLES['responses'].append({'schema':'EvidenceUnsignedResult','body':c.call(outcomes.root(o)+'/'+t['id']+'/evidence')});create(f,t,expected=409,expected_revision=999999)
  for extra in [{'native_chain_verified':True},{'signature':'forged'},{'expected_revision':'1'},{'scenario':'resign'}]:create(f,t,expected=400,**extra)
  c.call(outcomes.root(o)+'/'+t['id']+'/receipts',{'expected_revision':t['revision']},expected=400)
 check('separate issuer key, explicit as-of trust boundary, revision checks and strict receipt requests',boundaries)
 records={}
 def assets():
  for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
   amount=str(2**256-1) if asset=='USDC_BASE' else '1000001';p=outcomes.payout(f,amount,asset);t=outcomes.create(f,amount,asset_id=asset,merchant_reference='=SUM(1,2)' if asset=='USDC_SOL' else 'M27 '+asset);t=outcomes.ack(f,outcomes.allocation(f,t,[('payout',p['id'],amount)]));receipt=create(f,t);wait(f,receipt['id']);packet=save(asset,get(f,receipt['id'],True));v=independent(packet);assert v['payout_protocol_signatures_verified']==1 and v['business_state']=='FULFILLED_FIXTURE' and not v['native_chain_verified'];assert len(packet['bundle_document'])>4096;records[asset]=(t,packet)
  csv=records['USDC_SOL'][1]['reconciliation_document'];assert '"\'=SUM(1,2)"' in csv and '\r\n' in csv
 check('all three asset paths issue signatures, independently check customer/provider proofs and export exact uint256 and formula-safe CSV',assets)
 def idempotent():
  t=outcomes.get(f,records['USDT_SOL'][0]['id']);key='receipt_retry_'+uuid.uuid4().hex;first=create(f,t,key=key)
  with ThreadPoolExecutor(max_workers=4) as pool:results=list(pool.map(lambda _:create(f,t,key=key,expected=200),range(8)))
  assert {x['id'] for x in results}=={first['id']};create(f,t,key=key,scenario='issuer_unavailable',expected=409);wait(f,first['id']);second=create(f,t);wait(f,second['id']);assert second['id']!=first['id'];p=t['assessment']['facts'][0]['source']['id'];assert sql(f"SELECT count(*) FROM payout_dispatches WHERE organization_id='{o}' AND payout_id='{p}'")=='1'
 check('concurrent request replay keeps one immutable receipt; explicit later statements do not create payment dispatches',idempotent)
 def tamper():
  packet=records['USDC_SOL'][1]
  mutations=[lambda p:p['statement'].__setitem__('outcome_revision',99),lambda p:p['signed_receipt'].__setitem__('signature','00'*64),lambda p:p.__setitem__('bundle_document',p['bundle_document'].replace('1000001','1000002')),lambda p:p.__setitem__('bundle_document',p['bundle_document'].replace('solana-mainnet','base-mainnet')),lambda p:p.__setitem__('bundle_document',p['bundle_document'].replace('fixture_payout_','modified_payout_')),lambda p:p.__setitem__('bundle_document',p['bundle_document'].replace('INTERNAL_SIMULATION','INDEPENDENT_VENDOR_VERIFIED')),lambda p:p.__setitem__('reconciliation_document',p['reconciliation_document']+'changed')]
  for mutate in mutations:bad=copy.deepcopy(packet);mutate(bad);independent(bad,good=False)
  independent(packet,good=False,organization=str(uuid.uuid4()));independent(packet,good=False,receipt_key=ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex');independent(packet,good=False,provider_key=ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'receipt_public.hex')
  # Re-sign a changed source with an unrelated ephemeral TEST issuer. This proves
  # the provider check is independent of merely trusting a receipt signature.
  code="""const fs=require('fs'),crypto=require('crypto'),v=require('./tools/verify_evidence_receipt.cjs'),p=JSON.parse(fs.readFileSync(0,'utf8')),b=JSON.parse(p.bundle_document),f=b.facts.find(f=>f.source==='azums_payout_fixture'),d=JSON.parse(f.document);d.payout.signed_envelope=JSON.stringify({...JSON.parse(d.payout.signed_envelope),provider_signature:'00'.repeat(64)});f.document=v.canonical(d);f.document_sha256=crypto.createHash('sha256').update(f.document).digest('hex');p.bundle_document=v.canonical(b);const k=crypto.generateKeyPairSync('ed25519'),pub=k.publicKey.export({format:'der',type:'spki'}).subarray(-32).toString('hex'),s=p.signed_receipt.statement;s.bundle_sha256=crypto.createHash('sha256').update(p.bundle_document).digest('hex');s.issuer_key_id=crypto.createHash('sha256').update(Buffer.from(pub,'hex')).digest('hex');p.statement=s;p.issuer_public_key=pub;p.signed_receipt.issuer_public_key=pub;p.signed_receipt.statement_document=JSON.stringify(Object.fromEntries(Object.keys(JSON.parse(p.signed_receipt.statement_document)).map(k=>[k,s[k]])));p.signed_receipt.signature=crypto.sign(null,Buffer.from('AZUMS-OUTCOME-RECEIPT-V1\\n'+p.signed_receipt.statement_document),k.privateKey).toString('hex');try{v.verify(p,{receiptKey:pub,providerKey:d.provider_public_key,environment:s.environment,organization:s.organization_id});process.exit(1);}catch(e){if(!String(e.message).includes('provider signature'))throw e;process.stdout.write('PASS source signature rejected after valid test issuer signature');}"""
  result=subprocess.run(['node','-e',code],input=json.dumps(packet).encode(),capture_output=True,timeout=30);assert result.returncode==0 and result.stdout.startswith(b'PASS')
 check('offline verifier rejects amount, chain, transaction, signer evidence, trust, CSV, context and anchor tampering, including a re-signed invalid source',tamper)
 def stale():
  t,old=records['USDC_SOL'];before=old['signed_receipt'];current=outcomes.get(f,t['id']);c.call(outcomes.root(o)+'/'+t['id']+'/disputes',{'expected_revision':current['revision'],'reason':'Customer disputes an issued as-of fixture statement'},expected=201);after=get(f,old['id'],True);assert after['currentness']=='STALE_OUTCOME_PROJECTION' and after['signed_receipt']==before and after['bundle_document']==old['bundle_document'];independent(after);create(f,t,expected=409);current=outcomes.get(f,t['id']);new=create(f,current);wait(f,new['id']);assert independent(get(f,new['id'],True))['business_state']=='DISPUTED';save('disputed',get(f,new['id'],True))
 check('later disputes mark prior receipts stale without changing their signed bytes; fresh statements retain the disputed outcome',stale)
 def uncertain():
  t=outcomes.get(f,records['USDT_SOL'][0]['id'])
  for scenario in ['commit_then_timeout','issuer_unavailable','crash_after_dispatch']:
   receipt=create(f,t,scenario);wait(f,receipt['id'],'UNKNOWN');c.call(r+'/receipts/'+receipt['id']+'/reconcile',{},expected=202)
   value=wait(f,receipt['id'],'ISSUED' if scenario=='commit_then_timeout' else 'UNKNOWN');assert value['dispatches']==1
   if scenario=='commit_then_timeout':independent(get(f,value['id'],True))
   else:
    checkout.until(lambda:get(f,value['id'])['result_code']=='issuer_lookup_inconclusive_no_resign');assert get(f,value['id'])['signed_receipt'] is None
   assert sql(f"SELECT dispatches FROM proof_receipts WHERE id='{receipt['id']}'")=='1';save(scenario,get(f,receipt['id'],scenario=='commit_then_timeout'))
 check('lost signing acknowledgement recovers the original signature; unissued and actual worker-crash outcomes remain unknown with lookup only',uncertain)
 def roles_check():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m27-'+role);roles[role]=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});rc=a['client'];rc.call(r+'/capabilities');rc.call(r+'/issuer-key');rc.call(r+'/receipts');rc.call(r+'/receipts/'+records['USDT_SOL'][1]['id']+'/export');rc.call(r+'/receipts/'+records['USDT_SOL'][1]['id']+'/facts')
   create({**f,'client':rc},records['USDT_SOL'][0],expected=403 if role in ['auditor','approver'] else 409,expected_revision=999999)
   if role in ['auditor','approver']:rc.call(r+'/receipts/'+records['USDT_SOL'][1]['id']+'/reconcile',{},expected=403)
  foreign=signup('m27-foreign');foreign['client'].call(r+'/receipts',expected=404);foreign['client'].call(r+'/receipts/'+records['USDT_SOL'][1]['id']+'/export',expected=404)
  key=c.call(pay.root(o)+'/keys',{'name':'M27 export integration','scopes':['organization:read','outcomes:read','outcomes:write'],'environment':'sandbox','expires_in_seconds':3600},expected=201);kc=pay.pace(iam.Client(key=key['secret'],base=c.base));kc.call(r+'/receipts/'+records['USDT_SOL'][1]['id']+'/export')
  pause_workers()
  try:
   receipt=create({**f,'client':kc},outcomes.get(f,records['USDT_SOL'][0]['id']));c.call(r+'/receipts/'+receipt['id']+'/reconcile',{},expected=409);c.call(pay.root(o)+'/keys/'+key['id'],{},method='DELETE')
  finally:resume_workers()
  value=wait(f,receipt['id'],'BLOCKED_AUTHORITY');assert value['dispatches']==0;kc.call(r+'/receipts',expected=401)
 check('all seven roles can inspect exports, auditors cannot issue, tenants are isolated and revoked queued integration authority blocks signing',roles_check)
 def incomplete():
  for label,amount,extra in [('unallocated','1',{}),('expired','1',{'deadline_epoch':int(time.time())-60}),('partial','200',{'partial_policy':'accept_partial'}),('overpaid','50',{}),('late','100',{'deadline_epoch':int(time.time())-60}),('wrong_recipient','100',{'destination_reference':'fixture_wallet_other'})]:
   t=outcomes.create(f,amount,require_ledger_ack=False,**extra)
   if label not in ['unallocated','expired']:
    p=outcomes.payout(f,'100');t=outcomes.allocation(f,t,[('payout',p['id'],'100')])
   receipt=create(f,t);wait(f,receipt['id']);packet=get(f,receipt['id'],True);assert independent(packet)['business_state']==t['summary']['business_state'];save(label,packet)
  p=outcomes.payout(f,'100',finalize=False);t=outcomes.allocation(f,outcomes.create(f,'100'),[('payout',p['id'],'100')]);receipt=create(f,t);wait(f,receipt['id']);packet=get(f,receipt['id'],True);v=independent(packet);assert v['business_state']=='PENDING_CHAIN_OR_AMOUNT' and v['payout_protocol_signatures_verified']==0;save('unsigned_pending',packet)
 check('unallocated, expired, partial, excess, late, wrong-recipient and unsigned pending evidence remains incomplete or reviewable in independently checked receipts',incomplete)
 def bounded():
  t=outcomes.create(f,'1');before=sql(f"SELECT count(*) FROM proof_receipts WHERE organization_id='{o}'")
  sql(f"INSERT INTO outcome_events(id,organization_id,obligation_id,revision,event_type,payload,payload_sha256) SELECT gen_random_uuid(),organization_id,obligation_id,100000+v,'m27_history_bound_fixture',payload,payload_sha256 FROM (SELECT * FROM outcome_events WHERE organization_id='{o}' AND obligation_id='{t['id']}' LIMIT 1) e CROSS JOIN generate_series(1,1001) v")
  create(f,t,expected=400);assert sql(f"SELECT count(*) FROM proof_receipts WHERE organization_id='{o}'")==before
 check('complete evidence over the history bound fails atomically without signing a silently truncated bundle',bounded)
 def risk_labels():
  rf=risk.setup('m27-risk-label');risk.ctl(rf['client'],rf['org'],enabled=True);risk.clear(rf);p=outcomes.payout(rf,'1000001');t=outcomes.ack(rf,outcomes.allocation(rf,outcomes.create(rf),[('payout',p['id'],'1000001')]));receipt=create(rf,t);wait(rf,receipt['id']);packet=get(rf,receipt['id'],True);independent(packet);facts=json.loads(packet['bundle_document'])['facts'];claim=next(x for x in facts if x['source']=='azums_risk_fixture');assert claim['trust_level']=='INTERNAL_SIMULATION' and claim['independent_verification'] is False and claim['claim_type']=='internal_screening_snapshot_not_vendor_attestation';save('internal_risk_not_vendor',packet)
 check('enabled risk snapshots retain original digests and internal simulation provenance without becoming vendor or compliance attestations',risk_labels)
 def cohort():
  sf=sweep.setup('m27-cohort');sc=sf['client'];so=sf['org'];sf['assets']={a['asset_id']:{**a,'version':a['asset_version']} for a in sc.call(pay.root(so)+'/registry')['registry']['assets']};sf['wallets']={n:pay.provision(sc,so,b,sf['env']) for n,b in sf['bindings'].items()}
  sweep.index(sf);sweep.index(sf,True);source=next(x for x in sf['sources'] if x['asset']=='USDC_BASE');rule=sweep.newrule(sc,so,source,sf['treasuries']['base-mainnet'],max_sweep_raw='10000000');plan=sweep.evaluate(sc,so,rule)['proposal'];instruction,_=sweep.execute(sc,so,plan,sf['customer']);sp=pay.wait(sc,so,instruction['id'],'chain_finalized_fixture');ordinary=outcomes.payout(sf,'10000000','USDT_SOL');entries=[]
  for kind in ['order','payout','sweep']:
   for i in range(10):
    if kind=='order':
     asset=['USDC_SOL','USDT_SOL','USDC_BASE'][i%3];case=outcomes.fresh_collection(sf,'audit_order_'+str(i),asset,'1000000');order=checkout.create(sc,so,case)['order'];checkout.feed(sc,so,case);m=checkout_movement(sf,order);t=outcomes.create(sf,'1000000',kind='order',asset_id=asset,direction='incoming',destination_reference='fixture_destination_'+uuid.UUID(case['destination_id']).hex,checkout_order_id=order['id']);t=outcomes.allocation(sf,t,[('collection_movement',m['id'],'1000000')]);t=checkout.until(lambda:(v if (v:=outcomes.get(sf,t['id']))['summary']['chain_state']=='FINALIZED_FIXTURE' else None))
    else:
     p=sp if kind=='sweep' else ordinary;t=outcomes.create(sf,'1000000',kind='payout_obligation',asset_id=p['asset_id'],destination_reference=p['recipient_reference']);t=outcomes.allocation(sf,t,[('payout',p['id'],'1000000')])
    if i%3!=0:t=outcomes.ack(sf,t,status='rejected' if i%3==2 else 'accepted')
    receipt=create(sf,t);entries.append((kind,t,receipt))
   print('Prepared ten '+kind+' as-of audit fixtures.',flush=True)
  auditor=signup('m27-cohort-auditor');sc.call(pay.root(so)+'/invitations',{'email':auditor['email'],'role':'auditor'},expected=201);auditor['client'].call('/v1/invitations/accept',{'token':iam.mailbox(auditor['email'])['token']});af={**sf,'client':pay.pace(auditor['client'])}
  for kind,t,receipt in entries:
   wait(af,receipt['id']);packet=get(af,receipt['id'],True);v=independent(packet);assert v['business_state']==t['summary']['business_state'];assert kind!='order' or v['collection_fixture_events_checked']>0;assert kind!='sweep' or 'azums_treasury_fixture' in v['source_fact_types'];af['client'].call(root(so)+'/receipts/'+receipt['id']+'/facts');SAMPLES['cohort'].append({'category':kind,'receipt':packet,'verification':v})
  assert len(SAMPLES['cohort'])==30;assert {x['verification']['business_state'] for x in SAMPLES['cohort']}=={'PENDING_LEDGER_ACK','FULFILLED_FIXTURE','REVIEW_REQUIRED'}
  (ROOT/'.local/m27-cohort-fixtures.json').write_text(json.dumps({'auditor':pay.private(auditor),'owner':pay.private(sf['actor']),'org':so})+'\n')
 check('a regular auditor reconstructs thirty signed order, payout and sweep outcomes with original source traces, exact money and three distinct business states',cohort)
 def retention():
  receipt=records['USDT_SOL'][1]
  for table,column in [('proof_receipts','statement'),('proof_receipts','bundle_document'),('proof_receipts','signed_receipt'),('proof_receipt_facts','document'),('proof_receipt_events','payload')]:
   assert sql(f"UPDATE {table} SET {column}={column}||'1' WHERE organization_id='{o}'",ok=False)!=0;assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  trace=c.call(r+'/receipts/'+receipt['id']+'/facts');assert trace['immutable'];assert all(hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'] for e in trace['events']);SAMPLES['responses'].append({'schema':'EvidenceFactsResult','body':trace});SAMPLES['responses'].append({'schema':'EvidenceReceiptList','body':c.call(r+'/receipts')});SAMPLES['responses'].append({'schema':'EvidenceReceiptList','body':c.call(outcomes.root(o)+'/'+receipt['obligation_id']+'/receipts')})
 check('database guards preserve signed statements, source facts and decision events; each retained event digest matches its bytes',retention)
 if not bool(__import__('os').environ.get('AZUMS_M27_NATIVE_PROBE')):
  other=outcomes.setup('m27-sandbox',SANDBOX);p=outcomes.payout(other,'1000001','USDT_SOL');t=outcomes.ack(other,outcomes.allocation(other,outcomes.create(other,'1000001',asset_id='USDT_SOL'),[('payout',p['id'],'1000001')]));receipt=create(other,t);wait(other,receipt['id']);packet=get(other,receipt['id'],True);independent(packet,SANDBOX);independent(packet,good=False);other['client'].call(r+'/receipts/'+records['USDT_SOL'][1]['id']+'/export',expected=404);save('sandbox',packet);CHECKS.append({'name':'sandbox issuer, environment, tenant and externally pinned key remain separate','status':'PASS'})
 out=Path(__import__('os').environ.get('AZUMS_EVIDENCE_DIRECTORY',str(ROOT/'evidence/v2/m27')));out.mkdir(parents=True,exist_ok=True);(out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M27','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'native_chain_verified':False,'actual_erp_delivery_verified':False},indent=2)+'\n');(out/'receipt-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n');(ROOT/'.local/m27-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
if __name__=='__main__':
 try:main()
 finally:(ROOT/'.local'/('m27-'+uuid.uuid4().hex+'-secret-values.json')).write_text(json.dumps({'secret':iam.SECRETS})+'\n')
