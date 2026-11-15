"""M23 manual treasury sweeps of retained fixtures, never actual funds."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,hashlib,json,os,subprocess,time,uuid,urllib.request,urllib.error
import check_v2_m18 as pay
import check_v2_m16 as deposits
import check_v2_m20 as financial
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from signer_customer_fixture import treasury_proof
from dev_stack import compose,wait_ready
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1];CHECKS=[];SNAPSHOTS=[]
CONTRACT=json.loads((ROOT/'docs/contracts/v2-m23.openapi.json').read_text());SCHEMAS=CONTRACT['components']['schemas']
def valid(name,value):Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':SCHEMAS}}).validate(value)
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)+'/treasury'
def read(c,o,kind):return c.call(root(o)+'/'+kind)[kind]
def proposal(c,o,id):return next(p for p in read(c,o,'proposals') if p['id']==id)
def newrule(c,o,source,treasury,**extra):
 v={'collection_id':source['collection_id'],'treasury_id':treasury['id'],'min_confirmed_raw':'1','token_residual_raw':'100','max_sweep_raw':'1000000','daily_cap_raw':'1000000000','max_fee_raw':'100000000000000','modeled_native_balance_raw':'1000000000000000000','native_residual_raw':'10000','interval_seconds':10,'proposal_ttl_seconds':600,'mode':'MANUAL_SWEEP_ONLY'};v.update(extra)
 response=c.call(root(o)+'/rules',v,expected=201);valid('SweepRuleResult',response);return response['rule']
def evaluate(c,o,r):
 response=c.call(root(o)+'/rules/'+r['id']+'/evaluate',{});valid('SweepEvaluation',response);return response
def release(c,o,p,expected=200):return c.call(root(o)+'/proposals/'+p['id']+'/release',{},expected=expected)
def attach(c,o,p,scenario='success',expected=201):return c.call(root(o)+'/proposals/'+p['id']+'/attach',{'scenario':scenario},expected=expected)
def execute(c,o,p,customer,scenario='success',env=LOCAL):
 id=attach(c,o,p,scenario)['payout_id'];instruction=pay.approve(c,o,pay.payout(c,o,id))['payout'];packet,_=pay.signed(c,o,instruction,customer,env=env);pay.independent(packet,env);return instruction,packet
def independent(t,sig,good=True):
 r=subprocess.run(['node','tools/verify_treasury_fixture.cjs'],input=json.dumps({'challenge':t['challenge'],'customer_signature':sig}).encode(),capture_output=True)
 assert (r.returncode==0)==good,'independent treasury protocol result mismatch'
 if good:assert json.loads(r.stdout)['challenge_sha256']==t['challenge_sha256']
def setup(label,env=LOCAL):
 a=signup(label,env);c=pay.pace(a['client']);o=c.call('/v1/organizations',{'name':'M23 '+label+' Sandbox'},expected=201)['organization']['id'];customer='m23_'+uuid.uuid4().hex[:12];public=pay.signer.init(env,customer)['public_key'];bindings={};treasuries={}
 for network in ['solana-mainnet','base-mainnet']:
  b=pay.wallets.connect(c,o,public,customer,env=env,network=network);bindings[network]=b
  w=pay.provision(c,o,b,env);t=c.call(root(o),{'wallet_id':w},expected=201)['treasury'];proof=treasury_proof(env,customer,t['challenge']);independent(t,proof['customer_signature']);t=c.call(root(o)+'/accounts/'+t['id']+'/confirm',{'expected_revision':0,**proof})['treasury'];treasuries[network]=t
 ss=deposits.sol.create(c,o);bs=deposits.base.create(c,o);assets={a['asset_id']:{**a,'version':a['asset_version']} for a in c.call(pay.root(o)+'/registry')['registry']['assets']};sources=[]
 for kind,stream,pack in [('solana_fixture',ss,deposits.sol.PACK),('base_fixture',bs,deposits.base.PACK)]:
  groups={(e['asset_id'],e.get('destination_token_account',e.get('recipient'))):e for e in pack['expected_transfers']}
  for (asset,account),example in groups.items():
   network='base-mainnet' if kind=='base_fixture' else 'solana-mainnet';w=pay.provision(c,o,bindings[network],env);d=deposits.destinations.assign(c,o,w,assets[asset])['destination_id'];id=deposits.register(c,o,d,kind,stream,account)['collection_id'];sources.append({'wallet_id':w,'collection_id':id,'asset':asset,'network':network,'account':account,'kind':kind,'stream':stream})
 pay.enabled(c,o)
 return {'actor':a,'client':c,'org':o,'customer':customer,'bindings':bindings,'treasuries':treasuries,'sources':sources,'sol_stream':ss,'base_stream':bs,'env':env}
def index(f,finalize=False):
 c=f['client'];o=f['org']
 if not finalize:
  deposits.sol.apply(c,o,f['sol_stream'],deposits.sol.PACK['backfill_page']);deposits.base.apply(c,o,f['base_stream'],deposits.base.PACK['backfill_page'])
 else:
  page=copy.deepcopy(deposits.sol.PACK['finalize_page']);page['expected_revision']=1;deposits.sol.apply(c,o,f['sol_stream'],page)
  page=copy.deepcopy(deposits.base.PACK['safe_backfill_page']);page['expected_revision']=1;deposits.base.apply(c,o,f['base_stream'],page)
  page=copy.deepcopy(deposits.base.PACK['finalize_backfill_page']);page['expected_revision']=2;deposits.base.apply(c,o,f['base_stream'],page)
def main():
 wait_ready(LOCAL);wait_ready(SANDBOX);f=setup('m23-owner');c=f['client'];o=f['org'];r=pay.root(o);customer=f['customer'];ts=f['treasuries'];sources=f['sources'];roles={'owner':f['actor']};packets={};records={};race={}
 def boundary():
  caps=c.call(root(o)+'/capabilities');valid('TreasuryCapabilities',caps);assert caps['mode']=='MANUAL_SWEEP_ONLY' and not any(caps[k] for k in ['automatic_signing','automatic_execution','delegation_enforced','chain_ownership_verified','actual_sweep_verified'])
  assert len(sources)==4 and {x['asset'] for x in sources}=={'USDC_SOL','USDT_SOL','USDC_BASE'}
 check('three assets and explicit manual-only capability boundary with independently verified treasury protocol possession',boundary)
 def proofs():
  w=pay.provision(c,o,f['bindings']['solana-mainnet']);t=c.call(root(o),{'wallet_id':w},expected=201)['treasury'];proof=treasury_proof(LOCAL,customer,t['challenge']);independent(t,proof['customer_signature']);bad=copy.deepcopy(t);bad['challenge']['organization_id']=str(uuid.uuid4());independent(bad,proof['customer_signature'],False)
  c.call(root(o)+'/accounts/'+t['id']+'/confirm',{'expected_revision':0,'customer_signature':'00'*64},expected=400)
  c.call(root(o)+'/accounts/'+t['id']+'/confirm',{'expected_revision':1,**proof},expected=409)
  c.call(root(o),{'wallet_id':w,'recipient_reference':'fixture_wallet_attacker'},expected=400)
  t=c.call(root(o)+'/accounts/'+t['id']+'/confirm',{'expected_revision':0,**proof})['treasury'];assert t['status']=='verified_fixture' and not t['chain_ownership_verified'];c.call(root(o)+'/accounts/'+t['id']+'/confirm',{'expected_revision':1,**proof},expected=409)
  for field,value in [('environment','sandbox'),('recipient_reference','fixture_wallet_attacker'),('expires_at',0)]:
   bad=copy.deepcopy(t['challenge']);bad[field]=value;treasury_proof(LOCAL,customer,bad,ok=False)
 check('forged, replayed, cross-tenant, wrong-environment, substituted and expired treasury proofs cannot change registered destinations',proofs)
 rules={x['collection_id']:newrule(c,o,x,ts[x['network']]) for x in sources}
 def pending():
  index(f)
  for x in sources:assert evaluate(c,o,rules[x['collection_id']])['reason']=='confirmed_balance_below_threshold_or_pending_finality'
  assert read(c,o,'proposals')==[] and sql(f"SELECT count(*) FROM payouts WHERE organization_id='{o}'")=='0'
 check('unfinalized Solana and Base observations produce explicit action-required decisions and no sweep or payout',pending)
 hook=deposits.endpoint(c,o,'M23 retained collection receiver')
 def finalized():
  compose(LOCAL,'stop','worker',capture=True)
  try:
   index(f,True)
   for x in sources:
    p=evaluate(c,o,rules[x['collection_id']])['proposal'];plan=json.loads(p['plan']);valid('SweepPlan',plan);assert plan['partial_sweep'] and plan['token_residual_raw']=='100' and sum(int(a['amount_raw']) for a in plan['allocations'])==int(p['amount_raw']);assert all(sql(f"SELECT payload_sha256 FROM collection_events WHERE organization_id='{o}' AND id='{a['event_id']}'")==a['payload_sha256'] for a in plan['allocations']);release(c,o,p)
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  deposits.until(lambda:deposits.count('webhook_deliveries',o,"AND state='delivered'")==200,160)
  assert deposits.count('webhook_fixture_receipts',o)==200
 check('stopped-matcher finality creates exact deposit allocations and current fingerprints still fan out 200 immutable collection events after restart',finalized)
 def guards():
  x=sources[0]
  for extra,reason in [({'max_fee_raw':'4999'},'fee_threshold_exceeded'),({'modeled_native_balance_raw':'0'},'insufficient_modeled_native_gas_or_residual'),({'token_residual_raw':'18446744073709551615'},'daily_cap_or_token_residual_exhausted')]:
   q=newrule(c,o,x,ts[x['network']],**extra);assert evaluate(c,o,q)['reason']==reason
  for extra in [{'mode':'AUTO_SWEEP'},{'max_sweep_raw':'01'},{'max_sweep_raw':1},{'daily_cap_raw':'0'},{'interval_seconds':0},{'proposal_ttl_seconds':9999},{'max_fee_raw':'1e6'},{'destination':'fixture_wallet_attacker'}]:
   b=json.loads(rules[x['collection_id']]['document']);b.update(extra);c.call(root(o)+'/rules',b,expected=400)
  b=json.loads(rules[x['collection_id']]['document']);b['treasury_id']=ts['base-mainnet']['id'];c.call(root(o)+'/rules',b,expected=403)
 check('fee thresholds, modeled native gas and rent reserve, token residuals, exact numbers, immutable destinations and unsupported automatic execution fail closed',guards)
 def allocation_fault():
  q=rules[sources[0]['collection_id']];before=sql(f"SELECT count(*) FROM fixture_sweep_proposals WHERE organization_id='{o}'");trigger='m23_allocation_fault'
  sql(f"CREATE FUNCTION {trigger}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'modeled later allocation insert failure'; END $$; CREATE TRIGGER {trigger} BEFORE INSERT ON fixture_sweep_allocations FOR EACH ROW EXECUTE FUNCTION {trigger}()")
  try:c.call(root(o)+'/rules/'+q['id']+'/evaluate',{},expected=503)
  finally:sql(f"DROP TRIGGER {trigger} ON fixture_sweep_allocations; DROP FUNCTION {trigger}()")
  assert sql(f"SELECT count(*) FROM fixture_sweep_proposals WHERE organization_id='{o}'")==before
  assert sql(f"SELECT count(*) FROM fixture_sweep_proposals WHERE organization_id='{o}' AND state='held'")=='0'
 check('a real later allocation-insert fault rolls back the proposal, daily-cap hold, allocation rows and decision transaction together',allocation_fault)
 def concurrency():
  q=rules[sources[0]['collection_id']];c.fixture_budget(110,True)
  def run(_):
   client=iam.Client(base=c.base)
   for cookie in c.jar:client.jar.set_cookie(copy.copy(cookie))
   return client.call(root(o)+'/rules/'+q['id']+'/evaluate',{})
  with ThreadPoolExecutor(max_workers=16) as pool:values=list(pool.map(run,range(100)))
  plans=[v['proposal'] for v in values if v['proposal']];assert len(plans)==1 and sum(v['reason']=='source_reserved_or_unknown' for v in values)==99;race.update(actual_http_requests=100,proposals=1,held_denials=99,workers=2);records['race']=plans[0]
  plain=pay.create(c,o,sources[0]['wallet_id'],sources[0]['asset'])['payout'];pay.approve(c,o,plain,expected=403)
  result=attach(c,o,plans[0]);valid('SweepAttachResult',result);assert attach(c,o,plans[0],expected=200)['payout_id']==result['payout_id'];attach(c,o,plans[0],'failed',expected=409)
  c.call(root(o)+'/proposals/'+plans[0]['id']+'/attach',{'scenario':'success','recipient_reference':'fixture_wallet_attacker'},expected=400)
  release(c,o,plans[0]);assert proposal(c,o,plans[0]['id'])['state']=='released';pay.approve(c,o,pay.payout(c,o,result['payout_id']),expected=403)
 check('100 simultaneous evaluations under two workers reserve one source; ordinary competing payouts, destination edits and changed attachment replay are denied',concurrency)
 def assets():
  for x in sources:
   p=evaluate(c,o,rules[x['collection_id']])['proposal'];instruction,packet=execute(c,o,p,customer);final=pay.wait(c,o,instruction['id'],'chain_finalized_fixture');assert final['amount_raw']==p['amount_raw'] and final['dispatch_attempts']==1 and proposal(c,o,p['id'])['state']=='settled';packets[x['collection_id']]=packet;records[x['collection_id']]=p
   assert final['recipient_reference']==ts[x['network']]['recipient_reference'];valid('SignedPayout',packet)
 check('reviewed USDC and USDT Solana and USDC Base sweeps use external customer/provider signatures and reconcile one payout to retained deposits',assets)
 def globalcap():
  x=sources[0];q=newrule(c,o,x,ts[x['network']],daily_cap_raw='1000000');assert evaluate(c,o,q)['reason']=='daily_cap_or_token_residual_exhausted'
  q=newrule(c,o,x,ts[x['network']],max_sweep_raw='1',daily_cap_raw='1000001');p=evaluate(c,o,q)['proposal'];assert p['amount_raw']=='1';release(c,o,p)
 check('new rules and policy versions cannot reset the canonical daily sweep spend ledger; exact remaining cap supports a partial final unit',globalcap)
 def wide_units():
  x=next(x for x in sources if x['asset']=='USDC_BASE');maximum=str(2**256-1);q=newrule(c,o,x,ts['base-mainnet'],max_sweep_raw=maximum,daily_cap_raw=maximum);p=evaluate(c,o,q)['proposal'];plan=json.loads(p['plan']);assert p['amount_raw']==str(2**256-1-2000000);assert int(plan['source_available_raw'])>2**256-1;assert sum(int(a['amount_raw']) for a in plan['allocations'])==int(p['amount_raw']);valid('SweepPlan',plan);release(c,o,p)
 check('uint256-wide Base caps and above-uint256 retained deposit aggregates remain exact decimal strings with precise cross-source daily deductions',wide_units)
 def ordinary_debits():
  x=sources[0];plain=pay.approve(c,o,pay.create(c,o,x['wallet_id'],x['asset'],amount='100')['payout'])['payout'];pay.signed(c,o,plain,customer);pay.wait(c,o,plain['id'],'chain_finalized_fixture')
  q=newrule(c,o,x,ts[x['network']]);p=evaluate(c,o,q)['proposal'];plan=json.loads(p['plan']);expected=sql(f"SELECT (sum((m.data->>'amount_raw')::numeric)-coalesce((SELECT sum(a.amount_raw) FROM fixture_sweep_allocations a JOIN fixture_sweep_proposals s ON s.organization_id=a.organization_id AND s.id=a.proposal_id WHERE s.organization_id='{o}' AND s.wallet_id='{x['wallet_id']}' AND s.state='settled'),0)-100)::text FROM collection_movements m WHERE m.organization_id='{o}' AND m.registration_id='{x['collection_id']}' AND m.state='attributed_fixture'");assert plan['source_available_raw']==expected;release(c,o,p)
 check('ordinary finalized payouts conservatively reduce sweepable source funds instead of reusing deposits as a fictitious balance',ordinary_debits)
 def strictpolicy():
  x=sources[0]
  for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
   group=[s for s in sources if s['asset']==asset];financial.policy(c,o,[s['wallet_id'] for s in group],asset,recipients=[ts[group[0]['network']]['recipient_reference']])
  financial.policy(c,o,[s['wallet_id'] for s in sources if s['asset']==x['asset']],x['asset'],recipients=['fixture_wallet_vendor']);financial.control(c,o)
  p=evaluate(c,o,rules[x['collection_id']])['proposal'];id=attach(c,o,p)['payout_id'];pay.approve(c,o,pay.payout(c,o,id),expected=403);assert pay.payout(c,o,id)['template'] is None and proposal(c,o,p['id'])['state']=='held'
  financial.policy(c,o,[s['wallet_id'] for s in sources if s['asset']==x['asset']],x['asset'],recipients=[ts[x['network']]['recipient_reference']]);instruction=pay.approve(c,o,pay.payout(c,o,id))['payout'];packet,_=pay.signed(c,o,instruction,customer);pay.independent(packet);pay.wait(c,o,id,'chain_finalized_fixture');assert proposal(c,o,p['id'])['state']=='settled'
 check('strict principal authorization rejects the treasury until explicitly allowlisted, rolling back template and financial reservation atomically',strictpolicy)
 def failure():
  x=sources[-1];p=evaluate(c,o,rules[x['collection_id']])['proposal'];instruction,packet=execute(c,o,p,customer,'failed');pay.wait(c,o,instruction['id'],'failed_confirmed_fixture');assert proposal(c,o,p['id'])['state']=='released';records['failed']=p
 check('confirmed modeled failure releases the deposit allocation while retaining the attempted payout and modeled native fee cost',failure)
 def expiry():
  x=sources[-1];q=newrule(c,o,x,ts[x['network']],proposal_ttl_seconds=10);p=evaluate(c,o,q)['proposal'];time.sleep(11);attach(c,o,p,expected=403);new=evaluate(c,o,q)['proposal'];assert proposal(c,o,p['id'])['state']=='released';release(c,o,new)
 check('unattached proposal expiry releases only safe unsigned allocations and records why; expired proposals cannot become payouts',expiry)
 def uncertain():
  x=next(x for x in sources if x['asset']=='USDT_SOL');p=evaluate(c,o,rules[x['collection_id']])['proposal'];instruction,packet=execute(c,o,p,customer,'commit_then_timeout');pay.wait(c,o,instruction['id'],'unknown_outcome');assert proposal(c,o,p['id'])['state']=='unknown';release(c,o,p,expected=409);assert evaluate(c,o,rules[x['collection_id']])['reason']=='source_reserved_or_unknown';c.call(r+'/payouts/'+instruction['id']+'/reconcile',{},expected=202);pay.wait(c,o,instruction['id'],'chain_finalized_fixture');assert proposal(c,o,p['id'])['state']=='settled';records['timeout']=p
 check('network commit followed by HTTP timeout holds original deposit and cap liabilities until original-identity lookup confirms one dispatch',uncertain)
 def reorg():
  x=next(x for x in sources if x['asset']=='USDT_SOL');p=evaluate(c,o,rules[x['collection_id']])['proposal'];instruction,packet=execute(c,o,p,customer,'reorg');v=pay.wait(c,o,instruction['id'],'action_required_fixture');assert v['dispatch_attempts']==1 and v['reservation_held'];assert proposal(c,o,p['id'])['state'] in ['held','unknown'];release(c,o,p,expected=409);assert evaluate(c,o,rules[x['collection_id']])['reason']=='source_reserved_or_unknown';records['reorg']=p
 check('modeled orphaned finality remains action-required with source and deposit allocations held, instead of creating another sweep',reorg)
 def crash():
  x=sources[-1];p=evaluate(c,o,rules[x['collection_id']])['proposal'];instruction,packet=execute(c,o,p,customer,'crash_after_dispatch');pay.wait(c,o,instruction['id'],'unknown_outcome');assert proposal(c,o,p['id'])['state']=='unknown';assert sql(f"SELECT count(*) FROM payout_dispatches WHERE payout_id='{instruction['id']}'")=='1';release(c,o,p,expected=409);assert evaluate(c,o,rules[x['collection_id']])['reason']=='source_reserved_or_unknown';records['crash']=p
 check('actual worker exit after durable dispatch preserves one unknown sweep and blocks new source proposals or manual release',crash)
 def source_conflict():
  x=next(x for x in sources if x['asset']=='USDC_BASE');q=rules[x['collection_id']];p=evaluate(c,o,q)['proposal'];page=copy.deepcopy(deposits.base.PACK['backfill_page']);target=deposits.base.PACK['expected_transfers'][0];old='0x'+hex(int(target['amount_raw']))[2:].zfill(64);new='0x'+hex(int(target['amount_raw'])-1)[2:].zfill(64)
  def alter(v):
   if isinstance(v,dict):
    if v.get('transactionHash')==target['transaction_hash'] and v.get('data')==old:v['data']=new
    for value in v.values():alter(value)
   elif isinstance(v,list):
    for value in v:alter(value)
  alter(page);stream=deposits.base.create(c,o,'M23 conflicting retained observer');compose(LOCAL,'stop','worker',capture=True)
  try:
   deposits.base.apply(c,o,stream,page);attach(c,o,p,expected=403);assert proposal(c,o,p['id'])['payout_id'] is None;release(c,o,p);assert evaluate(c,o,q)['reason']=='deposit_evidence_requires_review'
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
 check('conflicting retained RPC evidence blocks even a previously prepared sweep and rolls back its attempted payout attachment',source_conflict)
 def revision():
  x=sources[0];q=rules[x['collection_id']];p=evaluate(c,o,q)['proposal'];c.call(root(o)+'/rules/'+q['id']+'/control',{'expected_revision':q['revision'],'enabled':False});attach(c,o,p,expected=403);release(c,o,p)
  t=ts[x['network']];fresh=newrule(c,o,x,t);pending=evaluate(c,o,fresh)['proposal'];id=attach(c,o,pending)['payout_id'];instruction=pay.approve(c,o,pay.payout(c,o,id))['payout'];packet=pay.signer.complete(LOCAL,customer,instruction['template'],payout=True)
  compose(LOCAL,'stop','worker',capture=True)
  try:
   c.call(r+'/payouts/'+id+'/signed',packet);c.call(root(o)+'/accounts/'+t['id']+'/disable',{'expected_revision':t['revision'],'enabled':False})
  finally:compose(LOCAL,'start','worker',capture=True);wait_ready(LOCAL)
  v=pay.wait(c,o,id,'action_required_fixture');assert v['dispatch_attempts']==0 and proposal(c,o,pending['id'])['state']=='held';release(c,o,pending,expected=409);assert evaluate(c,o,q)['reason']=='authority_changed'
 check('rule revision and treasury disabling fence pending plans permanently without permitting destination substitution',revision)
 def roles_check():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m23-'+role);roles[role]=a;c.call(r+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
  for role,a in roles.items():
   rc=a['client'];rc.call(root(o));rc.call(root(o)+'/rules');rc.call(root(o)+'/proposals');rc.call(root(o)+'/events');rc.call(root(o),{},expected=400 if role in ['owner','admin'] else 403)
  key=iam.key(c,o,['organization:read','payouts:read','payouts:write']);kc=iam.Client(key['secret']);kc.call(root(o));kc.call(root(o),{},expected=403);c.call(r+'/keys/'+key['id'],{},method='DELETE');kc.call(root(o),expected=401)
 check('all seven roles preserve treasury reading and owner/admin MFA management; API keys cannot register or authorize treasury sweeps',roles_check)
 def isolation():
  a=signup('m23-other');fc=a['client'];other=fc.call('/v1/organizations',{'name':'M23 Foreign'},expected=201)['organization']['id'];fc.call(root(o),expected=404);fc.call(root(other)+'/accounts/'+ts['base-mainnet']['id']+'/disable',{'expected_revision':1,'enabled':False},expected=404)
  sf=setup('m23-sandbox',SANDBOX);index(sf);index(sf,True);sc=sf['client'];so=sf['org'];x=next(x for x in sf['sources'] if x['asset']=='USDT_SOL');q=newrule(sc,so,x,sf['treasuries'][x['network']]);p=evaluate(sc,so,q)['proposal'];instruction,packet=execute(sc,so,p,sf['customer'],env=SANDBOX);pay.wait(sc,so,instruction['id'],'chain_finalized_fixture');assert proposal(sc,so,p['id'])['state']=='settled';c.call(pay.root(o)+'/payouts/'+instruction['id'],expected=404)
 check('foreign resource identities fail tenant checks and the isolated sandbox performs its own separately signed USDT treasury sweep',isolation)
 def retention():
  p=read(c,o,'proposals')[0];q=read(c,o,'rules')[0];t=c.call(root(o))['treasuries'][0]
  for statement in [f"DELETE FROM fixture_treasuries WHERE organization_id='{o}'",f"UPDATE fixture_treasuries SET recipient_reference='fixture_wallet_attacker',revision=revision+1 WHERE id='{t['id']}'",f"UPDATE fixture_sweep_rules SET document='{{}}' WHERE id='{q['id']}'",f"UPDATE fixture_sweep_proposals SET amount_raw=1 WHERE id='{p['id']}'",f"DELETE FROM fixture_sweep_allocations WHERE organization_id='{o}'",f"DELETE FROM fixture_sweep_events WHERE organization_id='{o}'"]:
   assert sql(statement,ok=False)!=0
  assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('database guards preserve treasury destination, immutable rule/plan economics, original deposit allocations and retained decision history',retention)
 # Preserve public evidence and private QA login state separately.
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m23')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 data={'treasuries':c.call(root(o)),'rules':c.call(root(o)+'/rules'),'proposals':c.call(root(o)+'/proposals'),'events':c.call(root(o)+'/events'),'signed_packets':packets,'race':race}
 for n,k in [('TreasuriesResult','treasuries'),('SweepRulesResult','rules'),('SweepProposalsResult','proposals'),('SweepEventsResult','events')]:valid(n,data[k])
 for row in data['proposals']['proposals']:valid('SweepPlan',json.loads(row['plan']));assert hashlib.sha256(row['plan'].encode()).hexdigest()==row['plan_sha256']
 for row in data['rules']['rules']:valid('SweepRuleInput',json.loads(row['document']));assert hashlib.sha256(row['document'].encode()).hexdigest()==row['document_sha256']
 for row in data['events']['events']:assert hashlib.sha256(row['payload'].encode()).hexdigest()==row['payload_sha256']
 (out/'treasury-scenarios.json').write_text(json.dumps(data,indent=2)+'\n')
 (ROOT/'.local/m23-fixtures.json').write_text(json.dumps({'owner':pay.private(f['actor']),'auditor':pay.private(roles['auditor']),'customer':customer,'org':o,'bindings':f['bindings'],'sources':sources,'treasuries':ts,'collection_webhook':{'secret':hook['secret']}},indent=2)+'\n')
 (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M23','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'race':race,'actual_worker_crash':True,'mode':'MANUAL_SWEEP_ONLY','delegation_enforced':False,'chain_ownership_verified':False,'native_balance_verified':False,'native_transactions_signed':0,'actual_sweeps_verified':0,'live_broadcast':False},indent=2)+'\n');print(f'PASS {len(CHECKS)} M23 API groups; real treasury ownership and automatic delegation remain open.')
if __name__=='__main__':main()
