//! Shared durable fence with isolated original-mint capacity. No submission.
use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated destination dispatch: {e:?}"))
}
async fn claim(state: &IdentityState, org: Uuid, id: Uuid, p: &MintDispatch) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    request_admission(&mut tx, state, org, id).await?;
    check_destination(&mut tx, org, id, p).await?;
    transfers::claim_dispatch(&mut tx, org, id).await?;
    tx.commit().await?;
    Ok(())
}
pub(in crate::native_financial::cross_chain::mint) async fn assert_destination_dispatch(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
    p: &Prepared,
) {
    let row = need(super::super::parent(state, org, parent).await);
    let proof = MintDispatch {
        parent,
        destination: need(row.try_get("destination_wallet_id")),
        owner: need(row.try_get("destination_address")),
        unsigned_sha: azums_providers::digest(&need(p.plan.unsigned())),
        message_sha: need(row.try_get("message_sha256")),
        document: p.document.clone(),
        balances: p.balances.clone(),
        original: match &p.plan {
            transfers::Plan::CctpBaseCall(v) => v.clone(),
            _ => panic!("test original"),
        },
    };
    let mut stale = proof.clone();
    stale.document["observed_at_epoch"] = json!(now() - 61);
    assert!(claim(state, org, p.id, &stale).await.is_err());
    let mut broke = proof.clone();
    broke.balances["assets"][1]["raw"] = json!("999999999999");
    assert!(claim(state, org, p.id, &broke).await.is_err());
    let mut expensive = proof.clone();
    expensive.document["fee_quote"]["l1_estimate_raw"] = json!("1000000000000");
    expensive.document["fee_quote"]["total_estimate_raw"] = json!("1000000500020");
    assert!(claim(state, org, p.id, &expensive).await.is_err());
    let attempts: i32 = need(
        db::query_scalar("SELECT dispatch_attempts FROM native_transfers WHERE id=$1")
            .bind(p.id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(attempts, 0);
    let (a, b) = tokio::join!(
        claim(state, org, p.id, &proof),
        claim(state, org, p.id, &proof)
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    need(db::query("UPDATE native_transfers SET state='unknown_outcome' WHERE id=$1 AND state='dispatching'").bind(p.id).execute(&state.pool).await);
    assert!(claim(state, org, p.id, &proof).await.is_err());
    let stage = need(list(state, org, Some(parent)).await);
    assert_eq!(stage["workflows"][0]["stage"], "destination_unknown");
    assert_eq!(stage["summary"]["completed_net_raw"], "0");
    let held: String = need(
        db::query_scalar(
            "SELECT destination_fee_held::text FROM native_cctp_reservations WHERE id=$1",
        )
        .bind(parent)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(held, "1000000000000");
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='cross_chain.destination_dispatch_admitted'").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    assert!(transfers::cancel_unsigned(state, org, p.id).await.is_err());
}
