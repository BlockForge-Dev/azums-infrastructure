//! Private synthetic settlement projections; protocol verification is exercised
//! separately in providers. No genuine funded operation is claimed.
use super::*;
#[path = "tests_bundle.rs"]
mod bundle;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated original operation finality: {e:?}"))
}
async fn assert_outcome(state: &IdentityState, org: Uuid, id: Uuid, failed: bool) -> Value {
    let (op, signed, _) = need(signing::signed(state, org, id).await);
    let document = json!({"network":"base_sepolia","chain_id":84532,"entry_point":azums_providers::native::paymaster::ENTRY_POINT,"user_operation_hash":signed.hash(),"bundle_transaction_id":format!("0x{}",crypto::hash(&format!("isolated-bundle:{id}"))),"account":op.account,"owner":op.owner,"recipient":op.recipient,"nonce":op.nonce,"asset":"USDC","token_identifier":azums_providers::balances::BASE_USDC,"decimals":6,"amount_raw":if failed {"0"} else {op.amount_raw.as_str()},"execution_outcome":if failed {"failed"} else {"succeeded"},"transfer_log_index":"1","user_operation_event_log_index":"2","operation_start_log_index":"0","operation_event_log_index":"2","position":"101","block_hash":format!("0x{}","88".repeat(32)),"paymaster":op.paymaster,"actual_paymaster_cost_wei":"500000000000","actual_operation_gas_used":"250000","entry_point_paymaster_charge_verified":true,"entry_point_cost_capped_to_prefund":false,"provider_invoice_verified":false,"network_fee_complete":false,"testnet":true,"finality":"single_provider_reported_finalized","independent_finality_certified":false,"financial_admission_verified":false,"ledger_credit_created":false,"billing_operation_created":false,"evidence_sha256":crypto::hash("isolated journal projection, not provider acceptance"),"genuine_provider_acceptance":false});
    // Force cost binding to fail after common native finality/outbox processing.
    // Both financial state and successful usage must roll back together.
    let mut wrong = document.clone();
    wrong["actual_paymaster_cost_wei"] = json!("800000000001");
    assert!(retain_document(state, org, id, wrong).await.is_err());
    let status: String = need(
        db::query_scalar("SELECT state FROM native_transfers WHERE id=$1")
            .bind(id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(status, "unknown_outcome");
    let usage: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(usage, 0);
    let (a, b) = tokio::join!(
        retain_document(state, org, id, document.clone()),
        retain_document(state, org, id, document.clone())
    );
    need(a);
    need(b);
    need(retain_document(state, org, id, document.clone()).await);
    let usage:i64=need(db::query_scalar("SELECT count(*) FROM native_completed_operations WHERE organization_id=$1 AND source_id=$2 AND kind='payout'").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(usage, if failed { 0 } else { 1 });
    let costs:i64=need(db::query_scalar("SELECT count(*) FROM native_base_paymaster_costs WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(costs, 1);
    let event:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='gas.original_operation_cost_observed'").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(event, 1);
    let held:(String,String)=need(db::query_as("SELECT principal_held::text,prefund_held::text FROM native_base_paymaster_liabilities WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(held, ("0".into(), "0".into()));
    let successful:i64=need(db::query_scalar("SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2 AND source_kind='transfer'").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(successful, if failed { 0 } else { 1 });
    let original: String = need(
        db::query_scalar("SELECT finalized_evidence FROM native_transfers WHERE id=$1")
            .bind(id)
            .fetch_one(&state.pool)
            .await,
    );
    let mut changed = document;
    changed["recipient"] = json!(format!("0x{}", "22".repeat(20)));
    assert!(retain_document(state, org, id, changed).await.is_err());
    let preserved: String = need(
        db::query_scalar("SELECT finalized_evidence FROM native_transfers WHERE id=$1")
            .bind(id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(original, preserved);
    for sql in [
        "DELETE FROM native_base_paymaster_costs WHERE transfer_id=$1",
        "DELETE FROM native_base_paymaster_archives WHERE transfer_id=$1",
        "DELETE FROM native_base_paymaster_quotes WHERE transfer_id=$1",
    ] {
        assert!(db::query(sql).bind(id).execute(&state.pool).await.is_err());
    }
    need(transfers::result(state, org, id).await)
}

pub(in crate::native_financial) async fn assert_finality(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Value {
    let result = assert_outcome(state, org, id, false).await;
    bundle::assert_distinct_bundle_usage(state, org, id).await;
    result
}
pub(in crate::native_financial) async fn assert_failure(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Value {
    assert_outcome(state, org, id, true).await
}
