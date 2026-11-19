"""Genuine, feature-gated provider routes in the existing Rust identity router."""
import json
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]

def paths():
    string={'type':'string'}; boolean={'type':'boolean'}; uuid={'type':'string','format':'uuid'}
    def obj(p): return {'type':'object','properties':p,'required':list(p),'additionalProperties':False}
    def arr(v):return {'type':'array','items':v}
    def const(v):return {'const':v}
    def nullable(v):return {'anyOf':[v,{'type':'null'}]}
    raw={'type':'string','pattern':'^(0|[1-9][0-9]*)$','description':'Canonical unsigned uint256 units. No JSON floating point.'}
    minor={'type':'string','pattern':'^[1-9][0-9]*$','description':'Positive unsigned u64 provider units as a string.'}
    currencies=['USD','NGN','GHS','ZAR','KES','XOF']
    currency={'enum':currencies}
    env={'enum':['staging','production']}
    network={'enum':['solana_devnet','base_sepolia']}
    capability=obj({'environment':env,'mode':const('customer_passkey_testnet'),'wallet_provider_configured':boolean,'balance_provider_configured':boolean,'provisioning_window_configured':boolean,'provisioning_available':boolean,'manual_enrollment_available':boolean,'networks':arr(network),'assets':arr(const('USDC')),'customer_private_keys_required_by_server':const(False),'mainnet_enabled':const(False),'balance_is_ledger_credit':const(False)})
    asset=obj({'symbol':{'enum':['SOL','ETH','USDC']},'raw':raw,'decimals':{'enum':[6,9,18]},'decimal':string,'token_identifier':nullable(string),'spendable_raw':{'type':'null'}})
    observation=obj({'provider':const('alchemy'),'network':network,'address':string,'assets':arr(asset),'finality':const('single_provider_reported_finalized'),'atomic_snapshot':boolean,'ledger_credit_created':const(False),'testnet':const(True)})
    observation['additionalProperties']=True # network-specific slot/block evidence
    wallet=obj({'id':uuid,'enrollment_id':uuid,'customer_reference':string,'network':network,'address':string,'state':{'enum':['connected','quarantined']},'credential_id':string,'observation':nullable(observation),'observed_at':nullable(string),'testnet':const(True),'ledger_credit_created':const(False)})
    wallet_list=obj({'environment':env,'limit':{'type':'integer'},'wallets':arr(wallet)})
    options=obj({'challenge':string,'rp':obj({'id':string,'name':string}),'user':obj({'id':string,'name':string,'displayName':string}),'pubKeyCredParams':arr(obj({'type':const('public-key'),'alg':const(-7)})),'authenticatorSelection':obj({'residentKey':const('required'),'userVerification':const('required')}),'attestation':const('none'),'timeout':{'type':'integer','minimum':1}})
    enrollment=obj({'id':uuid,'customer_reference':string,'state':{'enum':['awaiting_credential','awaiting_manual_approval','dispatching','unknown_outcome','connected','quarantined','expired','cancelled_authorization']},'credential_id':nullable(string),'provider_suborganization':nullable(uuid),'provider_wallet':nullable(uuid),'dispatch_attempts':{'type':'integer','minimum':0,'maximum':1},'last_code':string,'expires_at':string,'unexpired':boolean,'creation_options':nullable(options),'testnet':const(True),'mainnet_enabled':const(False)})
    attestation=obj({'credentialId':string,'clientDataJson':string,'attestationObject':string,'transports':arr({'enum':['AUTHENTICATOR_TRANSPORT_BLE','AUTHENTICATOR_TRANSPORT_INTERNAL','AUTHENTICATOR_TRANSPORT_NFC','AUTHENTICATOR_TRANSPORT_USB','AUTHENTICATOR_TRANSPORT_HYBRID','AUTHENTICATOR_TRANSPORT_SMART_CARD']})})
    metadata=json.loads((ROOT/'crates/identity/config/payment-currencies-v1.json').read_text())
    metadata_schema=obj({'version':const(metadata['version']),'catalog_currency':const('USD'),'provider':const('paystack'),'source':const(metadata['source']),'currencies':arr(obj({'code':currency,'name':string,'currency_decimals':{'enum':[0,2]},'provider_decimals':const(2),'merchant_countries':arr(string),'merchant_verified':const(False),'checkout_enabled':const(False),'status':const('merchant_enablement_not_verified')})),'international_cards':string,'unsupported_currency_policy':string,'fx_attribution':const(metadata['fx_attribution']),'merchant_country':const('NG'),'production_collections_enabled':const(False)})
    quote=obj({'id':uuid,'environment':env,'catalog_version':string,'plan_id':{'enum':['launch','growth','scale']},'interval':{'enum':['monthly','annually']},'catalog_currency':const('USD'),'catalog_amount_minor':minor,'currency':currency,'provider_amount_minor':minor,'provider_decimals':const(2),'currency_decimals':{'enum':[0,2]},'rate_numerator':minor,'rate_denominator':minor,'fx_source':string,'fx_attribution':nullable(const('https://www.exchangerate-api.com')),'fx_source_epoch':nullable({'type':'integer'}),'created_epoch':{'type':'integer'},'expires_epoch':{'type':'integer'},'rounding':{'enum':['up_to_whole_currency_unit','up_to_provider_minor_unit']},'quote_kind':const('reference_preview'),'merchant_verified':const(False),'checkout_enabled':const(False),'renewal_authorized':const(False),'variable_usage_collection_authorized':const(False),'production_collections_enabled':const(False),'unexpired':boolean})
    result={}
    def route(suffix,method,schema,request=None,idempotency=False,public=False,wallet=False):
        path=('/v1/pricing/currencies' if public else '/v1/organizations/{org}/'+suffix)
        scopes=[] if public else ['organization:read',('wallets:read' if wallet else 'billing:read')]
        if method=='post':scopes += [('wallets:write' if wallet else 'billing:write'),'human_mfa']
        params=[] if public else [{'in':'path','name':'org','required':True,'schema':uuid}]
        for name in ['wallet','enrollment','id']:
            if '{'+name+'}' in suffix:params.append({'in':'path','name':name,'required':True,'schema':uuid})
        if idempotency:params.append({'in':'header','name':'Idempotency-Key','required':True,'schema':{'type':'string','pattern':'^[A-Za-z0-9_-]{8,80}$'}})
        operation={'operationId':method+'_'+path.strip('/').replace('/','_').replace('{','').replace('}',''),'summary':('Customer-controlled testnet ' if wallet else 'Reference pricing ')+suffix,'security':[] if public else [{'BrowserSession':[]}],'x-permissions':scopes,'parameters':params,'responses':{'200':{'description':'Actual server response; no simulated provider values','content':{'application/json':{'schema':schema}}},'401':{'description':'Session required'},'403':{'description':'Tenant, MFA or scope rejected'},'404':{'description':'No record in this tenant'},'409':{'description':'Original request conflict'},'503':{'description':'Provider, permission window or feature unavailable'}}}
        if wallet:operation['x-environment']='staging only; AZUMS_NATIVE_WALLETS_ENABLED=true; real provider settings required'
        if request is not None:operation['requestBody']={'required':True,'content':{'application/json':{'schema':request}}}
        result.setdefault(path,{})[method]=operation
    route('wallets/capabilities','get',capability,wallet=True)
    for suffix in ['wallets','wallets/{wallet}','wallets/{wallet}/balances']:route(suffix,'get',wallet_list,wallet=True)
    route('wallets/{wallet}/reconcile','post',wallet_list,obj({}),wallet=True)
    route('wallet-enrollments','post',enrollment,obj({'customer_reference':{'type':'string','pattern':'^[A-Za-z0-9_-]{2,80}$'}}),True,wallet=True)
    route('wallet-enrollments','get',obj({'environment':env,'limit':{'const':20},'enrollments':arr(obj({k:enrollment['properties'][k] for k in ['id','customer_reference','state','expires_at','unexpired']}))}),wallet=True)
    result['/v1/organizations/{org}/wallet-enrollments']['get']['x-permissions'].append('human_mfa')
    route('wallet-enrollments/{enrollment}','get',enrollment,wallet=True)
    route('wallet-enrollments/{enrollment}/credential','post',enrollment,attestation,wallet=True)
    route('wallet-enrollments/{enrollment}/reconcile','post',enrollment,obj({}),wallet=True)
    route('billing/currencies','get',metadata_schema)
    route('billing/quotes','post',quote,obj({'plan_id':{'enum':['launch','growth','scale']},'interval':{'enum':['monthly','annually']},'currency':currency,'catalog_version':string}),True)
    route('billing/quotes/{id}','get',quote)
    route('','get',metadata_schema,public=True)
    from subscription_frontend_contract import paths as subscription_paths
    result.update(subscription_paths())
    from identity_frontend_contract import paths as identity_paths
    result.update(identity_paths())
    return result
