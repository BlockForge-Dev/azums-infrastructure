"""Read-only service catalogue, current workflow projection and measured reliability."""
def paths():
    def obj(properties):return {'type':'object','properties':properties,'required':list(properties),'additionalProperties':False}
    def array(item):return {'type':'array','items':item}
    text={'type':'string'};flag={'type':'boolean'};false={'const':False};true={'const':True}
    nullable=lambda schema:{'anyOf':[schema,{'type':'null'}]}
    uuid={'type':'string','format':'uuid'}
    env={'enum':['local','sandbox','staging','production']}
    service_ids=['wallets','collections','checkout','payouts','gas','treasury','cross-chain','compliance','outcomes','recovery','developers','billing']
    kinds=['wallet_enrollment','subscription_payment','subscription_setup','subscription_invoice','native_collection','native_deposit','native_checkout','native_transfer','native_sweep','native_cross_chain']
    operation=obj({'id':uuid,'kind':{'enum':kinds},'service':{'enum':['wallets','billing','collections','checkout','payouts','treasury','cross-chain']},
        'phase':{'enum':['recorded','awaiting_authorization','in_progress','awaiting_payment','awaiting_verification','verified','failed','cancelled','expired','reversed','needs_review']},
        'source_status':text,'recorded_at':text,'time_basis':{'enum':['original_record','subscription_registered_at']},
        'amount':nullable({'oneOf':[obj({'raw':text,'unit':text,'decimals':{'const':2},'kind':{'const':'provider_minor'}}),obj({'raw':text,'unit':{'const':'USDC'},'decimals':{'const':6},'kind':{'const':'token_raw'}})]}),
        'receipt_id':nullable(uuid),'parent_payment_id':nullable(uuid),'attention_required':flag,'source_href':text,
        'stablecoin_settlement_asserted':false,'customer_ledger_credit_asserted':false,'read_only':true})
    catalog=obj({'organization_id':uuid,'environment':env,'version':{'const':'platform-services-v1'},'organization_ledger_owned_by':{'const':'integrating_business'},
        'custody':{'const':'customer_or_business_controlled'},'modular_products':true,'availability_grants_execution_authority':false,'real_money_enabled':false,
        'services':array(obj({'id':{'enum':service_ids},'title':text,'href':text,'purpose':text,'reliability':text,'customer_responsibility':text,
            'read_permission':text,'read_access':flag,'connection_status':{'enum':['available','limited','unavailable']},'detail':text,'production_certified':false}))})
    page=obj({'organization_id':uuid,'environment':env,'operations':array(operation),'next_cursor':nullable(text),
        'visibility':{'const':'current_actor_and_scopes'},'source_time_boundary_epoch':{'type':'integer'},'states_are_current_not_a_historical_snapshot':true,
        'financial_mutations_performed':false,'read_only':true})
    reliability=obj({'organization_id':uuid,'environment':env,'observed_at_epoch':{'type':'integer'},'visibility':{'const':'current_actor_and_scopes'},
        'counts':obj({'visible_operations':{'type':'integer','minimum':0},'unresolved_operations':{'type':'integer','minimum':0},'verified_subscription_payments':{'type':'integer','minimum':0}}),
        'wallet_records_visible':flag,'billing_records_visible':flag,
        'metrics':array(obj({'id':{'enum':['api_availability','deposit_attribution_accuracy','deposit_detection_lag','duplicate_economic_actions','payout_outcome_accuracy','webhook_delivery_rate','recovery_resolution_time','reconciliation_accuracy','signing_policy_violations','billing_correctness']},
            'value':{'type':'null'},'unit':text,'status':{'const':'not_measured'}})),'production_sla_proven':false,'read_only':true})
    result={}
    for suffix,schema in [('services',catalog),('workflows',page),('workflows/page/{cursor}',page),('workflows/{kind}/{id}',operation),('reliability',reliability)]:
        path='/v1/organizations/{org}/'+suffix
        params=[{'name':'org','in':'path','required':True,'schema':uuid}]
        for name in ['cursor','kind','id']:
            if '{'+name+'}' in path:params.append({'name':name,'in':'path','required':True,'schema':{'enum':kinds} if name=='kind' else uuid if name=='id' else text})
        result[path]={'get':{'operationId':'get_'+path.strip('/').replace('/','_').replace('{','').replace('}',''),
            'summary':'Read Azums '+suffix,'description':'Read-only projection over genuine provider records. Per-product scopes apply. Enrollment records remain creator-only and unavailable to API keys. No financial mutation, retry or activation is authorized.',
            'security':[{'BrowserSession':[]},{'BearerAuth':[]}],'x-permissions':['organization:read'],'parameters':params,
            'responses':{'200':{'description':'Current authorized records','content':{'application/json':{'schema':schema}}},
                '400':{'description':'Invalid page or deployment context'},'401':{'description':'Authentication required'},'403':{'description':'MFA or scope required'},'404':{'description':'Record unavailable within this authorization'},'429':{'description':'Read quota exceeded'},'503':{'description':'Persistence unavailable'}}}}
    return result
