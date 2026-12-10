use super::*;
use azums_providers::native::paymaster::UserOperationObservation;

async fn retain(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    proof: UserOperationObservation,
) -> Result<()> {
    retain_document(state, org, id, proof.document()).await
}
// Private projection only. A browser or webhook never supplies these facts.
async fn retain_document(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    document: Value,
) -> Result<()> {
    let position = document["position"]
        .as_str()
        .and_then(|s| {
            s.parse::<u64>()
                .ok()
                .filter(|v| *v > 0 && v.to_string() == s)
        })
        .ok_or_else(|| conflict("original operation inclusion is incomplete"))?;
    if document["network"] != "base_sepolia"
        || document["asset"] != "USDC"
        || document["decimals"] != 6
        || document["entry_point_paymaster_charge_verified"] != true
        || document["finality"] != "single_provider_reported_finalized"
        || document["independent_finality_certified"] != false
        || document["testnet"] != true
    {
        return Err(conflict(
            "exact original finalized operation evidence required",
        ));
    }
    let hash = document["user_operation_hash"]
        .as_str()
        .ok_or_else(internal)?;
    let cost = document["actual_paymaster_cost_wei"]
        .as_str()
        .ok_or_else(internal)?;
    let envelope = json!({"network":"base_sepolia","asset":"USDC","decimals":6,"transaction_id":hash,
        "sender":document["account"],"recipient":document["recipient"],"amount_raw":document["amount_raw"],
        "position":position,"block_hash":document["block_hash"],"execution_outcome":document["execution_outcome"],
        "finality":"single_provider_reported_finalized","testnet":true,
        "network_fee":{"unit":"wei","execution_raw":cost,"total_raw":null,"complete":false,"fee_payer":document["paymaster"],"customer_debit_raw":"0","basis":"entrypoint_operation_charge_not_complete_provider_invoice"},
        "rent_lamports_raw":"0","user_operation_observation":document,"evidence_sha256":document["evidence_sha256"],
        "execution_model":"user_operation","bundle_transaction_id":document["bundle_transaction_id"],
        "independent_finality_certified":false,"ledger_credit_created":false});
    let mut tx = state.pool.begin().await?;
    transfers::retain_finalized_in(&mut tx, org, id, envelope).await?;
    let expected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND id=$2 AND base_smart_account_id IS NOT NULL AND transaction_id=$3)").bind(org).bind(id).bind(hash).fetch_one(&mut *tx).await?;
    if !expected {
        return Err(conflict("original operation identity differs"));
    }
    // Concurrent observations may have different as-of finality snapshots. Keep
    // the first accepted original document and its cost; never rewrite evidence.
    let original:String=db::query_scalar("SELECT (finalized_evidence::jsonb->'user_operation_observation')::text FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    let original = decode(&original)?;
    let cost = original["actual_paymaster_cost_wei"]
        .as_str()
        .ok_or_else(internal)?;
    let stored_document = original.to_string();
    let inserted=db::query("INSERT INTO native_base_paymaster_costs(organization_id,transfer_id,user_operation_hash,actual_entrypoint_cost_wei,document,document_sha256) VALUES($1,$2,$3,$4::numeric,$5,$6) ON CONFLICT(transfer_id) DO NOTHING").bind(org).bind(id).bind(hash).bind(cost).bind(&stored_document).bind(crypto::hash(&stored_document)).execute(&mut *tx).await?;
    if inserted.rows_affected() == 1 {
        event(&mut tx,org,"gas",id,"gas.original_operation_cost_observed",json!({"transfer_id":id,"user_operation_hash":hash,"actual_entrypoint_cost_wei":cost,"provider_invoice_verified":false,"customer_collection_authorized":false})).await?;
    }
    tx.commit().await?;
    Ok(())
}
pub(in crate::native_financial) async fn reconcile(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<Value> {
    let status:String=db::query_scalar("SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2 AND base_smart_account_id IS NOT NULL").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if matches!(status.as_str(), "finalized" | "finalized_failed") {
        return transfers::result(state, org, id).await;
    }
    let original = signing::original(state, org, id).await?;
    let observation = native_wallets::alchemy(&state.config)?
        .observe_base_user_operation(&original)
        .await
        .map_err(|_| conflict("the original operation remains uncertain"))?
        .ok_or_else(|| conflict("the original operation has no verified receipt yet"))?;
    retain(state, org, id, observation).await?;
    transfers::result(state, org, id).await
}

#[cfg(test)]
pub(super) mod tests;
