//! Original finalized fee enrichment. No signing, dispatch or billing collection.
use super::*;
use azums_providers::native::usdc::BaseFeeObservation;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage;
struct Claim {
    org: Uuid,
    id: Uuid,
    lease: Uuid,
}
async fn claim(state: &IdentityState, org: Uuid, id: Uuid, manual: bool) -> Result<Option<Claim>> {
    let lease = Uuid::new_v4();
    let accepted:Option<Uuid>=db::query_scalar("UPDATE native_transfer_fee_scheduling SET lease_id=$3,lease_until=clock_timestamp()+interval '90 seconds',attempts=attempts+1 WHERE organization_id=$1 AND transfer_id=$2 AND state='pending' AND next_check_at<=clock_timestamp() AND (attempts<8 OR $4) AND (lease_until IS NULL OR lease_until<=clock_timestamp()) RETURNING transfer_id").bind(org).bind(id).bind(lease).bind(manual).fetch_optional(&state.pool).await?;
    Ok(accepted.map(|id| Claim { org, id, lease }))
}
fn validate_fee(value: &Value) -> Result<()> {
    let fee = &value["network_fee"];
    if value["network"] != "base_sepolia"
        || value["independent_finality_certified"] != false
        || value["billing_collection_authorized"] != false
        || fee["unit"] != "wei"
        || fee["complete"] != true
        || fee["basis"] != "provider_receipt_and_block_bound_gas_price_oracle"
    {
        return Err(conflict("complete bound provider fee evidence required"));
    }
    let raw = |key: &str| fee[key].as_str().ok_or_else(internal);
    if azums_providers::balances::add_raw(
        &azums_providers::balances::add_raw(raw("execution_raw")?, raw("l1_raw")?).map_err(bad)?,
        raw("operator_raw")?,
    )
    .map_err(bad)?
        != raw("total_raw")?
    {
        return Err(conflict("native fee components do not reconcile"));
    }
    for hash in [
        value["evidence_sha256"].as_str(),
        fee["oracle_code_sha256"].as_str(),
    ] {
        if hash.is_none_or(|s| {
            s.len() != 64
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }) {
            return Err(bad("canonical fee evidence digests required"));
        }
    }
    Ok(())
}
async fn retain(state: &IdentityState, c: &Claim, proof: BaseFeeObservation) -> Result<bool> {
    retain_document(state, c, proof.document()).await
}
async fn retain_document(state: &IdentityState, c: &Claim, value: Value) -> Result<bool> {
    validate_fee(&value)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(c.org)
        .fetch_one(&mut *tx)
        .await?;
    let fenced:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfer_fee_scheduling WHERE organization_id=$1 AND transfer_id=$2 AND lease_id=$3 AND lease_until>clock_timestamp() AND state='pending' FOR UPDATE)").bind(c.org).bind(c.id).bind(c.lease).fetch_one(&mut *tx).await?;
    if !fenced {
        return Err(conflict("original fee observation lease is closed"));
    }
    let row=db::query("SELECT state,transaction_id,finalized_evidence FROM native_transfers WHERE organization_id=$1 AND id=$2 AND network='base_sepolia' FOR UPDATE").bind(c.org).bind(c.id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let original = decode(&row.try_get::<String, _>("finalized_evidence")?)?;
    if !matches!(
        row.try_get::<String, _>("state")?.as_str(),
        "finalized" | "finalized_failed"
    ) || value["transaction_id"] != row.try_get::<String, _>("transaction_id")?
        || value["block_hash"] != original["block_hash"]
        || value["block_number"] != original["position"]
    {
        return Err(conflict(
            "fee observation differs from original finalized transaction",
        ));
    }
    let latest:Option<String>=db::query_scalar("SELECT document FROM native_transfer_fee_observations WHERE organization_id=$1 AND transfer_id=$2 AND NOT conflict ORDER BY ordinal DESC LIMIT 1").bind(c.org).bind(c.id).fetch_optional(&mut *tx).await?;
    let previous = latest
        .as_deref()
        .map(decode)
        .transpose()?
        .map(|v| v["network_fee"].clone())
        .unwrap_or_else(|| original["network_fee"].clone());
    let conflict = previous["execution_raw"] != value["network_fee"]["execution_raw"]
        || previous["complete"] == true
            && ["l1_raw", "operator_raw", "total_raw"]
                .iter()
                .any(|k| previous[*k] != value["network_fee"][*k]);
    let raw = value.to_string();
    let digest = crypto::hash(&raw);
    let id = Uuid::new_v4();
    db::query("INSERT INTO native_transfer_fee_observations(id,organization_id,transfer_id,document,document_sha256,conflict) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(transfer_id,document_sha256) DO NOTHING").bind(id).bind(c.org).bind(c.id).bind(&raw).bind(digest).bind(conflict).execute(&mut *tx).await?;
    db::query("UPDATE native_transfer_fee_scheduling SET state=$4,lease_id=NULL,lease_until=NULL,last_result=$4 WHERE organization_id=$1 AND transfer_id=$2 AND lease_id=$3").bind(c.org).bind(c.id).bind(c.lease).bind(if conflict{"conflict"}else{"complete"}).execute(&mut *tx).await?;
    event(&mut tx,c.org,"transfer",c.id,if conflict{"transfer.fee_conflict"}else{"transfer.fee_observed"},json!({"id":id,"network_fee":value["network_fee"],"financial_outcome_changed":false,"billing_collection_authorized":false,"requires_review":conflict})).await?;
    tx.commit().await?;
    Ok(!conflict)
}
async fn defer(state: &IdentityState, c: &Claim) -> Result<()> {
    db::query("UPDATE native_transfer_fee_scheduling SET lease_id=NULL,lease_until=NULL,next_check_at=clock_timestamp()+interval '1 minute',last_result='provider_unavailable' WHERE organization_id=$1 AND transfer_id=$2 AND state='pending' AND lease_id=$3").bind(c.org).bind(c.id).bind(c.lease).execute(&state.pool).await?;
    Ok(())
}
async fn read(state: &IdentityState, c: &Claim) -> Result<BaseFeeObservation> {
    let (plan, signed, _) = transfers::signed_plan(state, c.org, c.id).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let observed = match plan {
        transfers::Plan::BaseSepolia(plan) => rpc.observe_base_usdc_fee(&plan, &signed).await,
        transfers::Plan::CctpBaseCall(plan) => {
            rpc.observe_retained_base_cctp_fee(&plan, &signed).await
        }
        _ => return Err(bad("Base original required for fee reconciliation")),
    };
    observed.map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "original fee evidence remains incomplete",
        )
    })
}
pub(super) async fn reconcile(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    body: Value,
) -> Result<Value> {
    if body != json!({}) {
        return Err(bad("fee reconciliation accepts no replacement evidence"));
    }
    let Some(c) = claim(state, org, id, true).await? else {
        return transfers::result(state, org, id).await;
    };
    match tokio::time::timeout(std::time::Duration::from_secs(30), read(state, &c)).await {
        Ok(Ok(proof)) => {
            if !retain(state, &c, proof).await? {
                return Err(conflict("original fee evidence requires review"));
            }
        }
        _ => {
            defer(state, &c).await?;
            return Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original fee evidence remains incomplete",
            ));
        }
    }
    transfers::result(state, org, id).await
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,transfer_id FROM native_transfer_fee_scheduling WHERE state='pending' AND attempts<8 AND next_check_at<=clock_timestamp() AND (lease_until IS NULL OR lease_until<=clock_timestamp()) ORDER BY next_check_at,transfer_id LIMIT 1").fetch_optional(&state.pool).await?;
    let Some((org, id)) = candidate else {
        return Ok(0);
    };
    let Some(c) = claim(state, org, id, false).await? else {
        return Ok(0);
    };
    match tokio::time::timeout(std::time::Duration::from_secs(30), read(state, &c)).await {
        Ok(Ok(proof)) => {
            let accepted = retain(state, &c, proof).await?;
            if accepted {
                Ok(1)
            } else {
                Err(conflict("original fee evidence requires review"))
            }
        }
        _ => {
            defer(state, &c).await?;
            Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fee provider evidence unavailable",
            ))
        }
    }
}
