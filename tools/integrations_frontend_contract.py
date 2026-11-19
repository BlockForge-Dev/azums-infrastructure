"""Read-only capability contract shared by both consoles; no enablement endpoint."""
def paths():
    def obj(properties):
        return {'type':'object','properties':properties,'required':list(properties),'additionalProperties':False}
    string={'type':'string'}
    provider=obj({'id':{'enum':['alchemy','turnkey','paystack','anchain']},'configured':{'type':'boolean'},'mode':{'enum':['test','read_only_intelligence']},'connection':{'enum':['not_checked','connected','unavailable']},'checked_at_epoch':{'type':['integer','null'],'minimum':0},'detail':string,'networks':{'type':'array','items':{'enum':['solana_devnet','base_sepolia','solana_mainnet','ethereum_mainnet']}},'production_approved':{'const':False}})
    module=obj({'id':string,'title':string,'status':{'enum':['available','limited','unavailable']},'detail':string,'href':{'type':'string','pattern':'^/app(/[-a-z]+)?$'}})
    schema=obj({'environment':{'enum':['local','sandbox','staging','production']},'generated_at_epoch':{'type':'integer','minimum':0},'real_money_enabled':{'const':False},'providers':{'type':'array','items':provider},'modules':{'type':'array','items':module}})
    schema['properties']['request_id']={'type':'string','format':'uuid'}
    result={}
    for path,staff in [('/v1/internal/integrations',True),('/v1/organizations/{org}/integrations',False)]:
        operation={'operationId':'get_'+path.strip('/').replace('/','_').replace('{','').replace('}',''),'summary':'Redacted provider connectivity and module availability' if staff else 'Tenant-authorized module availability; does not probe providers or grant permission','security':[{'StaffSession':[]} if staff else {'BrowserSession':[]}],'x-permissions':['internal.overview.read'] if staff else ['organization:read'],'responses':{'200':{'description':'Server capability snapshot; connectivity is not workflow acceptance or production approval','content':{'application/json':{'schema':schema}}},'401':{'description':'Missing, expired, revoked or wrong-audience session'},'403':{'description':'Scope, MFA, or staff grant missing'},'404':{'description':'Tenant not found or staff service unavailable in production'},'429':{'description':'Read limit reached'}}}
        if not staff:
            operation['security'].append({'BearerAuth':[]})
            operation['parameters']=[{'in':'path','name':'org','required':True,'schema':{'type':'string','format':'uuid'}}]
        result[path]={'get':operation}
    return result
