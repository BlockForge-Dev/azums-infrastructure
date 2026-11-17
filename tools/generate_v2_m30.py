"""Generate the served reference and TypeScript wire types from the reviewed API snapshot."""
from pathlib import Path
import json,re,hashlib
R=Path(__file__).resolve().parents[1]
def obj(p,required=None):return {'type':'object','additionalProperties':False,'properties':p,'required':list(p) if required is None else required}
def ref(n):return {'$ref':'#/components/schemas/'+n}
def arr(s):return {'type':'array','items':s}
uuid={'type':'string','format':'uuid'};string={'type':'string'};integer={'type':'integer','minimum':0};false={'const':False}
def result(p):return obj({**p,'request_id':uuid})
def generate():
 c=json.loads((R/'docs/contracts/v2-m29.openapi.json').read_text(encoding='utf-8'));c['info']['title']='Azums V2 M30 local developer and support API';c['info']['version']='0.1.0-m30';C=c['components']['schemas']
 C['SupportRequest']=obj({'id':uuid,'subject_kind':{'enum':['wallet','order','payout','sweep','invoice','recovery']},'subject_id':uuid,'category':{'enum':['integration','unknown_status','billing_question','evidence_mismatch','other']},'description':string,'created_at_ms':integer,'state':{'enum':['OPEN','WAITING_CUSTOMER','CLOSED']},'revision':integer,'original_snapshot':string,'original_sha256':string,'source_snapshot_is_as_of':{'const':True},'financial_resolution':false})
 C['SupportCreate']=obj({k:C['SupportRequest']['properties'][k] for k in ['subject_kind','subject_id','category','description']})
 C['SupportEmpty']=obj({})
 C['SupportAction']=obj({'expected_revision':integer,'state':C['SupportRequest']['properties']['state'],'note':{'type':'string','minLength':1,'maxLength':240}})
 C['SupportGrantInput']=obj({'expected_revision':integer,'expires_in_seconds':{'type':'integer','minimum':1,'maximum':3600}})
 C['SupportRequestResult']=result({'support_request':ref('SupportRequest')});C['SupportCreatedResult']=result({'support_request':ref('SupportRequest'),'replayed':{'type':'boolean'}})
 C['SupportList']=result({'requests':arr(ref('SupportRequest')),'complete':{'const':True}})
 C['SupportGrantResult']=result({'grant_id':uuid,'package_sha256':string,'staff_access_enabled':false})
 C['SupportExport']=result({'document':string,'document_sha256':string,'staff_access_enabled':false})
 C['SupportCapabilities']=result({'tenant_owned_requests':{'const':True},'export_consent_max_seconds':{'const':3600},'staff_sessions_enabled':false,'impersonation_enabled':false,'email_delivery_enabled':false,'financial_actions_enabled':false,'subject_kinds':arr(C['SupportRequest']['properties']['subject_kind'])})
 C['SupportGrantList']=result({'grants':arr(obj({'id':uuid,'grantor_authorized':{'type':'boolean'},'expired':{'type':'boolean'},'revoked':{'type':'boolean'},'expires_at_ms':integer,'package_sha256':string})),'complete':{'const':True}})
 C['SupportEvents']=result({'events':arr(obj({'event_type':string,'actor_id':uuid,'request_id':uuid,'document':string,'document_sha256':string})),'complete':{'const':True}})
 C['DeveloperOverview']=result({'organization_id':uuid,'environment':{'enum':['local','sandbox']},'counts':obj({k:integer for k in ['wallets','orders','deposits','payouts','sweeps','invoices','unknown_payouts']}),'docs_url':{'const':'/developers'},'openapi_url':{'const':'/openapi.json'},'sdk_url':{'const':'/sdk/index.js'},'capability_status':{'const':'LOCAL_FIXTURE_ONLY'},'production_enabled':false,'independent_developer_study_complete':false})
 C['DeveloperTransaction']=result({'organization_id':uuid,'environment':{'enum':['local','sandbox']},'payout':obj({'id':uuid,'state':{'enum':['received_fixture','fee_required_fixture','awaiting_customer_approval','queued_fixture','dispatching_fixture','submitted_fixture','chain_confirmed_fixture','chain_finalized_fixture','unknown_outcome','expired_fixture','failed_confirmed_fixture','action_required_fixture']},'asset_id':{'enum':['USDC_SOL','USDT_SOL','USDC_BASE']},'amount_raw':{'type':'string','pattern':'^[1-9][0-9]*$'},'wallet_id':uuid,'dispatch_attempts':{'enum':[0,1]},'reservation_held':{'type':'boolean'}}),'native_costs':arr(ref('BillingCostDocument')),'treasury_proposal_ids':arr(uuid),'recovery_case_ids':arr(uuid),'cost_source':{'const':'M29_RETAINED_MODELED_COST_EVENTS'},'costs_may_await_reconciliation':{'const':True},'actual_native_cost_verified':false,'actual_treasury_movement_verified':false,'read_only':{'const':True},'complete':{'const':True}})
 new=[('developer/overview','get',None,'DeveloperOverview'),('developer/transactions/{id}','get',None,'DeveloperTransaction'),('support/capabilities','get',None,'SupportCapabilities'),('support/requests','get',None,'SupportList'),('support/requests','post','SupportCreate','SupportCreatedResult'),('support/requests/{id}','get',None,'SupportRequestResult'),('support/requests/{id}/events','get',None,'SupportEvents'),('support/requests/{id}/actions','post','SupportAction','SupportRequestResult'),('support/requests/{id}/grants','get',None,'SupportGrantList'),('support/requests/{id}/grants','post','SupportGrantInput','SupportGrantResult'),('support/requests/{id}/grants/{grant}/revoke','post','SupportEmpty',None),('support/requests/{id}/grants/{grant}/export','get',None,'SupportExport')]
 for suffix,method,body,res in new:
  path='/v1/organizations/{org}/'+suffix;human=method!='get' or suffix.endswith('/export');op={'operationId':method+'_'+re.sub('[^a-zA-Z0-9]+','_',path).strip('_'),'summary':suffix.replace('/',' / '),'description':'Local fixture support/developer metadata. No staff access, asset execution or production verification. '+('Authorized MFA human required; consent requires owner/admin.' if human else 'Tenant read permissions and current membership required.'),'security':[{'sessionCookie':[]},{'SandboxSession':[]}] + ([] if human else [{'sandboxKey':[]}]),'parameters':[{'name':n,'in':'path','required':True,'schema':uuid} for n in re.findall(r'{([^}]+)}',path)],'responses':{str(code):{'description':meaning} for code,meaning in [(400,'Invalid strict input'),(401,'Authentication required'),(403,'Role/scope/MFA/consent denied'),(404,'Missing or foreign object'),(409,'Revision or immutable identity conflict'),(429,'Unchanged actor quota'),(503,'Persistence unavailable')]}}
  if suffix=='support/requests' and method=='post':op['parameters'].append({'name':'Idempotency-Key','in':'header','required':True,'schema':{'type':'string','pattern':'^[A-Za-z0-9_-]{8,80}$'}})
  if body:op['requestBody']={'required':True,'content':{'application/json':{'schema':ref(body)}}}
  if res:op['responses']['201' if method=='post' and suffix in ['support/requests','support/requests/{id}/grants'] else '200']={'description':'Tenant-owned local metadata','content':{'application/json':{'schema':ref(res)}}}
  else:op['responses']['200']={'description':'Consent revoked','content':{'application/json':{'schema':result({'revoked':{'const':True}})}}}
  if suffix=='support/requests' and method=='post':op['responses']['200']=op['responses']['201']
  if suffix=='developer/overview':op['description']+=' Requires organization:read, payouts:read, wallets:read, orders:read, collections:read and billing:read; a partial key cannot observe another product count.'
  c['paths'].setdefault(path,{})[method]=op
 scopes=C['KeyCreate']['properties']['scopes'];scopes['items']['enum'].append('support:read');scopes['maxItems']=27
 # Correct inherited descriptions: human financial approval never becomes an API-key scope.
 for path,ops in c['paths'].items():
  for method,op in ops.items():
   if method!='get' and any(path.endswith(t) for t in ['/approve','/control','/grants','/revoke-challenge']):op['security']=[{'sessionCookie':[]},{'SandboxSession':[]}]
 out=R/'docs/contracts/v2-m30.openapi.json';out.write_text(json.dumps(c,indent=2)+'\n',encoding='utf-8');raw=out.read_bytes()
 def ts(s):
  if '$ref' in s:return 'Models['+json.dumps(s['$ref'].split('/')[-1])+']'
  if 'const' in s:return json.dumps(s['const'])
  if 'enum' in s:return '('+' | '.join(json.dumps(v) for v in s['enum'])+')'
  for comb,sep in [('allOf',' & '),('oneOf',' | '),('anyOf',' | ')]:
   if comb in s:return '('+sep.join(ts(x) for x in s[comb])+')'
  t=s.get('type')
  if isinstance(t,list):return '('+' | '.join(ts({**s,'type':v}) for v in t)+')'
  if t=='array':return 'ReadonlyArray<'+ts(s.get('items',{}))+'>'
  if t=='object' or 'properties' in s:
   props=s.get('properties',{});req=s.get('required',[]);parts=[json.dumps(k)+('' if k in req else '?')+': '+ts(v) for k,v in props.items()]
   if s.get('additionalProperties') is not False:parts.append('[key: string]: '+(ts(s['additionalProperties']) if isinstance(s.get('additionalProperties'),dict) else 'unknown'))
   return '{ '+'; '.join(parts)+' }'
  return {'string':'string','number':'number','integer':'number','boolean':'boolean','null':'null'}.get(t,'unknown')
 root=R/'sdk/typescript';(root/'src').mkdir(parents=True,exist_ok=True)
 types=['// GENERATED by tools/generate_v2_m30.py. Do not edit.','export interface Models {']+[json.dumps(n)+': '+ts(s)+';' for n,s in C.items()]+['}','export interface Operations {'];maps={}
 allow_posts={'/wallets','/deposit-destinations','/payment-orders','/payouts','/collections'}
 for path,ops in c['paths'].items():
  if not path.startswith('/v1/organizations/{org}/'):continue
  suffix=path.split('{org}',1)[1]
  for method,op in ops.items():
   if method!='get' and not(method=='post' and suffix in allow_posts):continue
   if not any('sandboxKey' in sec for sec in op.get('security',[])):continue
   name=op['operationId'];params=[p for p in op.get('parameters',[]) if p['in']=='path' and p['name']!='org'];idem=any(p['in']=='header' and p['name']=='Idempotency-Key' and p.get('required') for p in op.get('parameters',[]));body=op.get('requestBody',{}).get('content',{}).get('application/json',{}).get('schema');responses=[v['content']['application/json']['schema'] for k,v in op['responses'].items() if k.startswith('2') and 'application/json' in v.get('content',{})]
   fields=['params'+('' if params else '?')+': { '+'; '.join(json.dumps(p['name'])+': string' for p in params)+' }']
   if body:fields.append('body: '+ts(body))
   if idem:fields.append('idempotencyKey: string')
   types.append(json.dumps(name)+': { input: { '+'; '.join(fields)+' }; output: '+(' | '.join(ts(v) for v in responses) if responses else 'unknown')+' };')
   maps[name]={'method':method.upper(),'path':path,'idempotency':idem,'hasBody':body is not None}
 types+=['}','export type OperationName = keyof Operations;'];(root/'src/generated.ts').write_text('\n'.join(types)+'\n',encoding='utf-8');(root/'src/operations.ts').write_text('// GENERATED.\nexport const operations = '+json.dumps(maps,indent=2)+' as const;\n',encoding='utf-8')
 print(f'Generated M30 contract: {len(c["paths"])} paths / {sum(len(v) for v in c["paths"].values())} operations; {len(maps)} scoped SDK operations; SHA256 {hashlib.sha256(raw).hexdigest()}')
if __name__=='__main__':generate()
