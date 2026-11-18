"""Existing-IAM staff authentication: staging-only, explicitly granted read access."""
def paths():
    def obj(p):return {'type':'object','properties':p,'required':list(p),'additionalProperties':False}
    string={'type':'string'};boolean={'type':'boolean'};integer={'type':'integer','minimum':0}
    session=obj({'staff_id':{'type':'string','format':'uuid'},'email':string,'name':string,'role':{'const':'read_only_admin'},'permissions':{'type':'array','items':{'const':'internal.overview.read'}},'mfa_verified':{'const':True},'environment':{'enum':['local','sandbox','staging']},'expires_epoch':integer})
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
    return routes
