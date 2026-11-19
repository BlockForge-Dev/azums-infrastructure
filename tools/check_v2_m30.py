"""M30 actual tenant DX/support wires and three scripted SDK journeys, not a human usability study."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import hashlib,json,os,subprocess,time,uuid,urllib.request
import check_v2_m29 as billing
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from dev_stack import wait_ready
outcomes=billing.outcomes;pay=billing.pay;checkout=billing.checkout;sweep=billing.sweep;recovery=billing.recovery;cctp=billing.cctp;risk=billing.risk;receipts=billing.receipts
R=Path(__file__).resolve().parents[1];CHECKS=[];SAMPLES={'wires':[],'journeys':[]};SPEC=json.loads((R/'docs/contracts/v2-m30.openapi.json').read_text(encoding='utf-8'));FIXTURES={}
def check(name,fn):fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def root(o):return pay.root(o)
def api(f,path,body=None,expected=200,method=None,headers=None):
 v=f['client'].call(root(f['org'])+path,body,expected=expected,method=method,headers=headers)
 if expected<300:SAMPLES['wires'].append({'path':root(f['org'])+path,'method':(method or ('GET' if body is None else 'POST')).lower(),'response':v,'request':body,'status':expected})
 return v
def sdk(f,path,method='get',body=None,params=None,key=None,expected=0):
 full='/v1/organizations/{org}'+path;op=SPEC['paths'][full][method]['operationId'];args={}
 if params:args['params']=params
 if body is not None:args['body']=body
 if key:args['idempotencyKey']=key
 p=subprocess.run(['node','tools/m30_sdk_call.mjs'],input=json.dumps({'client':{'baseUrl':f['client'].base,'organizationId':f['org'],'apiKey':f['key']},'operation':op,'input':args}).encode(),capture_output=True)
 assert p.returncode==expected,'SDK actual API call failed; private details omitted'
 v=json.loads(p.stdout)
 if not expected:SAMPLES['wires'].append({'path':full.format(org=f['org'],**(params or {})),'method':method,'response':v,'request':body,'status':None})
 return v
def support(f,kind,id,description='Investigate retained source status',key=None,expected=201):return api(f,'/support/requests',{'subject_kind':kind,'subject_id':id,'category':'unknown_status','description':description},expected=expected,headers={'Idempotency-Key':key or 'support_'+uuid.uuid4().hex})
def request(f,id):return api(f,'/support/requests/'+id)['support_request']
def grant(f,t,seconds=300,expected=201):return api(f,'/support/requests/'+t['id']+'/grants',{'expected_revision':t['revision'],'expires_in_seconds':seconds},expected=expected)
def export(f,id,g,expected=200):return api(f,'/support/requests/'+id+'/grants/'+g+'/export',expected=expected)
def setup(label,env=LOCAL):return outcomes.setup(label,env)
def main():
 wait_ready(LOCAL)
 def public():
  base='http://127.0.0.1:'+LOCAL['AZUMS_API_PORT'];opener=urllib.request.build_opener(urllib.request.ProxyHandler({}));captures={}
  for path,file in [('/site','tests/fixtures/legacy-web/website/index.html'),('/developers','tests/fixtures/legacy-web/developer/index.html'),('/openapi.json','docs/contracts/v2-m30.openapi.json'),('/sdk/index.js','sdk/typescript/dist/index.js'),('/sdk/azums-sdk.zip','sdk/typescript/azums-sdk.zip')]:
   with opener.open(base+path) as r:data=r.read();assert r.status==200 and r.headers.get('x-request-id');assert data==(R/file).read_bytes();captures[path]=hashlib.sha256(data).hexdigest()
  SAMPLES['served_public_sha256']=captures
 check('public capability/docs/SDK bytes match the checkout, require no credential and expose no live activation',public)
 f=setup('m30-owner');c=f['client'];o=f['org'];FIXTURES['owner']=pay.private(f['actor']);FIXTURES['org']=o
 scopes=['organization:read','wallets:read','wallets:write','destinations:read','destinations:write','orders:read','orders:write','collections:read','collections:write','payouts:read','payouts:write','billing:read','support:read'];f['key']=c.call(root(o)+'/keys',{'name':'M30 server SDK','scopes':scopes,'environment':'sandbox','expires_in_seconds':3600},expected=201)['secret'];iam.SECRETS.append(f['key']);sources=[];payouts=[]
 for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']:
  def journey(asset=asset):
   started=time.monotonic();network='base-mainnet' if asset=='USDC_BASE' else 'solana-mainnet';binding=f['bindings'][network]['binding_id'];wbody={'customer_reference':'sdk_'+uuid.uuid4().hex[:12],'network_id':network,'binding_id':binding};k='wallet_'+uuid.uuid4().hex;queued=sdk(f,'/wallets','post',wbody,key=k);again=sdk(f,'/wallets','post',wbody,key=k);assert queued['wallet_id']==again['wallet_id'];w=queued['wallet_id'];pay.wallets.wait(c,o,w)
   dest=sdk(f,'/deposit-destinations','post',{'wallet_id':w,'asset_id':asset,'asset_version':f['assets'][asset]['version'],'model':'fixture_wallet_asset'},key='destination_'+uuid.uuid4().hex)['destination_id'];kind='base_fixture' if asset=='USDC_BASE' else 'solana_fixture';label='sdk_'+uuid.uuid4().hex[:10];account='0x'+hashlib.sha256(label.encode()).hexdigest()[:40] if asset=='USDC_BASE' else checkout.public_id(label);pack=checkout.base.PACK if asset=='USDC_BASE' else checkout.sol.PACK
   stream=c.call(root(o)+('/base-indexer' if asset=='USDC_BASE' else '/solana-indexer')+'/streams',{'name':'M30 SDK observations','anchor_hash':pack['anchor_hash'],('anchor_block' if asset=='USDC_BASE' else 'anchor_slot'):100,('watch_addresses' if asset=='USDC_BASE' else 'watch_token_accounts'):[account]},expected=201)['stream_id']
   col=sdk(f,'/collections','post',{'destination_id':dest,'source_kind':kind,'stream_id':stream,'observed_account':account},key='collection_'+uuid.uuid4().hex)['collection_id'];case={'label':label,'asset':asset,'raw':'1000001','kind':kind,'account':account,'stream':stream,'collection_id':col,'destination_id':dest,'token_identifier':f['assets'][asset]['token_identifier'],'wallet_id':w,'network':network};order=sdk(f,'/payment-orders','post',{'collection_id':col,'merchant_reference':'sdk_order_'+uuid.uuid4().hex,'amount':'1.000001','title':'M30 scripted SDK order','expires_in_seconds':3600},key='order_'+uuid.uuid4().hex)['order'];checkout.feed(c,o,case);order=checkout.await_order(c,o,order['id'],'paid_fixture')
   sdk(f,'/collections/movements');body={'wallet_id':w,'merchant_reference':'sdk_payout_'+uuid.uuid4().hex,'asset_id':asset,'asset_version':f['assets'][asset]['version'],'recipient_reference':'fixture_wallet_vendor','amount_raw':'500001','max_fee_raw':'100000000000000','scenario':'success'};p=sdk(f,'/payouts','post',body,key='payout_'+uuid.uuid4().hex)['payout'];p=pay.approve(c,o,p)['payout'];pay.signed(c,o,p,f['customer'],f['env']);p=pay.wait(c,o,p['id'],'chain_finalized_fixture');view=sdk(f,'/developer/transactions/{id}',params={'id':p['id']});assert view['payout']['amount_raw']=='500001' and view['payout']['dispatch_attempts']==1 and not view['actual_native_cost_verified'];sources.append(case);payouts.append(p)
   SAMPLES['journeys'].append({'asset_id':asset,'wallet_id':w,'destination_id':dest,'collection_id':col,'order':order,'payout':view,'elapsed_seconds':round(time.monotonic()-started,3),'runner':'AUTOMATED_SCRIPT_NOT_INDEPENDENT_DEVELOPER','approval_and_fixture_injection':'SEPARATE_OPERATOR_AND_CUSTOMER_HELPERS','actual_payment_verified':False})
  check(asset+' SDK provisions, assigns, orders, receives and inspects an independently customer-approved fixture payout',journey)
 def invoices():
  billing.reconcile(f);t=billing.close(f)['invoice'];SAMPLES['invoice']=sdk(f,'/billing/invoices/{invoice}',params={'invoice':t['id']});assert SAMPLES['invoice']['invoice']['document']==t['document'];sdk(f,'/billing/exports');assert not sdk(f,'/developer/overview')['independent_developer_study_complete']
 check('SDK reads an immutable infrastructure invoice and complete exports; scripted timings cannot become independent usability evidence',invoices)
 def treasury():
  source=sources[0];t=c.call(sweep.root(o),{'wallet_id':f['wallets']['solana-mainnet']},expected=201)['treasury'];proof=sweep.treasury_proof(LOCAL,f['customer'],t['challenge']);t=c.call(sweep.root(o)+'/accounts/'+t['id']+'/confirm',{'expected_revision':0,**proof})['treasury'];r=sweep.newrule(c,o,source,t);decision=sweep.evaluate(c,o,r);proposal=decision['proposal'] or next((v for v in sweep.read(c,o,'proposals') if v['rule_id']==r['id'] and v['state']=='held'),None);assert proposal,decision['reason'];instruction,_=sweep.execute(c,o,proposal,f['customer']);pay.wait(c,o,instruction['id'],'chain_finalized_fixture');view=api(f,'/developer/transactions/'+instruction['id']);assert proposal['id'] in view['treasury_proposal_ids'];SAMPLES['treasury']=view
 check('finance can trace a reviewed sweep through its original payout and treasury proposal without granting new execution authority',treasury)
 def costs():
  sf=setup('m30-cost');sc=sf['client'];so=sf['org'];s=billing.sponsor;s.financial.control(sc,so);s.financial.policy(sc,so,[sf['wallets']['solana-mainnet']]);s.policy(sc,so);s.control(sc,so);p=pay.create(sc,so,sf['wallets']['solana-mainnet'])['payout'];s.request(sc,so,p);p=pay.approve(sc,so,p)['payout'];pay.signed(sc,so,p,sf['customer'],sf['env']);pay.wait(sc,so,p['id'],'chain_finalized_fixture');checkout.until(lambda:s.reservation(sc,so,p)['state']=='spent_fixture');billing.reconcile(sf);v=api(sf,'/developer/transactions/'+p['id']);assert len(v['native_costs'])==1 and v['native_costs'][0]['unit']=='lamports' and v['native_costs'][0]['modeled_cost_raw']=='5000' and not v['actual_native_cost_verified'];SAMPLES['cost_transaction']=v
 check('finance finds the exact retained sponsor fee on its original transaction without inventing actual spend or converting units',costs)
 p=payouts[0];records={}
 def cases():
  k='support_'+uuid.uuid4().hex;t=support(f,'payout',p['id'],key=k)['support_request'];assert support(f,'payout',p['id'],key=k,expected=200)['support_request']['id']==t['id'];support(f,'payout',p['id'],'Changed request',key=k,expected=409);assert hashlib.sha256(t['original_snapshot'].encode()).hexdigest()==t['original_sha256'];records['case']=t;support(f,'payout',p['id'],'Bearer forbidden-credential',expected=400);support(f,'payout',str(uuid.uuid4()),expected=404)
 check('support admission is tenant-bound and idempotent, retains a minimal original snapshot and rejects common credential input',cases)
 def consent():
  t=records['case'];g=grant(f,t);data=export(f,t['id'],g['grant_id']);assert hashlib.sha256(data['document'].encode()).hexdigest()==data['document_sha256']==g['package_sha256'];doc=json.loads(data['document']);assert not doc['staff_access_enabled'] and not doc['financial_authority'];assert 'signed_envelope' not in data['document'] and f['key'] not in data['document'];api(f,'/support/requests/'+t['id']+'/grants/'+g['grant_id']+'/revoke',{});export(f,t['id'],g['grant_id'],403);records['export']=data
 check('case-specific consent exports exact immutable bytes without credentials or financial authority; revocation immediately blocks downloads',consent)
 def expiry():
  t=request(f,records['case']['id']);g=grant(f,t,1);time.sleep(1.2);export(f,t['id'],g['grant_id'],403);grant(f,request(f,t['id']),3601,400)
 check('actual consent expiry and the one-hour upper bound are enforced by the server',expiry)
 def roles():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   a=signup('m30-'+role);c.call(root(o)+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});rf={**f,'client':pay.pace(a['client'])};t=request(rf,records['case']['id']);grant(rf,t,expected=201 if role=='admin' else 403);support(rf,'payout',p['id'],expected=201 if role in ['admin','developer','operator','finance'] else 403);FIXTURES[role]=pay.private(a)
  keyclient=iam.Client(key=f['key'],base=c.base);rf={**f,'client':keyclient};request(rf,records['case']['id']);support(rf,'payout',p['id'],expected=403)
  minimal=c.call(root(o)+'/keys',{'name':'M30 restricted payout reader','scopes':['organization:read','payouts:read'],'environment':'sandbox','expires_in_seconds':3600},expected=201)['secret'];iam.SECRETS.append(minimal);mc=iam.Client(key=minimal,base=c.base);mc.call(root(o)+'/developer/overview',expected=403);mc.call(root(o)+'/developer/transactions/'+p['id']);SAMPLES['restricted_overview']={'scopes':['organization:read','payouts:read'],'overview_status':403,'single_payout_status':200,'no_other_product_counts_returned':True}
 check('all seven roles retain scoped reads; partial keys cannot infer cross-product counts, while writes and consent require their MFA roles',roles)
 def grantor_revoked():
  admin=FIXTURES['admin'];a=iam.Client(base=c.base);a.call('/v1/auth/login',{'email':admin['email'],'password':admin['password']});a.call('/v1/auth/mfa/verify',{'recovery_code':admin['recovery'].pop()});rf={**f,'client':a};t=request(f,records['case']['id']);g=grant(rf,t);sql(f"UPDATE iam_memberships SET active=false WHERE organization_id='{o}' AND user_id='{admin['user_id']}'");export(f,t['id'],g['grant_id'],403)
 check('a grant cannot outlive its owner/admin grantor current membership authority',grantor_revoked)
 def closure():
  t=request(f,records['case']['id']);before=pay.payout(c,o,p['id']);api(f,'/support/requests/'+t['id']+'/actions',{'expected_revision':t['revision'],'state':'WAITING_CUSTOMER','note':'Awaiting tenant clarification'});api(f,'/support/requests/'+t['id']+'/actions',{'expected_revision':t['revision'],'state':'CLOSED','note':'Stale'},expected=409);t=request(f,t['id']);api(f,'/support/requests/'+t['id']+'/actions',{'expected_revision':t['revision'],'state':'CLOSED','note':'Administrative explanation recorded'});assert request(f,t['id'])['original_snapshot']==t['original_snapshot'];after=pay.payout(c,o,p['id']);assert before==after;grant(f,request(f,t['id']),expected=409)
 check('revision-fenced case closure preserves original source bytes and cannot change payout, reservation or payment truth',closure)
 def isolated():
  foreign=signup('m30-foreign');fc=foreign['client'];fo=fc.call('/v1/organizations',{'name':'M30 Foreign'},expected=201)['organization']['id'];fc.call(root(o)+'/support/requests/'+records['case']['id'],expected=404);fc.call(root(fo)+'/developer/transactions/'+p['id'],expected=404);fc.call(root(fo)+'/support/requests',{'subject_kind':'payout','subject_id':p['id'],'category':'other','description':'Foreign source'},headers={'Idempotency-Key':'foreign_support_001'},expected=404)
 check('foreign requests, transaction lookup and support source attachment cannot cross tenant boundaries',isolated)
 def retention():
  for table in ['support_requests','support_grants','support_events']:assert sql(f"DELETE FROM {table} WHERE organization_id='{o}'",ok=False)!=0
  assert sql(f"UPDATE support_requests SET original_snapshot='rewritten',revision=revision+1 WHERE organization_id='{o}' AND state<>'CLOSED'",ok=False)!=0;assert sql(f"UPDATE support_grants SET expires_at=expires_at+interval '1 second' WHERE organization_id='{o}' AND revoked_at IS NULL",ok=False)!=0
 check('database guards prevent original support evidence rewrites, consent extension and deletion',retention)
 def adapters():
  rc=recovery.create(f,'payout',p['id']);subjects={'wallet':SAMPLES['journeys'][0]['wallet_id'],'order':SAMPLES['journeys'][0]['order']['id'],'sweep':SAMPLES['treasury']['treasury_proposal_ids'][0],'invoice':SAMPLES['invoice']['invoice']['id'],'recovery':rc['id']}
  for kind,id in subjects.items():
   t=support(f,kind,id)['support_request'];assert json.loads(t['original_snapshot'])['id']==id and t['subject_kind']==kind
 check('all six documented support subject adapters retain only the tenant-bound minimal source snapshot',adapters)
 if not os.environ.get('AZUMS_M30_NATIVE_PROBE'):
  wait_ready(SANDBOX);other=setup('m30-sandbox',SANDBOX);st=support(other,'wallet',other['wallets']['solana-mainnet'])['support_request'];sg=grant(other,st);se=export(other,st['id'],sg['grant_id']);assert json.loads(se['document'])['environment']=='sandbox';other['client'].call(root(o)+'/support/requests/'+records['case']['id'],expected=404);assert api(other,'/developer/overview')['environment']=='sandbox';check('physical sandbox cannot read local support evidence',lambda:None)
 FIXTURES['payout_id']=p['id'];FIXTURES['case_id']=records['case']['id'];SAMPLES['support_export']=records['export'];out=Path(os.environ.get('AZUMS_EVIDENCE_DIRECTORY',str(R/'evidence/v2/m30')));out.mkdir(parents=True,exist_ok=True);(out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M30','checks':CHECKS,'independent_developers':0,'scripted_asset_journeys':3,'full_m30_done':False,'hosted':False,'checked_at_utc':datetime.now(timezone.utc).isoformat()},indent=2)+'\n');(out/'developer-scenarios.json').write_text(json.dumps(SAMPLES,indent=2)+'\n');(R/'.local/m30-fixtures.json').write_text(json.dumps(FIXTURES,indent=2)+'\n');print('PASS M30 actual developer/support wires and three scripted SDK journeys.',flush=True)
def entry():
 try:main()
 finally:(R/'.local'/('m30-'+uuid.uuid4().hex+'-secret-values.json')).write_text(json.dumps({'secret':iam.SECRETS})+'\n')
if __name__=='__main__':entry()
