"""Manual financial review holds, distinct from unsupported provider screening."""
def schemas(obj,array,nullable,s,uuid,n,flag,true,false):
    disposition={'enum':['held','released']}
    reason={'type':'string','minLength':16,'maxLength':1000}
    history=obj({'id':uuid,'revision':n,'disposition':disposition,'reason':reason,'reviewed_by':uuid,'reviewed_at':s})
    case=obj({'id':uuid,'wallet_id':uuid,'network':{'enum':['solana_devnet','base_sepolia']},'recipient':nullable(s),'reason':reason,'created_by':uuid,'created_at':s,'revision':n,'disposition':disposition,'history':array(history)})
    response=obj({'organization_id':uuid,'environment':{'const':'staging'},'cases':array(case),'limit':{'const':100},'provider':{'const':'anchain_data'},'supported_financial_screening_networks':{'type':'array','maxItems':0},'financial_clearance':false,'sanctions_clearance':false,'manual_hold_release_is_provider_clearance':false,'real_money_enabled':false})
    create=obj({'wallet_id':uuid,'recipient':nullable(s),'reason':reason},['wallet_id','reason'])
    review=obj({'expected_revision':n,'disposition':{'const':'released'},'reason':reason})
    result=obj({'organization_id':uuid,'id':uuid,'created':flag,'financial_clearance':false})
    return [('compliance','get',response,None,'outcomes:read'),('compliance','post',result,create,'payouts:approve'),('compliance/{id}/reviews','post',response,review,'payouts:approve')]
