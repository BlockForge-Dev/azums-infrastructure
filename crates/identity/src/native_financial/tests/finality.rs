//! Isolated database protocol evidence, not an observed testnet payment.
use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated finalized failure: {e:?}"))
}
pub(super) async fn assert_failed_original(state: &IdentityState, org: Uuid, id: Uuid) {
    let original = need(transfers::list(state, org, Some(id)).await);
    let original = &original["transfers"][0];
    assert_eq!(original["state"], "unknown_outcome");
    let before = need(records::list(state, org).await);
    let unresolved = need(
        before["counts"]["unresolved_transfers"]
            .as_u64()
            .ok_or("count"),
    );
    let sender:String=need(db::query_scalar("SELECT a.address FROM native_wallet_accounts a JOIN native_transfers t ON t.organization_id=a.organization_id AND t.wallet_id=a.id WHERE t.organization_id=$1 AND t.id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    let proof = json!({"network":original["network"],"transaction_id":original["transaction_id"],"sender":sender,"recipient":original["recipient"],"asset":"USDC","decimals":6,"amount_raw":"0","execution_outcome":"failed","position":100,"block_hash":"isolated-block-evidence","evidence_sha256":"a".repeat(64),"network_fee":{"unit":"wei","execution_raw":"600000000000","total_raw":null,"complete":false},"testnet":true,"finality":"single_provider_reported_finalized","independent_finality_certified":false,"ledger_credit_created":false,"billing_operation_created":false});
    for field in [
        "transaction_id",
        "network",
        "sender",
        "recipient",
        "asset",
        "amount_raw",
        "finality",
    ] {
        let mut changed = proof.clone();
        changed[field] = json!("different-original");
        assert!(
            transfers::retain_protocol_finality(state, org, id, changed)
                .await
                .is_err(),
            "{field}"
        );
    }
    assert!(
        transfers::retain_protocol_finality(state, Uuid::new_v4(), id, proof.clone())
            .await
            .is_err()
    );
    let (a, b) = tokio::join!(
        transfers::retain_protocol_finality(state, org, id, proof.clone()),
        transfers::retain_protocol_finality(state, org, id, proof.clone())
    );
    need(a);
    need(b);
    let after = need(transfers::list(state, org, Some(id)).await);
    let after = &after["transfers"][0];
    assert_eq!(after["state"], "finalized_failed");
    assert_eq!(after["execution_outcome"], "failed");
    assert_eq!(after["network_fee"]["total_raw"], Value::Null);
    assert_eq!(after["dispatch_attempts"], 1);
    assert_eq!(after["transaction_id"], original["transaction_id"]);
    assert_eq!(
        need(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2"
            )
            .bind(org)
            .bind(id)
            .fetch_one(&state.pool)
            .await
        ),
        0
    );
    assert_eq!(need(db::query_scalar::<_,i64>("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='transfer.failed_finalized_testnet'").bind(org).bind(id).fetch_one(&state.pool).await),1);
    let mut later = proof.clone();
    later["evidence_sha256"] = json!("b".repeat(64));
    // Re-reading a later head preserves the first original evidence document.
    need(transfers::retain_protocol_finality(state, org, id, later).await);
    let mut contradiction = proof.clone();
    contradiction["execution_outcome"] = json!("succeeded");
    contradiction["amount_raw"] = original["amount_raw"].clone();
    assert!(
        transfers::retain_protocol_finality(state, org, id, contradiction)
            .await
            .is_err()
    );
    assert!(transfers::cancel_unsigned(state, org, id).await.is_err());
    assert!(transfers::dispatch(state, org, id).await.is_err());
    for sql in [
        "UPDATE native_transfers SET state='signed' WHERE id=$1",
        "UPDATE native_transfers SET state='finalized' WHERE id=$1",
        "UPDATE native_transfers SET dispatch_attempts=0 WHERE id=$1",
        "UPDATE native_transfers SET finalized_evidence='{}' WHERE id=$1",
        "DELETE FROM native_transfers WHERE id=$1",
    ] {
        assert!(db::query(sql).bind(id).execute(&state.pool).await.is_err());
    }
    let records = need(records::list(state, org).await);
    assert_eq!(records["counts"]["failed_finalized_transfers"], 1);
    assert_eq!(records["counts"]["finalized_transfers"], 0);
    assert_eq!(records["counts"]["unresolved_transfers"], unresolved - 1);
}
