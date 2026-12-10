//! Test-only acceptance of signed simulated screening, never AnChain clearance.
use super::*;
use azums_providers::local_lab::screening::{Scope, Signed};
#[allow(clippy::too_many_arguments)]
pub(crate) async fn prepare(
    state: &IdentityState,
    org: Uuid,
    wallet: Uuid,
    network: &str,
    recipient: &str,
    asset: &str,
    amount: &str,
    reference: &str,
) -> Result<()> {
    if !active() {
        return Ok(());
    }
    let intent = crypto::hash(
        &json!([org, wallet, network, recipient, asset, amount, reference]).to_string(),
    );
    let id = Uuid::new_v4();
    let inserted=db::query("INSERT INTO native_local_screen_requests(id,organization_id,wallet_id,network,recipient,asset,amount_raw,intent_sha256) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8) ON CONFLICT(organization_id,intent_sha256) DO NOTHING").bind(id).bind(org).bind(wallet).bind(network).bind(recipient).bind(asset).bind(amount).bind(&intent).execute(&state.pool).await?.rows_affected()==1;
    if inserted {
        let endpoint = CONTEXT.with(|c| c.endpoint.clone());
        let scope = Scope {
            request_id: id,
            organization_id: org,
            wallet_id: wallet,
            network: network.into(),
            recipient: recipient.into(),
            asset: asset.into(),
            amount_raw: amount.into(),
        };
        let public = super::server::screen_public();
        let received = endpoint
            .screen(serde_json::to_value(&scope).map_err(|_| internal())?)
            .await;
        let document = received
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_else(|_| "{\"result\":\"unavailable\"}".into());
        let signed = received
            .ok()
            .and_then(|v| serde_json::from_value::<Signed>(v).ok());
        let decision = signed
            .as_ref()
            .and_then(|s| s.verify(&scope, &public, now()).ok())
            .unwrap_or("unknown");
        let expiry = if decision == "unknown" {
            0
        } else {
            signed.as_ref().map_or(0, |s| s.expires_epoch)
        };
        db::query("INSERT INTO native_local_screen_results(request_id,decision,document,document_sha256,verified_key_sha256,expires_epoch) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(decision).bind(&document).bind(crypto::hash(&document)).bind(azums_providers::digest(&public)).bind(expiry as i64).execute(&state.pool).await?;
    }
    let allowed:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_local_screen_requests q JOIN native_local_screen_results r ON r.request_id=q.id WHERE q.organization_id=$1 AND q.intent_sha256=$2 AND r.decision='clear' AND r.expires_epoch>extract(epoch FROM clock_timestamp()))").bind(org).bind(intent).fetch_one(&state.pool).await?;
    if !allowed {
        return Err(denied(
            "isolated screening requires a fresh accepted result",
        ));
    }
    Ok(())
}
pub(crate) async fn check(
    tx: &mut PgConnection,
    org: Uuid,
    wallet: Uuid,
    recipient: &str,
    asset: &str,
    amount: &str,
) -> Result<()> {
    if !active() {
        return Ok(());
    }
    let allowed:bool=db::query_scalar("SELECT coalesce((SELECT r.decision='clear' AND r.expires_epoch>extract(epoch FROM clock_timestamp()) FROM native_local_screen_requests q JOIN native_local_screen_results r ON r.request_id=q.id WHERE q.organization_id=$1 AND q.wallet_id=$2 AND q.recipient=$3 AND q.asset=$4 AND q.amount_raw=$5::numeric ORDER BY q.created_at DESC,q.id DESC LIMIT 1),false)").bind(org).bind(wallet).bind(recipient).bind(asset).bind(amount).fetch_one(tx).await?;
    if allowed {
        Ok(())
    } else {
        Err(denied("isolated screening is held, expired or unavailable"))
    }
}
pub(crate) async fn original(tx: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    if !active() {
        return Ok(());
    }
    let (wallet,recipient,asset,amount):(Uuid,String,String,String)=db::query_as("SELECT wallet_id,recipient,asset,amount_raw::text FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    check(tx, org, wallet, &recipient, &asset, &amount).await
}
