"""Native, immutable as-of receipts, separately attributed business assertions."""
def schemas(obj,array,nullable,s,uuid,n,flag,true,false):
    kind={'enum':['checkout','transfer','deposit','cross_chain']}
    digest={'type':'string','pattern':'^[a-f0-9]{64}$'}
    assertion=obj({'id':uuid,'actor_id':uuid,'kind':{'enum':['customer_ledger_credit','business_fulfillment']},'reference':s,'statement':s,'recorded_at_epoch':n,'supersedes':nullable(uuid)})
    facts=obj({'network':{'enum':['base_sepolia','solana_devnet']},'asset':{'enum':['USDC','TEST_USDT']},'token_identifier':s,'decimals':{'const':6},'status':{'enum':['observed_complete','observed_partial','observed_deposit','failed_finalized','uncertain','pending','expired','late','review']},'expected_raw':nullable(s),'observed_raw':nullable(s),'provider_evidence_sha256':array(digest)})
    record={'type':'object','additionalProperties':True}
    document=obj({'protocol':{'const':'azums.native-outcome.v1'},'receipt_id':uuid,'organization_id':uuid,'environment':{'const':'staging'},'source_kind':kind,'source_id':uuid,'issued_at_epoch':n,'issuer_key_id':digest,'source_sha256':digest,'facts':facts,'source_record':record,'business_assertions':array(assertion),'as_of_snapshot':true,'independent_finality_certified':false,'customer_ledger_credit_verified':false,'business_fulfillment_verified':false,'financial_credit_created':false})
    signed=obj({'document':document,'document_bytes':s,'issuer_public_key':digest,'signature_algorithm':{'const':'Ed25519'},'signature':{'type':'string','pattern':'^[a-f0-9]{128}$'}})
    detail=obj({'organization_id':uuid,'receipt':signed,'real_money_enabled':false})
    summary=obj({'id':uuid,'source_kind':kind,'source_id':uuid,'source_sha256':digest,'issuer_key_id':digest,'document_sha256':digest,'created_at':s})
    listing=obj({'organization_id':uuid,'environment':{'const':'staging'},'receipts':array(summary),'issuer_public_key':nullable(digest),'signing_configured':flag,'limit':{'const':100},'independent_finality_certified':false,'business_assertions_independently_verified':false,'real_money_enabled':false})
    preview=obj({'organization_id':uuid,'environment':{'const':'staging'},'source':obj({'source_kind':kind,'source_id':uuid,'source_sha256':digest,'record':record,'facts':facts,'assertions':array(assertion)}),'real_money_enabled':false})
    issue=obj({'expected_source_sha256':digest})
    create=obj({'expected_source_sha256':digest,'kind':{'enum':['customer_ledger_credit','business_fulfillment']},'reference':{'type':'string','minLength':1,'maxLength':160},'statement':{'type':'string','minLength':1,'maxLength':2000},'supersedes':nullable(uuid)},['expected_source_sha256','kind','reference','statement'])
    return [('outcomes','get',listing,None,'outcomes:read'),('outcomes/receipts/{id}','get',detail,None,'outcomes:read'),('outcomes/{kind}/{id}','get',preview,None,'outcomes:read'),('outcomes/{kind}/{id}/issue','post',detail,issue,'outcomes:write'),('outcomes/{kind}/{id}/assertions','post',preview,create,'outcomes:write')]
