//! Customer-controlled destination bindings, sharing the original transfer fence.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    wallet_id: Uuid,
    label: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sweep {
    #[serde(default)]
    asset: Option<assets::SolanaAsset>,
    source_wallet_id: Uuid,
    #[serde(default)]
    fee_sponsorship_requested: bool,
    merchant_reference: String,
    amount_raw: String,
    max_fee_raw: String,
    source_token_account: Option<String>,
    destination_token_account: Option<String>,
}
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',t.id,'wallet_id',t.wallet_id,'label',t.label,'network',a.network,'address',a.address,'control_state',e.state,'created_at',t.created_at)::text FROM native_treasury_destinations t JOIN native_wallet_accounts a ON a.id=t.wallet_id AND a.organization_id=t.organization_id JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE t.organization_id=$1 ORDER BY t.created_at DESC,t.id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"destinations":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"limit":100,"real_money_enabled":false}),
    )
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Create = parse(body)?;
    let label = text(&input.label, 80)?;
    wallet_control(state, org, input.wallet_id).await?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let id = Uuid::new_v4();
    db::query("INSERT INTO native_treasury_destinations(id,organization_id,wallet_id,label,created_by) VALUES($1,$2,$3,$4,$5) ON CONFLICT(organization_id,wallet_id) DO NOTHING").bind(id).bind(org).bind(input.wallet_id).bind(label).bind(user).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.treasury_destination_reviewed",
        input.wallet_id,
        request,
        json!({"customer_control_verified":true,"signing_authority_granted":false}),
    )
    .await?;
    tx.commit().await?;
    list(state, org).await
}
pub(super) async fn control(
    state: &IdentityState,
    org: Uuid,
    network: &str,
    recipient: &str,
) -> Result<()> {
    let wallet:Uuid=db::query_scalar("SELECT t.wallet_id FROM native_treasury_destinations t JOIN native_wallet_accounts a ON a.organization_id=t.organization_id AND a.id=t.wallet_id WHERE t.organization_id=$1 AND a.network=$2 AND CASE WHEN a.network='base_sepolia' THEN lower(a.address)=lower($3) ELSE a.address=$3 END").bind(org).bind(network).bind(recipient).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    wallet_control(state, org, wallet).await?;
    Ok(())
}
pub(super) async fn sweep(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    h: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let input: Sweep = parse(body)?;
    let (wallet,network,recipient):(Uuid,String,String)=db::query_as("SELECT t.wallet_id,a.network,a.address FROM native_treasury_destinations t JOIN native_wallet_accounts a ON a.organization_id=t.organization_id AND a.id=t.wallet_id WHERE t.organization_id=$1 AND t.id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if input.source_wallet_id == wallet {
        return Err(bad("treasury source and destination must differ"));
    }
    let source: String = db::query_scalar(
        "SELECT network FROM native_wallet_accounts WHERE organization_id=$1 AND id=$2",
    )
    .bind(org)
    .bind(input.source_wallet_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(missing)?;
    if source != network {
        return Err(bad("treasury sweep must stay on the same network"));
    }
    let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND idempotency_hash=$2)").bind(org).bind(key(h)?).fetch_one(&state.pool).await?;
    if !existing {
        control(state, org, &network, &recipient).await?;
    }
    let mut body = json!({"wallet_id":input.source_wallet_id,"merchant_reference":input.merchant_reference,"recipient":recipient,"amount_raw":input.amount_raw,"max_fee_raw":input.max_fee_raw,"fee_sponsorship_requested":input.fee_sponsorship_requested,"source_token_account":input.source_token_account,"destination_token_account":input.destination_token_account});
    if let Some(asset) = input.asset {
        body["asset"] = json!(asset);
    }
    transfers::create(state, org, user, h, body, "treasury").await
}
