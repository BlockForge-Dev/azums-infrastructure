//! Evidence and recovery read views. A digest is not a signed receipt, and
//! network settlement never asserts an integrating business's ledger/fulfillment.
use super::*;
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    db::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let events:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'source_kind',source_kind,'source_id',source_id,'event_type',event_type,'evidence_sha256',document_sha256,'recorded_at',created_at,'facts',document::json)::text FROM native_financial_events WHERE organization_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&mut *tx).await?;
    let recovery:Vec<String>=db::query_scalar("WITH originals AS(SELECT COALESCE(t.cctp_workflow_id,t.id) AS root_id,t.created_at AS source_time,json_build_object('id',COALESCE(t.cctp_workflow_id,t.id),'kind',CASE WHEN t.cctp_workflow_id IS NULL THEN t.kind ELSE 'cross_chain' END,'network',t.network,'asset',t.asset,'amount_raw',COALESCE(w.amount_raw,t.amount_raw)::text,'decimals',6,'state',t.state,'transaction_id',native_public_transaction_id(t),'signing_attempts',t.signing_attempts,'dispatch_attempts',t.dispatch_attempts,'recorded_at',COALESCE(w.created_at,t.created_at),'replacement_authorized',false)::text AS document FROM native_transfers t LEFT JOIN native_cctp_workflows w ON w.organization_id=t.organization_id AND w.id=t.cctp_workflow_id WHERE t.organization_id=$1 AND t.state IN ('signing','signing_unknown','dispatching','unknown_outcome')),parents AS(SELECT DISTINCT ON(root_id) root_id,source_time,document FROM originals ORDER BY root_id,source_time DESC) SELECT document FROM parents ORDER BY source_time DESC,root_id DESC LIMIT 100").bind(org).fetch_all(&mut *tx).await?;
    let counts:String=db::query_scalar("SELECT json_build_object('finalized_deposits',(SELECT count(*) FROM native_deposits WHERE organization_id=$1),'finalized_transfers',(SELECT count(*) FROM native_transfers WHERE organization_id=$1 AND state='finalized' AND cctp_workflow_id IS NULL),'failed_finalized_transfers',(SELECT count(*) FROM native_transfers WHERE organization_id=$1 AND state='finalized_failed' AND cctp_workflow_id IS NULL),'completed_cross_chain_operations',(SELECT count(*) FROM native_cctp_completions WHERE organization_id=$1),'completed_checkout_operations',(SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND service='checkout'),'unresolved_transfers',(SELECT count(DISTINCT COALESCE(cctp_workflow_id,id)) FROM native_transfers WHERE organization_id=$1 AND state IN ('signing','signing_unknown','dispatching','unknown_outcome')))::text").bind(org).fetch_one(&mut *tx).await?;
    let signed: bool = db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM native_outcome_receipts WHERE organization_id=$1)",
    )
    .bind(org)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"events":events.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"recovery":recovery.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"counts":decode(&counts)?,"limit":100,"signed_receipts_available":signed,"business_fulfillment_asserted":false,"ledger_credit_created":false,"real_money_enabled":false}),
    )
}
