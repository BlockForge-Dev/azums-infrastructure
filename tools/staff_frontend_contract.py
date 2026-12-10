"""Existing-IAM staff authentication: staging-only, explicitly granted read access."""
def paths():
    def obj(p):return {'type':'object','properties':p,'required':list(p),'additionalProperties':False}
    string={'type':'string'};boolean={'type':'boolean'};integer={'type':'integer','minimum':0}
    session=obj({'staff_id':{'type':'string','format':'uuid'},'email':string,'name':string,'role':{'enum':['read_only_admin','organization_reviewer']},'permissions':{'type':'array','items':{'enum':['internal.overview.read','internal.platform.read','internal.organizations.restrict']}},'mfa_verified':{'const':True},'environment':{'enum':['local','sandbox','staging']},'expires_epoch':integer})
    overview=obj({'environment':{'enum':['local','sandbox','staging']},'organizations':integer,'users':integer,'wallets':integer,'verified_test_payment_receipts':integer,'financial_execution_enabled':{'const':False},'administrative_writes_enabled':{'const':False}})
    routes={}
    for path,method,request,response in [
        ('/v1/internal/auth/login','post',obj({'email':string,'password':string}),obj({'mfa_required':{'const':True}})),
        ('/v1/internal/auth/mfa','post',obj({'code':{'type':'string','pattern':'^[0-9]{6}$'}}),obj({'mfa_verified':{'const':True}})),
        ('/v1/internal/auth/logout','post',obj({}),obj({'signed_out':{'const':True}})),
        ('/v1/internal/session','get',None,session),
        ('/v1/internal/overview','get',None,overview),
    ]:
        response['properties']['request_id']={'type':'string','format':'uuid','description':'Server-generated IAM response envelope identifier'}
        op={'operationId':method+'_'+path.strip('/').replace('/','_'),'summary':'Staging staff '+path.split('/')[-1]+'; no financial or administrative writes','security':[] if path.endswith('/login') else [{'StaffSession':[]}],'x-permissions':[] if '/auth/' in path else ['internal.overview.read'],'responses':{'200':{'description':'Server-authorized staff result','content':{'application/json':{'schema':response}}},'400':{'description':'Invalid input'},'401':{'description':'Invalid, expired, revoked or wrong-audience authentication'},'403':{'description':'Staff grant, MFA, exact Origin or CSRF requirement not met'},'404':{'description':'Not available on production'},'409':{'description':'Already verified challenge'},'429':{'description':'Rate limit reached'}}}
        if request is not None:
            op['requestBody']={'required':True,'content':{'application/json':{'schema':request}}}
            op['parameters']=[{'in':'header','name':'X-Azums-CSRF','required':True,'schema':{'const':'1'}}]
        routes[path]={method:op}
    section_ids=['organizations','payments','outcomes','support','risk','compliance','enforcement','audit','infrastructure','wallets','billing']
    section=obj({'section':{'enum':section_ids},'title':string,'description':string,'environment':{'enum':['local','sandbox','staging']},'data_state':{'enum':['available','not_connected']},'columns':{'type':'array','items':obj({'key':string,'label':string,'kind':{'enum':['text','money']}})},'rows':{'type':'array','maxItems':50,'items':{'type':'object','additionalProperties':string}},'total_count':{'type':['integer','null'],'minimum':0},'limit':{'const':50},'note':string,'administrative_writes_enabled':{'const':False},'financial_execution_enabled':{'const':False}})
    section['properties']['request_id']={'type':'string','format':'uuid'}
    routes['/v1/internal/sections/{section}']={'get':{'operationId':'get_v1_internal_sections_section','summary':'Explicitly granted, bounded staff record projection; no administrative writes','security':[{'StaffSession':[]}],'x-permissions':['internal.platform.read'],'parameters':[{'in':'path','name':'section','required':True,'schema':{'enum':section_ids}}],'responses':{'200':{'description':'Current environment only; genuine allowlisted records or explicit unconnected state','content':{'application/json':{'schema':section}}},'401':{'description':'Staff session or MFA required'},'403':{'description':'Explicit platform-read grant required'},'404':{'description':'Unknown section or production access'},'429':{'description':'Read rate limit'}}}}
    states={'enum':['active','under_review','restricted','suspended','reinstated']}
    uuid={'type':'string','format':'uuid'}
    history=obj({'id':uuid,'revision':integer,'previous_revision':integer,'previous_state':states,'state':states,'reason':string,'case_reference':string,'actor_id':uuid,'request_id':uuid,'created_at':string})
    current=obj({'organization_id':uuid,'state':states,'revision':integer,'new_financial_work_allowed':boolean,'can_write':boolean,'history':{'type':'array','maxItems':50,'items':history},'limit':{'const':50},'recent_mfa_required':{'const':True},'customer_signing_authority_granted':{'const':False},'real_money_enabled':{'const':False}})
    saved=obj({'id':uuid,'organization_id':uuid,'previous_state':states,'state':states,'revision':integer,'case_reference':string,'accepted':{'const':True},'customer_signing_authority_granted':{'const':False},'real_money_enabled':{'const':False}})
    request=obj({'expected_revision':integer,'state':states,'reason':{'type':'string','minLength':20,'maxLength':2000},'case_reference':{'type':'string','minLength':8,'maxLength':120}})
    endpoint='/v1/internal/organizations/{org}/restrictions';routes[endpoint]={}
    for method,response in [('get',current),('post',saved)]:
        response['properties']['request_id']=uuid
        op={'operationId':method+'_v1_internal_organizations_org_restrictions','summary':'Attributed organization restriction lifecycle; no signing or funds authority','security':[{'StaffSession':[]}],'x-permissions':['internal.platform.read']+(['internal.organizations.restrict'] if method=='post' else []),'parameters':[{'in':'path','name':'org','required':True,'schema':uuid}],'responses':{'200':{'description':'Current restriction view or immutable original transition result','content':{'application/json':{'schema':response}}},'400':{'description':'Bounded reason/case/current revision required'},'401':{'description':'Staff session required'},'403':{'description':'Explicit grant, platform read and recent staff MFA required'},'404':{'description':'Unknown organization or unavailable deployment'},'409':{'description':'Changed original request or stale/conflicting state revision'},'429':{'description':'Staff request quota'},'503':{'description':'Persistence unavailable; reconcile the original request'}}}
        if method=='post':
            op['requestBody']={'required':True,'content':{'application/json':{'schema':request}}}
            op['parameters']+=[{'in':'header','name':'X-Azums-CSRF','required':True,'schema':{'const':'1'}},{'in':'header','name':'Idempotency-Key','required':True,'schema':{'type':'string','minLength':8,'maxLength':80}}]
        routes[endpoint][method]=op
    return routes
