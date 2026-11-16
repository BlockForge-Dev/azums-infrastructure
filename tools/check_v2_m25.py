"""CCTP local fixtures: never a Circle sandbox or native chain acceptance claim."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,subprocess,time,uuid
import check_v2_m24 as risk
import check_v2_m20 as financial
import check_v2_m18 as pay
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from signer_customer_fixture import cctp_mint_proof
from dev_stack import compose,wait_ready
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];SAMPLES={}
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/crosschain-intents'
def get(c,o,id):return c.call(root(o)+'/'+id)['transfer']
def until(c,o,id,predicate):return pay.until(lambda:(v if predicate(v:=get(c,o,id)) else False),100)
def quote(f,source='solana-mainnet',**extra):
 dst='base-mainnet' if source=='solana-mainnet' else 'solana-mainnet'
 v={'source_wallet_id':f['wallets'][source],'destination_wallet_id':f['wallets'][dst],'asset':'USDC','amount_raw':'1000001','max_protocol_fee_raw':'0','destination_fee_ceiling_raw':'100000000000000','mode':'standard','valid_for_seconds':300};v.update(extra);return f['client'].call(root(f['org'])+'/quotes',v,expected=201)
def create(f,q,scenario='success',key=None,reference=None,expected=201):
 return f['client'].call(root(f['org']),{'quote_id':q['quote_id'],'merchant_reference':reference or 'cctp_'+uuid.uuid4().hex,'scenario':scenario},headers={'Idempotency-Key':key or 'cctp_'+uuid.uuid4().hex},expected=expected)
def configure(f):
 c=f['client'];o=f['org'];risk.ctl(c,o,enabled=True);risk.clear(f)
 refs=['fixture_wallet_cctp_'+uuid.UUID(w).hex for w in f['wallets'].values()]
 for ref in refs:
  for net in f['bindings']:risk.screen(c,o,'recipient',ref,net)
 financial.control(c,o)
 for net,w in f['wallets'].items():financial.policy(c,o,[w],asset='USDC_SOL' if net=='solana-mainnet' else 'USDC_BASE',recipients=refs,daily_limit_raw='18446744073709551615',per_transfer_raw='18446744073709551615',max_authorizations_per_minute=1000)
 ctl=c.call(root(o)+'/control')['control'];c.call(root(o)+'/control',{'expected_revision':ctl['revision'],'paused':False},method='PATCH')
 return refs
def setup(label,env=LOCAL):
 f=risk.setup(label,env);configure(f);return f
def burn(f,t):
 c=f['client'];o=f['org'];p=pay.approve(c,o,t['source'])['payout'];assert p['template']['crosschain_authorization']['transfer_id']==t['id'];packet,_=pay.signed(c,o,p,f['customer'],env=f['env']);pay.independent(packet,f['env']);return packet
def mint(f,t,ttl=300):
 c=f['client'];o=f['org'];t=get(c,o,t['id']);v=c.call(root(o)+'/'+t['id']+'/mint-approve',{'expected_revision':t['revision'],'ttl_seconds':ttl});proof=cctp_mint_proof(f['env'],f['customer'],v['template']);return proof
def submit_mint(f,t,proof,expected=200):return f['client'].call(root(f['org'])+'/'+t['id']+'/mint-signed',proof,expected=expected)
def complete(f,network='solana-mainnet',scenario='success'):
 t=create(f,quote(f,network),scenario)['transfer'];packet=burn(f,t);t=until(f['client'],f['org'],t['id'],lambda v:v['attestation'] is not None);proof=mint(f,t);submit_mint(f,t,proof);t=until(f['client'],f['org'],t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE');return t,packet,proof
def fresh_source(f):
 # Preserve immutable source reservations; create an independently mapped source.
 c=f['client'];o=f['org'];net='solana-mainnet';w=pay.provision(c,o,f['bindings'][net],f['env']);risk.screen(c,o,'wallet',w,net);f['wallets'][net]=w
 refs=['fixture_wallet_cctp_'+uuid.UUID(f['wallets']['base-mainnet']).hex]
 financial.policy(c,o,[w],asset='USDC_SOL',recipients=refs,daily_limit_raw='18446744073709551615',per_transfer_raw='18446744073709551615',max_authorizations_per_minute=1000)
 return w
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);f=setup('m25-owner');c=f['client'];o=f['org'];r=root(o);records={};packets={};mint_proofs={};roles={'owner':f['actor']}
 (ROOT/'.local/m25-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'org':o,'customer':f['customer']},indent=2)+'\n')
 def boundaries():
  caps=c.call(r+'/capabilities');assert caps['routes']==[[5,6],[6,5]] and caps['asset']=='USDC';assert not any(caps[k] for k in ['circle_connected','native_transaction_encoding','native_burn_verified','native_mint_verified','production_enabled','forwarder','fast_transfer','source_sponsorship']);SAMPLES['capabilities']=caps
  q=quote(f);v=q['quote'];assert v['expected_received_raw']==v['amount_raw'] and v['protocol_fee_raw']=='0' and v['source_fee_unit']=='lamports' and v['destination_fee_unit']=='wei';assert hashlib.sha256(q['document'].encode()).hexdigest()==q['document_sha256'];SAMPLES['quote']=q
 check('two exact USDC domain routes, standard-only internal fee assumptions and explicit Circle/native/forwarder boundaries',boundaries)
 def invalid():
  for extra in [{'asset':'USDT'},{'mode':'fast'},{'forwarder':True},{'amount_raw':'0'},{'amount_raw':'01'},{'amount_raw':'18446744073709551616'},{'max_protocol_fee_raw':'1000001'},{'destination_fee_ceiling_raw':'1'},{'destination_wallet_id':f['wallets']['solana-mainnet']},{'private_key':'forbidden'}]:
   q={'source_wallet_id':f['wallets']['solana-mainnet'],'destination_wallet_id':f['wallets']['base-mainnet'],'asset':'USDC','amount_raw':'1000001','max_protocol_fee_raw':'0','destination_fee_ceiling_raw':'100000000000000','mode':'standard','valid_for_seconds':300};q.update(extra);c.call(r+'/quotes',q,expected=400)
 check('same-chain, USDT, fast/forwarder-style inputs, wrong fee bounds, native keys and units above Solana u64 fail before a source payout',invalid)
 def both():
  for net in ['solana-mainnet','base-mainnet']:
   t,packet,proof=complete(f,net);assert t['source']['dispatch_attempts']==1 and t['mint_dispatches']==1 and not any(t[k] for k in ['native_burn_verified','circle_attestation_verified','native_mint_verified','financial_credit_created','production_enabled']);records[net]=t;packets[net]=packet;mint_proofs[net]=proof
   result=subprocess.run(['node','tools/verify_cctp_fixture.cjs'],input=json.dumps({'transfer':t,'provider_public_key':(ROOT/f['env']['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip()}).encode(),capture_output=True);assert result.returncode==0,'independent CCTP verifier failed (public payload omitted)'
 check('both directions require source customer/provider and separate destination customer signatures before independently verified fixture completion',both)
 def admission():
  q=quote(f);key='cctp_race_'+uuid.uuid4().hex;reference='race_'+uuid.uuid4().hex;c.fixture_budget(35)
  first=create(f,q,key=key,reference=reference)['transfer']
  with ThreadPoolExecutor(max_workers=4) as ex:vs=list(ex.map(lambda _:create(f,q,key=key,reference=reference,expected=200),range(20)))
  assert {v['transfer']['id'] for v in vs}=={first['id']} and {v['transfer']['source_payout_id'] for v in vs}=={first['source_payout_id']};create(f,q,key=key,reference=reference+'x',expected=409)
  c.call(r+'/'+first['id']+'/cancel',{});pay.approve(c,o,first['source'],expected=403);records['cancelled']=get(c,o,first['id'])
 check('twenty concurrent exact retries retain one intent/source instruction; changed input conflicts and cancelled unsigned source cannot be approved',admission)
 def delayed():
  t=create(f,quote(f),'attestation_delayed')['transfer'];packet=burn(f,t);p=pay.wait(c,o,t['source_payout_id'],'chain_finalized_fixture');t=get(c,o,t['id']);assert t['status']=='IN_TRANSIT' and t['mint_dispatches']==0
  t=until(c,o,t['id'],lambda v:v['attestation'] is not None);assert t['source']['dispatch_attempts']==1;proof=mint(f,t);submit_mint(f,t,proof);records['delayed']=until(c,o,t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE')
 check('a finalized source remains IN_TRANSIT during delayed attestation, then completes using the same single source burn',delayed)
 def unavailable():
  for scenario in ['attestation_missing','attestation_malformed','attestation_wrong_context']:
   t=create(f,quote(f),scenario)['transfer'];burn(f,t);pay.wait(c,o,t['source_payout_id'],'chain_finalized_fixture');time.sleep(2);t=get(c,o,t['id']);assert t['status']=='IN_TRANSIT' and t['attestation'] is None and t['mint_dispatches']==0
   c.call(r+'/'+t['id']+'/reconcile',{},expected=202);time.sleep(1);assert get(c,o,t['id'])['source']['dispatch_attempts']==1;records[scenario]=get(c,o,t['id'])
 check('missing, malformed and wrong-context attestations cannot mint or create another source payout and remain IN_TRANSIT',unavailable)
 def proofs():
  t=create(f,quote(f))['transfer'];burn(f,t);t=until(c,o,t['id'],lambda v:v['attestation'] is not None);a=json.loads(t['attestation']);bad=copy.deepcopy(a);bad['message']['recipient_reference']='fixture_wallet_attacker';c.call(r+'/'+t['id']+'/attestation',bad,expected=400)
  other=records['base-mainnet'];c.call(r+'/'+t['id']+'/attestation',json.loads(other['attestation']),expected=400)
  proof=mint(f,t);bad=copy.deepcopy(proof);bad['template']['amount_raw']='1';submit_mint(f,t,bad,expected=400);submit_mint(f,t,proof);submit_mint(f,t,proof);t=until(c,o,t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE');assert t['mint_dispatches']==1;records['proof_replays']=t
 check('attestation substitution and mint amount tampering are denied, while exact proof replay retains one nonce and one destination dispatch',proofs)
 def mint_failures():
  for scenario in ['mint_pending','mint_failed','mint_commit_then_timeout','mint_unavailable_before_submit']:
   t=create(f,quote(f),scenario)['transfer'];burn(f,t);t=until(c,o,t['id'],lambda v:v['attestation'] is not None);proof=mint(f,t);submit_mint(f,t,proof);t=until(c,o,t['id'],lambda v:v['status']=='IN_TRANSIT' and v['mint_dispatches']==1 and v['phase']!='MINT_DISPATCHING')
   assert t['source']['dispatch_attempts']==1;c.call(r+'/'+t['id']+'/reconcile',{},expected=202)
   if scenario=='mint_commit_then_timeout':t=until(c,o,t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE')
   else:time.sleep(2);t=get(c,o,t['id']);assert t['status']=='IN_TRANSIT'
   assert t['mint_dispatches']==1 and t['source']['dispatch_attempts']==1;records[scenario]=t
 check('pending, failed, lost-ack and absent mint outcomes preserve one source burn; only original identity evidence can resolve completion',mint_failures)
 def fences():
  t=create(f,quote(f))['transfer'];burn(f,t);t=until(c,o,t['id'],lambda v:v['attestation'] is not None);proof=mint(f,t)
  ctl=c.call(r+'/control')['control'];c.call(r+'/control',{'expected_revision':ctl['revision'],'paused':True},method='PATCH');submit_mint(f,t,proof,expected=403);c.call(r+'/control',{'expected_revision':ctl['revision']+1,'paused':False},method='PATCH');submit_mint(f,t,proof,expected=403)
  proof=mint(f,get(c,o,t['id']));financial.control(c,o,halted=True);submit_mint(f,t,proof,expected=403);financial.control(c,o,halted=False);submit_mint(f,t,proof,expected=403)
  proof=mint(f,get(c,o,t['id']));risk.screen(c,o,'recipient',t['quote']['recipient_reference'],t['quote']['destination_network_id'],'outage');submit_mint(f,t,proof,expected=403);risk.screen(c,o,'recipient',t['quote']['recipient_reference'],t['quote']['destination_network_id']);submit_mint(f,t,proof,expected=403)
  proof=mint(f,get(c,o,t['id']));submit_mint(f,t,proof);records['revision_fences']=until(c,o,t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE')
 check('CCTP halt, principal halt and changed destination risk invalidate old mint approvals even after resuming; a fresh unsigned approval is required',fences)
 def crash():
  t=create(f,quote(f),'crash_after_mint_dispatch')['transfer'];burn(f,t);t=until(c,o,t['id'],lambda v:v['attestation'] is not None);proof=mint(f,t);submit_mint(f,t,proof);t=until(c,o,t['id'],lambda v:v['result_code']=='mint_dispatch_lease_expired_unknown');assert t['mint_dispatches']==1 and t['source']['dispatch_attempts']==1
  c.call(r+'/'+t['id']+'/reconcile',{},expected=202);time.sleep(2);t=get(c,o,t['id']);assert t['status']=='IN_TRANSIT' and t['mint_dispatches']==1;records['worker_crash']=t;wait_ready(LOCAL)
 check('actual worker exit after durable mint dispatch leaves an unknown single-attempt liability; absence never authorizes source or mint replay',crash)
 def expiry():
  q=quote(f,valid_for_seconds=10);t=create(f,q)['transfer'];time.sleep(11);pay.approve(c,o,get(c,o,t['id'])['source'],expected=403);records['expired_quote']=get(c,o,t['id'])
  t=create(f,quote(f))['transfer'];burn(f,t);t=until(c,o,t['id'],lambda v:v['attestation'] is not None);proof=mint(f,t,ttl=10);time.sleep(11);submit_mint(f,t,proof,expected=400);assert get(c,o,t['id'])['mint_dispatches']==0;proof=mint(f,get(c,o,t['id']));submit_mint(f,t,proof);records['mint_expiry']=until(c,o,t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE')
 check('expired pre-burn quotes cannot sign; unsigned destination approval expiry can renew only against the same retained burn and attestation',expiry)
 def source_unknown():
  fresh_source(f);t=create(f,quote(f),'source_commit_then_timeout')['transfer'];burn(f,t);pay.wait(c,o,t['source_payout_id'],'unknown_outcome');assert get(c,o,t['id'])['attestation'] is None;c.call(r+'/'+t['id']+'/reconcile',{},expected=202);t=until(c,o,t['id'],lambda v:v['attestation'] is not None);proof=mint(f,t);submit_mint(f,t,proof);records['source_unknown']=until(c,o,t['id'],lambda v:v['status']=='DESTINATION_VERIFIED_FIXTURE');assert records['source_unknown']['source']['dispatch_attempts']==1
 check('unknown source burn recovers through M18 original-identity lookup without replacing the source instruction',source_unknown)
 def finality_regression():
  t,packet,proof=complete(f);evidence=t['mint_evidence'];id=t['source_payout_id']
  # Deliberately conflicting retained source state, not a simulated native reorg proof.
  sql(f"UPDATE payouts SET state='action_required_fixture',result_code='fixture_source_evidence_conflict',reservation_held=true,revision=revision+1 WHERE organization_id='{o}' AND id='{id}'")
  changed=get(c,o,t['id']);assert changed['status']=='IN_TRANSIT' and changed['mint_evidence']==evidence and changed['source']['dispatch_attempts']==1 and changed['mint_dispatches']==1;records['source_finality_conflict']=changed
 check('conflicting retained source finality immediately withdraws completion while preserving original mint evidence and both dispatch identities',finality_regression)
 def known_source_failure():
  fresh_source(f);t=create(f,quote(f),'source_failed')['transfer'];burn(f,t);pay.wait(c,o,t['source_payout_id'],'failed_confirmed_fixture');time.sleep(1);t=get(c,o,t['id']);assert t['source']['state']=='failed_confirmed_fixture' and not t['source']['reservation_held'] and t['attestation'] is None and t['mint_dispatches']==0
  c.call(r+'/'+t['id']+'/reconcile',{},expected=202);time.sleep(1);t=get(c,o,t['id']);assert t['source']['dispatch_attempts']==1 and t['attestation'] is None;records['known_source_failure']=t
 check('confirmed source failure stays explicit, releases the source reservation and cannot attest, mint or automatically retry the source',known_source_failure)
 def permissions():
  outsider=signup('m25-foreign');outsider['client'].call(r,expected=404)
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m25-'+role);roles[role]=a;c.call(pay.root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});assert a['client'].call(r)['limit']==200
   if role!='admin':a['client'].call(r+'/control',{'expected_revision':0,'paused':False},method='PATCH',expected=403)
  key=c.call(pay.root(o)+'/keys',{'name':'M25 scoped reader','scopes':['organization:read','payouts:read','payouts:write'],'environment':'sandbox','expires_in_seconds':3600},expected=201)['secret'];iam.SECRETS.append(key);k=iam.Client(key=key,base=c.base);k.call(r);sample=records['solana-mainnet'];k.call(r+'/'+sample['id']+'/mint-approve',{'expected_revision':sample['revision'],'ttl_seconds':300},expected=403)
  other=setup('m25-sandbox',SANDBOX);t,packet,proof=complete(other,'base-mainnet');assert t['status']=='DESTINATION_VERIFIED_FIXTURE';other['client'].call(r,expected=404);SAMPLES['sandbox']=t
 check('all roles retain tenant-scoped reads, MFA controls and approvals exclude keys, and the separate sandbox independently completes the reverse direction',permissions)
 def retention():
  for table,column in [('fixture_cctp_quotes','document'),('fixture_cctp_transfers','scenario'),('fixture_cctp_events','payload'),('fixture_cctp_mint_dispatches','proof_sha256'),('fixture_cctp_network_mints','payload')]:
   assert sql(f"UPDATE {table} SET {column}={column}||'x' WHERE organization_id='{o}'",ok=False)!=0;assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  SAMPLES['transfers']=c.call(r);SAMPLES['events']={v['id']:c.call(r+'/'+v['id']+'/events') for v in SAMPLES['transfers']['transfers']}
  for events in SAMPLES['events'].values():
   for e in events['events']:assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256']
  SAMPLES['records']=records;SAMPLES['source_packets']=packets;SAMPLES['mint_proofs']=mint_proofs
 check('database guards retain quotes, original source links, signed approvals, nonce effects and immutable decisions with exact digests',retention)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m25')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (out/'crosschain-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n');(out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M25','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'circle_sandbox_verified':False,'native_source_and_destination_independently_verified':False,'production_enabled':False,'full_m25_done':False},indent=2)+'\n')
 (ROOT/'.local/m25-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'auditor':pay.private(roles['auditor']),'org':o,'customer':f['customer'],'wallets':f['wallets'],'bindings':f['bindings']},indent=2)+'\n');print('PASS M25 two-way fixture slice; genuine Circle sandbox, native verification and independent acceptance remain open.')
if __name__=='__main__':
 try:main()
 finally:(ROOT/'.local/m25-qa-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
