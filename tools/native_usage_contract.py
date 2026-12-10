"""Native source-backed proposed usage statements; no payment collection."""
def schemas(obj,array,nullable,s,uuid,n,flag,true,false):
    quote=obj({'plan_id':{'enum':['launch','growth','scale']},'name':s,'included_operations':n,'included_wallets':n,'operation_overage_minor':s,'wallet_overage_minor':s,'additional_operations':n,'additional_wallets':n,'total_minor':s,'currency':{'const':'USD'},'decimals':{'const':2},'pricing_version':s})
    # Existing immutable V1 invoices retain their original document and hash.
    quote['properties'].update({'cctp_workflows':n,'cctp_surcharge_minor':s,'cctp_total_minor':s})
    source=obj({'kind':s,'source_id':uuid,'wallet_id':uuid,'network':{'enum':['base_sepolia','solana_devnet']}})
    measured={'period':s,'completed_operations':n,'active_wallets':n,'team_seats':n,'usage_sha256':s}
    def measurement(sources=False):
        fields={**measured,'cross_chain_workflows':n}
        if sources: fields['sources']=array(source)
        return obj(fields,list(measured)+(['sources'] if sources else []))
    statement=obj({'state':{'const':'proposed'},'quote':quote,'usage':measurement(True),'fixed_subscription_fee_included':false,'pass_through_fees_included':false,'variable_collection_authorized':false,'tariff_approved':false,'testnet':true})
    invoice=obj({'id':uuid,'period':s,'plan_id':s,'usage_sha256':s,'document_sha256':s,'document':statement,'document_complete':true,'created_at':s})
    import copy
    full=copy.deepcopy(invoice)
    invoice['properties']['document_complete']=false
    invoice['properties']['document']['properties']['usage']['required'].remove('sources')
    response=obj({'organization_id':uuid,'environment':{'const':'staging'},'original_invoice_id':nullable(uuid),'reconciliation_as_of':{'enum':['current','saved_invoice']},'usage':measurement(),'quotes':array(quote),'invoices':array(invoice),'basis':{'enum':['native_completed_operations_v1','native_completed_operations_v2']},'active_wallet_definition':{'const':'logical_wallet_with_finalized_native_activity_in_utc_month'},'period_basis':{'const':'completion_recorded_in_utc_month'},'covered_services':array(s),'prices_proposed':true,'variable_collection_authorized':false,'pass_through_fees_included':false,'real_money_enabled':false})
    request=obj({'plan_id':{'enum':['launch','growth','scale']},'period':{'type':'string','pattern':'^[0-9]{4}-(0[1-9]|1[0-2])$'},'expected_usage_sha256':{'type':'string','pattern':'^[a-f0-9]{64}$'},'pricing_version':s})
    return response,request,obj({'organization_id':uuid,'invoice':full,'real_money_enabled':false})
