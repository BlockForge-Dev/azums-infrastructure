//! The real parent checks and common dispatch fence, with isolated projections.
//! No external submission is executed; an admitted original stays uncertain.
use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated source dispatch: {e:?}"))
}

async fn claim(state: &IdentityState, org: Uuid, id: Uuid, proof: &SourceDispatch) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    check_source(&mut tx, org, id, proof).await?;
    transfers::claim_dispatch(&mut tx, org, id).await?;
    tx.commit().await?;
    Ok(())
}
pub(in crate::native_financial) async fn assert_source_dispatch(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
    id: Uuid,
    plan: &SolanaCctpBurn,
    signature: transfers::Signature,
) {
    let (source, destination): (Uuid, Uuid) = need(
        db::query_as(
            "SELECT source_wallet_id,destination_wallet_id FROM native_cctp_workflows WHERE id=$1",
        )
        .bind(parent)
        .fetch_one(&state.pool)
        .await,
    );
    let mut source_document = need(plan.document());
    source_document["observed_at_epoch"] = json!(now());
    source_document["source_costs"] =
        json!({"network_fee_lamports":"10000","event_account_rent_lamports":"3000000"});
    source_document["genuine_provider_acceptance"] = json!(false);
    let destination_document = json!({"network":"base_sepolia","owner":plan.base_mint_recipient,"amount_raw":plan.amount_raw,"native_budget_wei":"1000000000000","native_balance_wei":"1000000000000","observed_at_epoch":now(),"genuine_provider_acceptance":false});
    let (s, d) = (
        source_document.to_string(),
        destination_document.to_string(),
    );
    need(db::query("INSERT INTO native_cctp_preparations(organization_id,workflow_id,source_transfer_id,network_fee_budget_lamports,event_rent_budget_lamports,source_document,source_sha256,destination_document,destination_sha256,destination_fee_risk_acknowledged) VALUES($1,$2,$3,1000000,5000000,$4,$5,$6,$7,true)").bind(org).bind(parent).bind(id).bind(&s).bind(crypto::hash(&s)).bind(&d).bind(crypto::hash(&d)).execute(&state.pool).await);
    need(transfers::accept_signature(state, org, id, signature).await);
    let proof = SourceDispatch {
        parent,
        source,
        destination,
        owner: plan.owner.clone(),
        recipient: plan.base_mint_recipient.clone(),
        amount: plan.amount_raw.clone(),
        max_protocol_fee: plan.max_protocol_fee_raw.clone(),
        network_budget: 1_000_000,
        rent_budget: 5_000_000,
        destination_budget: "1000000000000".into(),
        unsigned_sha: azums_providers::digest(&need(plan.message())),
        source_document,
        destination_document,
    };
    for (pointer, value) in [
        ("/observed_at_epoch", json!(now() - 61)),
        ("/unsigned_sha256", json!("00".repeat(32))),
        ("/source_costs/network_fee_lamports", json!("1000001")),
        (
            "/source_costs/event_account_rent_lamports",
            json!("5000001"),
        ),
    ] {
        let mut changed = proof.clone();
        *changed
            .source_document
            .pointer_mut(pointer)
            .unwrap_or_else(|| panic!("test pointer")) = value;
        assert!(claim(state, org, id, &changed).await.is_err());
    }
    let mut broke = proof.clone();
    broke.destination_document["native_balance_wei"] = json!("999999999999");
    assert!(claim(state, org, id, &broke).await.is_err());
    let before: (i32, i32, String) = need(
        db::query_as(
            "SELECT signing_attempts,dispatch_attempts,state FROM native_transfers WHERE id=$1",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(before, (1, 0, "signed".into()));
    let (one, two) = tokio::join!(claim(state, org, id, &proof), claim(state, org, id, &proof));
    assert_eq!(usize::from(one.is_ok()) + usize::from(two.is_ok()), 1);
    let after: (i32, i32, String) = need(
        db::query_as(
            "SELECT signing_attempts,dispatch_attempts,state FROM native_transfers WHERE id=$1",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(after, (1, 1, "dispatching".into()));
    // Loss of the process after this commit is a possible effect, not retry authority.
    need(db::query("UPDATE native_transfers SET state='unknown_outcome' WHERE id=$1 AND state='dispatching'").bind(id).execute(&state.pool).await);
    assert!(claim(state, org, id, &proof).await.is_err());
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='cross_chain.source_dispatch_admitted'").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    let held:(String,String,String)=need(db::query_as("SELECT principal_held::text,source_fee_held::text,destination_fee_held::text FROM native_cctp_reservations WHERE id=$1").bind(parent).fetch_one(&state.pool).await);
    assert_eq!(
        held,
        ("1000000".into(), "6000000".into(), "1000000000000".into())
    );
    assert!(transfers::cancel_unsigned(state, org, id).await.is_err());
}
