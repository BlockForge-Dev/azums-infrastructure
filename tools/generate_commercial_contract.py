"""Export the real-service wire contract; historical M30 contracts stay intact."""
from pathlib import Path
import json
from provider_frontend_contract import paths as provider_paths
from staff_frontend_contract import paths as staff_paths
from integrations_frontend_contract import paths as integration_paths
from website_frontend_contract import paths as website_paths
from identity_frontend_contract import paths as identity_paths
from workflows_frontend_contract import paths as workflow_paths
from native_financial_contract import paths as native_paths
from wallet_provisioning_contract import paths as wallet_provisioning_paths
ROOT = Path(__file__).resolve().parents[1]

def generate():
    old = json.loads((ROOT/'docs/contracts/v2-m30.openapi.json').read_text())
    identity = {'/v1/organizations','/v1/invitations/accept'}
    suffixes = {'','/members','/members/{member}','/invitations','/keys','/keys/{key}','/keys/{key}/rotate','/audit'}
    paths = {p:v for p,v in old['paths'].items() if p in identity or p.startswith('/v1/auth/') or any(p=='/v1/organizations/{org}'+s for s in suffixes)}
    def obj(properties, required=None):return {'type':'object','properties':properties,'required':list(properties) if required is None else required}
    def array(item):return {'type':'array','items':item}
    string={'type':'string'}
    uuid={'type':'string','format':'uuid'}
    minor={'type':'string','pattern':'^[1-9][0-9]*$','description':'Exact positive unsigned 64-bit minor units; never JSON floating point'}
    plan=obj({'id':string,'name':string,'currency':{'type':'string','enum':['NGN','USD','GHS','ZAR','KES','XOF']},'amount_minor':minor,'interval':{'type':'string','enum':['monthly','annually']},'renewal':{'enum':['manual','automatic']},'features':array({'type':'string','enum':['api_keys','team_management']})})
    plan['properties']['provider_plan_code']=string
    plan['properties']['provisioned_wallet_limit']={'type':'integer','minimum':1,'maximum':2147483647,'description':'Approved logical wallet capacity, separate from metered monthly active wallets'}
    checkout=obj({'id':uuid,'plan':plan,'amount_minor':minor,'currency':string,'state':{'enum':['initializing','ready','initialization_unknown','pending','paid','failed','reversed']},'reference':string,'authorization_url':{'type':['string','null'],'format':'uri'},'created_at':string})
    schemas={
        'plans':obj({'configured':{'type':'boolean'},'catalog_version':string,'plans':array(plan),'environment':{'enum':['staging','production']},'reason':string},['configured','plans','environment']),
        'status':obj({'environment':{'enum':['staging','production']},'grants':array(obj({'id':uuid,'plan':plan,'valid_from':string,'valid_until':string}))}),
        'checkout':checkout,'checkouts':obj({'checkouts':array(checkout)}),
        'receipts':obj({'receipts':array(obj({'id':uuid,'checkout_id':uuid,'provider_transaction_id':string,'provider_reference':string,'amount_minor':minor,'currency':string,'fees_minor':{'type':['string','null']},'verified_at':string,'reversed':{'type':'boolean'}}))}),
    }
    for suffix,method,output in [('plans','get','plans'),('status','get','status'),('checkout','post','checkout'),('checkouts','get','checkouts'),('checkouts/{id}','get','checkout'),('checkouts/{id}/verify','post','checkout'),('receipts','get','receipts')]:
        p='/v1/organizations/{org}/billing/'+suffix
        op={'operationId':method+'_'+p.strip('/').replace('/','_').replace('{','').replace('}',''),'summary':'Real Azums commercial '+suffix,'security':[{'BrowserSession':[]}], 'x-permissions':['organization:read','billing:read']+(['billing:write','human_mfa'] if method=='post' else []),'parameters':[{'in':'path','name':'org','required':True,'schema':uuid}],'responses':{'200':{'description':'Authoritative server response','content':{'application/json':{'schema':schemas[output]}}},'401':{'description':'Authentication required'},'403':{'description':'Tenant, MFA or permission denied'},'409':{'description':'Original request or provider evidence conflict'},'503':{'description':'Genuine provider not configured or outcome unresolved'}}}
        if '{id}' in suffix:op['parameters'].append({'in':'path','name':'id','required':True,'schema':uuid})
        if method=='post':
            request=obj({'plan_id':string,'catalog_version':string}) if suffix=='checkout' else obj({})
            request['additionalProperties']=False
            op['requestBody']={'required':True,'content':{'application/json':{'schema':request}}}
            if suffix=='checkout':op['parameters'].append({'in':'header','name':'Idempotency-Key','required':True,'schema':{'type':'string','pattern':'^[A-Za-z0-9_-]{8,80}$'}})
        paths[p]={method:op}
    proposal=json.loads((ROOT/'crates/identity/config/pricing-proposed-v1.json').read_text())
    cents={'type':['string','null'],'pattern':'^(0|[1-9][0-9]*)$','description':'Exact USD minor units; null means custom or not applicable. Never floating point.'}
    allowance={'type':['integer','null'],'minimum':0,'description':'Monthly allowance. Null is unspecified/custom, never unlimited paid usage.'}
    proposed_plan=obj({'id':string,'name':string,'monthly_minor':cents,'annual_minor':cents,'monthly_completed_operations':allowance,'monthly_active_wallets':allowance,'team_seats':allowance,'testnet_only':{'type':'boolean'},'operation_overage_minor':cents,'active_wallet_overage_minor':cents,'cctp_surcharge_minor':cents})
    proposed_plan['additionalProperties']=False
    proposed_schema=obj({'version':{'const':proposal['version']},'status':{'const':'proposed'},'currency':{'const':'USD'},'minor_units':{'const':2},'production_purchases_enabled':{'const':False},'founder_approved':{'const':False},'cost_validated':{'const':False},'provider_approved':{'const':False},'plans':array(proposed_plan),'terms':{'type':'object','required':['failed_renewal_grace_days'],'properties':{'failed_renewal_grace_days':{'const':7}}}})
    proposed_schema['additionalProperties']=False
    paths['/v1/pricing']={'get':{'operationId':'get_v1_pricing','summary':'Read the proposed Rust-owned USD pricing catalog; does not authorize purchases','security':[],'responses':{'200':{'description':'Versioned founder proposal. Production purchases disabled.','content':{'application/json':{'schema':proposed_schema}}},'503':{'description':'Catalog unavailable; no substituted pricing'}}}}
    paths['/v1/billing/paystack/webhook']={'post':{'operationId':'post_v1_billing_paystack_webhook','summary':'Provider only: authenticate exact raw bytes, persist inbox, then reconcile','security':[],'x-authentication':'Paystack timestamped HMAC-SHA512 signing secret; legacy only without configured modern secret','responses':{'200':{'description':'Durably accepted'},'401':{'description':'Invalid signature'},'503':{'description':'Not accepted; provider should retry'}}}}
    paths.update(provider_paths())
    paths.update(staff_paths())
    paths.update(integration_paths())
    paths.update(website_paths())
    paths.update(identity_paths())
    paths.update(workflow_paths())
    paths.update(native_paths())
    paths.update(wallet_provisioning_paths())
    result={'openapi':'3.1.0','info':{'title':'Azums real service: identity, customer-controlled testnet wallets and commercial payments','version':'1.12.0','description':'Wallet enrollment and genuine observations require staging feature/provider configuration. Reference FX quotes do not authorize checkout. Membership purchases never authorize custody or signing. Staging test recurring checkout requires explicit consent and provider reconciliation; production collections remain disabled.'},'servers':[{'url':'https://app.getazums.com'},{'url':'https://staging.getazums.com'}],'paths':paths,'components':old['components']}
    # Identity endpoint shapes remain unchanged; environment is now deployment-specific.
    def update(value):
        if isinstance(value,dict):
            if value.get('const')=='sandbox':value.pop('const');value['enum']=['sandbox','staging','production']
            for v in value.values():update(v)
        elif isinstance(value,list):
            for v in value:update(v)
    update(result)
    # Do not publish unreachable historical financial fixture schemas as live APIs.
    seen=set()
    def references(value):
        if isinstance(value,dict):
            ref=value.get('$ref')
            if ref and ref.startswith('#/components/') and ref not in seen:
                seen.add(ref)
                _,_,kind,key=ref.split('/')
                references(old['components'][kind][key])
            for v in value.values():references(v)
        elif isinstance(value,list):
            for v in value:references(v)
    references(paths)
    components={}
    for ref in sorted(seen):
        _,_,kind,key=ref.split('/')
        components.setdefault(kind,{})[key]=old['components'][kind][key]
    components['securitySchemes']={'BrowserSession':{'type':'apiKey','in':'cookie','name':'__Host-azums_session','description':'Production host-only secure HttpOnly session. Staging uses __Host-azums_staging_session. Email verification, MFA, exact Origin and X-Azums-CSRF: 1 required for browser mutations.'},'BearerAuth':{'type':'http','scheme':'bearer','description':'Environment-scoped API key; active membership and paid API access required. Keys cannot purchase plans.'}}
    components['securitySchemes']['StaffSession']={'type':'apiKey','in':'cookie','name':'__Host-azums_staging_staff','description':'Staging-only staff audience, active host-operator grant, password and fresh MFA; 30 minute expiry. Customer cookies and API keys cannot authorize staff routes.'}
    result['components']=components
    for value in paths.values():
        for op in value.values():
            if isinstance(op,dict):
                for response in op.get('responses',{}).values():
                    if response.get('description')=='Successful sandbox operation':response['description']='Successful authorized operation'
    return json.dumps(result,indent=2)+'\n'

if __name__=='__main__':
    import sys
    output=ROOT/'docs/contracts/real-service.openapi.json'
    if '--check' in sys.argv:
        assert output.read_text()==generate(),'Real service contract needs regeneration'
    else:output.write_text(generate(),encoding='utf-8',newline='\n')
