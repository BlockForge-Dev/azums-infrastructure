//! Evidence and recovery read views. A digest is not a signed receipt, and
//! network settlement never asserts an integrating business's ledger/fulfillment.
use super::*;
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let events:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'source_kind',source_kind,'source_id',source_id,'event_type',event_type,'evidence_sha256',document_sha256,'recorded_at',created_at,'facts',document::json)::text FROM native_financial_events WHERE organization_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    let recovery:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'kind',kind,'network',network,'amount_raw',amount_raw::text,'decimals',6,'state',state,'transaction_id',transaction_id,'signing_attempts',signing_attempts,'dispatch_attempts',dispatch_attempts,'recorded_at',created_at,'replacement_authorized',false)::text FROM native_transfers WHERE organization_id=$1 AND state IN ('signing','signing_unknown','dispatching','unknown_outcome') ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    let counts:String=db::query_scalar("SELECT json_build_object('finalized_deposits',(SELECT count(*) FROM native_deposits WHERE organization_id=$1),'finalized_transfers',(SELECT count(*) FROM native_transfers WHERE organization_id=$1 AND state='finalized'),'completed_checkout_operations',(SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND service='checkout'),'unresolved_transfers',(SELECT count(*) FROM native_transfers WHERE organization_id=$1 AND state IN ('signing','signing_unknown','dispatching','unknown_outcome')))::text").bind(org).fetch_one(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"events":events.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"recovery":recovery.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"counts":decode(&counts)?,"limit":100,"signed_receipts_available":false,"business_fulfillment_asserted":false,"ledger_credit_created":false,"real_money_enabled":false}),
    )
}
