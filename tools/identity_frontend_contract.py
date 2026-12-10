"""Existing Rust IAM operations with real deployment environments and exact replies."""
import json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def paths():
    old=json.loads((ROOT/'docs/contracts/v2-m30.openapi.json').read_text(encoding='utf-8'))
    string={'type':'string'};uuid={'type':'string','format':'uuid'};boolean={'type':'boolean'};env={'enum':['staging','production']}
    scopes=old['components']['schemas']['KeyCreate']['properties']['scopes']
    role=old['components']['schemas']['MemberChange']['properties']['role']
    def obj(p,required=None):return {'type':'object','properties':p,'required':list(p) if required is None else required,'additionalProperties':False}
    def arr(v):return {'type':'array','items':v}
    def nullable(v):return {'anyOf':[v,{'type':'null'}]}
    one=obj({'id':uuid,'secret':{'type':'string','pattern':'^azums_(staging|live)_[a-f0-9]{64}$'},'shown_once':{'const':True},'environment':env,'scopes':scopes,'previous_id':uuid},['id','secret','shown_once','environment','scopes'])
    key_input=obj({'name':{'type':'string','minLength':2,'maxLength':80},'scopes':scopes,'environment':env,'expires_in_seconds':{'type':'integer','minimum':60,'maximum':7776000}})
    member=obj({'user_id':uuid,'email':string,'display_name':string,'role':string,'active':boolean})
    key=obj({'id':uuid,'name':string,'prefix':string,'scopes':scopes,'created_by':uuid,'environment':env,'expires_at':string,'revoked_at':nullable(string)})
    result={}
    def route(suffix,method,response,request=None,write=False,status='200'):
        path='/v1/organizations/{org}/'+suffix;props=response.get('properties',{});props['request_id']=uuid
        params=[{'in':'path','name':name,'required':True,'schema':uuid} for name in ['org','member','key'] if '{'+name+'}' in path]
        op={'operationId':method+'_'+path.strip('/').replace('/','_').replace('{','').replace('}',''),'summary':'Existing tenant-scoped IAM '+suffix,'parameters':params,'security':[{'BrowserSession':[]}],'x-permissions':['organization:read',('human_mfa' if write else 'tenant_scope')],'responses':{status:{'description':'Actual existing IAM result','content':{'application/json':{'schema':response}}},'401':{'description':'Verified session required'},'403':{'description':'Tenant role/MFA/scope denied'},'402':{'description':'Plan or seat allowance does not permit the operation'},'409':{'description':'Membership/key state changed'},'429':{'description':'Rate limited'}}}
        if request is not None:op['requestBody']={'required':True,'content':{'application/json':{'schema':request}}}
        result.setdefault(path,{})[method]=op
    route('members','get',obj({'members':arr(member)}))
    route('members/{member}','patch',obj({'user_id':uuid,'role':role,'active':boolean}),obj({'role':role,'active':boolean}),True)
    route('invitations','post',obj({'invitation_id':uuid,'delivery_mode':{'const':'smtp'},'expires_in_seconds':{'const':172800}}),obj({'email':{'type':'string','format':'email'},'role':role}),True,'201')
    route('keys','get',obj({'keys':arr(key)}))
    route('keys','post',one,key_input,True,'201')
    route('keys/{key}','delete',obj({'id':uuid,'revoked':{'const':True}}),obj({}),True)
    route('keys/{key}/rotate','post',one,obj({}),True,'201')
    route('access','get',obj({'environment':env,'access_mode':{'enum':['developer_free','subscription_access','payment_required']},'testnet_only':boolean,'team_seats':nullable({'type':'integer','minimum':0}),'active_members':nullable({'type':'integer','minimum':0}),'pending_invitations':nullable({'type':'integer','minimum':0}),'can_issue_api_keys':boolean,'can_invite_members':boolean,'supported_key_scopes':scopes,'real_money_enabled':{'const':False}}))
    return result
