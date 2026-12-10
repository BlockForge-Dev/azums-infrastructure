use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated sponsored dispatch: {e:?}"))
}
async fn claim(state: &IdentityState, org: Uuid, id: Uuid, c: &Capacity) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    check(&mut tx, state, org, id, c).await?;
    tx.commit().await?;
    Ok(())
}
pub(in crate::native_financial) async fn assert_fence(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    owner: &Value,
    allocation: &GasAllocation,
) {
    let (op, signed, _) = need(signing::signed(state, org, id).await);
    let p = Capacity {
        owner: owner.clone(),
        allocation: allocation.clone(),
        unsigned_sha: azums_providers::digest(&need(op.customer_signing_preimage())),
        operation_hash: signed.hash(),
    };
    let mut stale = p.clone();
    stale.owner["observed_at_epoch"] = json!(now() - 61);
    assert!(claim(state, org, id, &stale).await.is_err());
    let mut broke = p.clone();
    broke.owner["usdc_raw"] = json!("0");
    assert!(claim(state, org, id, &broke).await.is_err());
    let mut changed = p.clone();
    changed.owner["nonce"] = json!("1");
    assert!(claim(state, org, id, &changed).await.is_err());
    let mut changed = p.clone();
    changed.unsigned_sha = "11".repeat(32);
    assert!(claim(state, org, id, &changed).await.is_err());
    let mut revoked = p.clone();
    revoked.allocation.expires_at_epoch = now();
    assert!(claim(state, org, id, &revoked).await.is_err());
    let (a, b) = tokio::join!(claim(state, org, id, &p), claim(state, org, id, &p));
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    // Simulated process loss after the durable fence, before any provider call.
    need(db::query("UPDATE native_transfers SET state='unknown_outcome' WHERE id=$1 AND state='dispatching'").bind(id).execute(&state.pool).await);
    assert!(claim(state, org, id, &p).await.is_err());
    let held:(String,String)=need(db::query_as("SELECT principal_held::text,prefund_held::text FROM native_base_paymaster_liabilities WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(held, ("1000000".into(), "800000000000".into()));
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='transfer.original_operation_dispatch_admitted'").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    assert!(transfers::cancel_unsigned(state, org, id).await.is_err());
}
