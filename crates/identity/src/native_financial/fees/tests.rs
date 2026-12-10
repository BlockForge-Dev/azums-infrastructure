//! Typed production reads stay separate from isolated storage evidence injection.
use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated original fees: {e:?}"))
}
pub(crate) async fn assert_storage(state: &IdentityState, org: Uuid, id: Uuid) {
    let before: String = need(
        db::query_scalar(
            "SELECT finalized_evidence FROM native_transfers WHERE organization_id=$1 AND id=$2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    let original = need(decode(&before));
    let prior_receipt:String=need(db::query_scalar("SELECT document FROM native_outcome_receipts WHERE organization_id=$1 AND source_kind='transfer' AND source_id=$2 ORDER BY created_at DESC,id DESC LIMIT 1").bind(org).bind(id).fetch_one(&state.pool).await);
    let source_before = need(outcomes::preview(state, org, "transfer", id).await);
    let (a, b) = tokio::join!(claim(state, org, id, true), claim(state, org, id, true));
    let a = need(a);
    let b = need(b);
    assert_ne!(a.is_some(), b.is_some());
    let c = need(a.or(b).ok_or("one original fee claim"));
    let execution = need(
        original["network_fee"]["execution_raw"]
            .as_str()
            .ok_or("execution"),
    );
    let total = need(azums_providers::balances::add_raw(execution, "130"));
    let value = json!({"network":"base_sepolia","transaction_id":original["transaction_id"],"block_hash":original["block_hash"],"block_number":original["position"],"network_fee":{"unit":"wei","execution_raw":execution,"l1_raw":"123","operator_raw":"7","total_raw":total,"complete":true,"basis":"provider_receipt_and_block_bound_gas_price_oracle","oracle_code_sha256":"f".repeat(64)},"evidence_sha256":"e".repeat(64),"independent_finality_certified":false,"billing_collection_authorized":false});
    let mut bad = value.clone();
    bad["network_fee"]["total_raw"] = json!("1");
    assert!(retain_document(state, &c, bad).await.is_err());
    let mut foreign = value.clone();
    foreign["transaction_id"] = json!(format!("0x{}", "dd".repeat(32)));
    assert!(retain_document(state, &c, foreign).await.is_err());
    let other = Claim {
        org: Uuid::new_v4(),
        id,
        lease: c.lease,
    };
    assert!(retain_document(state, &other, value.clone()).await.is_err());
    assert!(need(retain_document(state, &c, value.clone()).await));
    assert!(retain_document(state, &c, value).await.is_err());
    assert!(need(claim(state, org, id, true).await).is_none());
    let transfer = need(transfers::list(state, org, Some(id)).await);
    assert_eq!(transfer["transfers"][0]["state"], "finalized_failed");
    assert_eq!(transfer["transfers"][0]["network_fee"]["complete"], true);
    assert_eq!(transfer["transfers"][0]["network_fee"]["total_raw"], total);
    assert_eq!(transfer["transfers"][0]["dispatch_attempts"], 1);
    let after: String = need(
        db::query_scalar(
            "SELECT finalized_evidence FROM native_transfers WHERE organization_id=$1 AND id=$2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(after, before);
    let receipt:String=need(db::query_scalar("SELECT document FROM native_outcome_receipts WHERE organization_id=$1 AND source_kind='transfer' AND source_id=$2 ORDER BY created_at DESC,id DESC LIMIT 1").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(receipt, prior_receipt);
    assert_ne!(
        need(outcomes::preview(state, org, "transfer", id).await)["source"]["source_sha256"],
        source_before["source"]["source_sha256"]
    );
    let successful: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(successful, 0);
    for sql in [
        "DELETE FROM native_transfer_fee_observations WHERE organization_id=$1",
        "UPDATE native_transfer_fee_observations SET conflict=true WHERE organization_id=$1",
        "UPDATE native_transfer_fee_scheduling SET state='pending' WHERE organization_id=$1 AND state='complete'",
        "UPDATE native_transfer_fee_scheduling SET attempts=0 WHERE organization_id=$1",
        "DELETE FROM native_transfer_fee_scheduling WHERE organization_id=$1",
    ] {
        assert!(db::query(sql).bind(org).execute(&state.pool).await.is_err());
    }
}
