"""Exact fixed-renewal wire contract implemented in identity/subscriptions.rs."""
def paths():
    string={'type':'string'}; boolean={'type':'boolean'}; uuid={'type':'string','format':'uuid'}
    def obj(properties,optional=()):return {'type':'object','properties':properties,'required':[k for k in properties if k not in optional],'additionalProperties':False}
    def arr(schema):return {'type':'array','items':schema}
    def nullable(schema):return {'anyOf':[schema,{'type':'null'}]}
    minor={'type':'string','pattern':'^[1-9][0-9]*$'}
    currency={'enum':['USD','NGN','GHS','ZAR','KES','XOF']}
    env={'enum':['staging','production']}
    plan=obj({'id':string,'name':string,'currency':currency,'amount_minor':minor,'interval':{'enum':['monthly','annually']},'renewal':{'const':'automatic'},'provider_plan_code':string,'features':arr(string)})
    plan['properties']['provisioned_wallet_limit']={'type':'integer','minimum':1,'maximum':2147483647,'description':'Approved logical wallet capacity, separate from metered monthly active wallets'}
    reference=nullable(obj({'currency':currency,'rate_numerator':minor,'rate_denominator':minor,'source_epoch':{'type':'integer'}}))
    terms=obj({'terms_version':{'const':'fixed-renewal-v1'},'disclosure':string,'catalog_version':string,'plan':plan,'catalog_currency':{'const':'USD'},'catalog_amount_minor':minor,'settlement_reference':reference,'renewal':{'const':'automatic_fixed_fee'},'variable_collection_authorized':{'const':False},'grace_days':{'const':7},'preserve_paid_term_on_cancel':{'const':True},'environment':{'const':'staging'}})
    offer=obj({'id':uuid,'environment':{'const':'staging'},'plan':plan,'terms':terms,'terms_sha256':string,'created_epoch':{'type':'integer'},'expires_epoch':{'type':'integer'},'unexpired':boolean,'quote_kind':{'const':'fixed_subscription_offer'},'live_collections_enabled':{'const':False}})
    offers={'oneOf':[obj({'configured':{'const':True},'environment':env,'plans':arr(plan),'catalog_version':string,'terms_version':string,'disclosure':string,'live_collections_enabled':{'const':False}}),obj({'configured':{'const':False},'environment':env,'plans':arr(plan),'reason':string,'live_collections_enabled':{'const':False}})]}
    status=obj({'environment':env,'subscriptions':arr(obj({'id':uuid,'checkout_id':uuid,'plan':plan,'created_at':string,'provider_status':nullable(string),'paid_until':nullable(string),'cancellation_state':nullable({'enum':['dispatching','unknown','confirmed']}),'grace_until':nullable(string)})),'invoices':arr(obj({'id':uuid,'subscription_id':uuid,'provider_invoice_code':string,'period_start':string,'period_end':string,'amount_minor':minor,'currency':currency,'outcome':{'enum':['pending','failed','paid','reversed']},'receipt_id':nullable(uuid),'observed_at':string})),'dispatches':arr(obj({'checkout_id':uuid,'state':{'enum':['dispatching','unknown','connected','rejected','cancelled_before_dispatch','cancelled_unaccepted']},'dispatch_at':string})),'live_collections_enabled':{'const':False},'variable_collection_authorized':{'const':False}})
    result={}
    def route(suffix,method,response,request=None,idem=False):
        path='/v1/organizations/{org}/billing/'+suffix
        params=[{'in':'path','name':'org','required':True,'schema':uuid}]
        if '{id}' in suffix:params.append({'in':'path','name':'id','required':True,'schema':uuid})
        if idem:params.append({'in':'header','name':'Idempotency-Key','required':True,'schema':{'type':'string','pattern':'^[A-Za-z0-9_-]{8,80}$'}})
        op={'operationId':method+'_'+path.strip('/').replace('/','_').replace('{','').replace('}',''),'summary':'Fixed-fee staging subscription '+suffix,'security':[{'BrowserSession':[]}],'x-permissions':['organization:read','billing:read']+(['billing:write','human_mfa']if method=='post'else []),'parameters':params,'responses':{'200':{'description':'Authoritative existing Rust backend state','content':{'application/json':{'schema':response}}},'401':{'description':'Session required'},'403':{'description':'Tenant, permission or MFA rejected'},'404':{'description':'No record in this tenant'},'409':{'description':'Original terms, identity, expiry or provider mismatch'},'503':{'description':'Provider unavailable; no substituted outcome'}}}
        if request is not None:op['requestBody']={'required':True,'content':{'application/json':{'schema':request}}}
        result[path]={method:op}
    route('subscription-offers','get',offers)
    route('subscription-quotes','post',offer,obj({'plan_id':string,'catalog_version':string,'currency':currency}),True)
    route('subscription-quotes/{id}','get',offer)
    route('subscriptions','get',status)
    route('subscriptions/{id}/cancel','post',status,obj({}),True)
    route('subscriptions/{id}/reconcile','post',status,obj({}))
    return result
