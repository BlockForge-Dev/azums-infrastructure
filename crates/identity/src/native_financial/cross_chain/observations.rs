//! Accept typed original observations and their recovery material atomically.
use super::*;
use azums_providers::native::{
    VerifiedTransaction,
    cctp::{self, DestinationMint, SourceBurn},
};
#[cfg(test)]
pub(super) mod tests;

fn position(value: &Value) -> Result<Value> {
    if let Some(n) = value.as_u64().filter(|v| *v > 0) {
        return Ok(json!(n));
    }
    let raw = azums_base::raw_from_hex(value.as_str().ok_or_else(internal)?).map_err(bad)?;
    let n = raw
        .parse::<u64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(internal)?;
    Ok(json!(n))
}
fn envelope(row: &db::postgres::PgRow, facts: &Value, succeeded: bool) -> Result<Value> {
    let network: String = row.try_get("network")?;
    let evidence = if facts["evidence"].is_object() {
        &facts["evidence"]
    } else {
        facts
    };
    let (number, fee, rent, block) = if network == "solana_devnet" {
        (
            position(if evidence["slot"].is_null() {
                &evidence["position"]
            } else {
                &evidence["slot"]
            })?,
            evidence["execution_fee_lamports_raw"]
                .as_str()
                .or_else(|| evidence["network_fee"]["execution_raw"].as_str())
                .ok_or_else(internal)?
                .to_owned(),
            evidence["event_rent_lamports_raw"]
                .as_str()
                .or_else(|| evidence["rent_lamports_raw"].as_str())
                .unwrap_or("0")
                .to_owned(),
            Value::Null,
        )
    } else {
        (
            position(if evidence["block_number"].is_null() {
                &evidence["position"]
            } else {
                &evidence["block_number"]
            })?,
            evidence["execution_fee_wei_raw"]
                .as_str()
                .ok_or_else(internal)?
                .to_owned(),
            "0".into(),
            evidence["block_hash"].clone(),
        )
    };
    Ok(
        json!({"network":network,"asset":"USDC","decimals":6,"amount_raw":"0",
        "transaction_id":row.try_get::<String,_>("transaction_id")?,"sender":row.try_get::<String,_>("sender")?,
        "recipient":row.try_get::<String,_>("recipient")?,"position":number,"block_hash":block,
        "execution_outcome":if succeeded{"succeeded"}else{"failed"},
        "finality":"single_provider_reported_finalized","testnet":true,
        "network_fee":{"unit":if network=="solana_devnet"{"lamports"}else{"wei"},"execution_raw":fee,
            "total_raw":if network=="solana_devnet"{json!(fee)}else{Value::Null},"complete":network=="solana_devnet"},
        "rent_lamports_raw":rent,"cctp_observation":facts,"independent_finality_certified":false,
        "ledger_credit_created":false,"successful_financial_operations":0}),
    )
}
async fn row(state: &IdentityState, org: Uuid, id: Uuid) -> Result<db::postgres::PgRow> {
    db::query("SELECT t.*,a.address AS sender,w.amount_raw::text AS parent_amount,w.max_protocol_fee_raw::text AS parent_maximum,w.source_network AS parent_source,w.destination_network AS parent_destination,w.source_wallet_id,w.destination_wallet_id FROM native_transfers t JOIN native_cctp_workflows w ON w.organization_id=t.organization_id AND w.id=t.cctp_workflow_id JOIN native_wallet_accounts a ON a.organization_id=t.organization_id AND a.id=t.wallet_id WHERE t.organization_id=$1 AND t.id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)
}
async fn accept_source(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    row: &db::postgres::PgRow,
    proof: &SourceBurn,
) -> Result<()> {
    let parent: Uuid = row.try_get("cctp_workflow_id")?;
    let message = proof.message();
    let maximum = u64::from_be_bytes(
        message.bytes()[304..312]
            .try_into()
            .map_err(|_| internal())?,
    )
    .to_string();
    if row.try_get::<String, _>("kind")? != "cctp_burn"
        || row.try_get::<Uuid, _>("wallet_id")? != row.try_get::<Uuid, _>("source_wallet_id")?
        || message.amount_raw().map_err(bad)? != row.try_get::<String, _>("parent_amount")?
        || maximum != row.try_get::<String, _>("parent_maximum")?
        || serde_json::to_value(message.source_network()).map_err(|_| internal())?
            != row.try_get::<String, _>("parent_source")?
        || serde_json::to_value(message.destination_network()).map_err(|_| internal())?
            != row.try_get::<String, _>("parent_destination")?
        || proof.transaction_id() != row.try_get::<String, _>("transaction_id")?
    {
        return Err(conflict(
            "accepted source differs from its original cross-chain parent",
        ));
    }
    let context = SourceArchiveContext {
        environment: state.config.environment.clone(),
        organization_id: org,
        workflow_id: parent,
        source_transfer_id: id,
        source_network: message.source_network(),
        source_transaction_id: proof.transaction_id().into(),
    };
    let archive = proof
        .archive(&state.config.identity_key, &context)
        .map_err(bad)?;
    let archive = serde_json::to_string(&archive).map_err(|_| internal())?;
    let facts = proof.document();
    let document = facts.to_string();
    let mut tx = state.pool.begin().await?;
    transfers::retain_finalized_in(&mut tx, org, id, envelope(row, &facts, true)?).await?;
    db::query("INSERT INTO native_cctp_source_archives(organization_id,workflow_id,source_transfer_id,source_network,source_transaction_id,source_document,source_document_sha256,archive_document,archive_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(source_transfer_id) DO NOTHING").bind(org).bind(parent).bind(id).bind(row.try_get::<String,_>("network")?).bind(proof.transaction_id()).bind(&document).bind(crypto::hash(&document)).bind(&archive).bind(crypto::hash(&archive)).execute(&mut *tx).await?;
    let stored:String=db::query_scalar("SELECT source_document FROM native_cctp_source_archives WHERE organization_id=$1 AND source_transfer_id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if decode(&stored)? != facts {
        return Err(conflict("original accepted source cannot be replaced"));
    }
    tx.commit().await?;
    Ok(())
}
async fn accept_mint(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    row: &db::postgres::PgRow,
    proof: &DestinationMint,
) -> Result<()> {
    if row.try_get::<String, _>("kind")? != "cctp_mint"
        || row.try_get::<Uuid, _>("wallet_id")?
            != row.try_get::<Uuid, _>("destination_wallet_id")?
    {
        return Err(conflict("original destination parent differs"));
    }
    let parent: Uuid = row.try_get("cctp_workflow_id")?;
    let a = db::query(
        "SELECT * FROM native_cctp_source_archives WHERE organization_id=$1 AND workflow_id=$2",
    )
    .bind(org)
    .bind(parent)
    .fetch_one(&state.pool)
    .await?;
    let context = SourceArchiveContext {
        environment: state.config.environment.clone(),
        organization_id: org,
        workflow_id: parent,
        source_transfer_id: a.try_get("source_transfer_id")?,
        source_network: serde_json::from_value(json!(a.try_get::<String, _>("source_network")?))
            .map_err(|_| internal())?,
        source_transaction_id: a.try_get("source_transaction_id")?,
    };
    let archive: SourceArchive = serde_json::from_str(&a.try_get::<String, _>("archive_document")?)
        .map_err(|_| internal())?;
    let original = archive
        .open(&state.config.identity_key, &context)
        .map_err(|_| conflict("original source recovery requires review"))?;
    let completion = proof.bind_source(original.original()).map_err(bad)?;
    if completion["amount_raw"] != row.try_get::<String, _>("parent_amount")? {
        return Err(conflict(
            "destination principal differs from original parent",
        ));
    }
    retain_mint(
        state,
        org,
        id,
        row,
        context.source_transfer_id,
        proof.document(),
        completion,
    )
    .await
}
// Private projection of a typed original mint. Tests may exercise the storage
// transaction directly; no external route accepts settlement facts.
async fn retain_mint(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    row: &db::postgres::PgRow,
    source_id: Uuid,
    facts: Value,
    completion: Value,
) -> Result<()> {
    let parent: Uuid = row.try_get("cctp_workflow_id")?;
    let document = completion.to_string();
    let mut tx = state.pool.begin().await?;
    transfers::retain_finalized_in(&mut tx, org, id, envelope(row, &facts, true)?).await?;
    let inserted = db::query("INSERT INTO native_cctp_completions(organization_id,workflow_id,source_transfer_id,destination_transfer_id,net_amount_raw,protocol_fee_raw,document,document_sha256) VALUES($1,$2,$3,$4,$5::numeric,$6::numeric,$7,$8) ON CONFLICT(workflow_id) DO NOTHING").bind(org).bind(parent).bind(source_id).bind(id).bind(completion["net_amount_raw"].as_str().ok_or_else(internal)?).bind(completion["protocol_fee_raw"].as_str().ok_or_else(internal)?).bind(&document).bind(crypto::hash(&document)).execute(&mut *tx).await?;
    let stored: String = db::query_scalar(
        "SELECT document FROM native_cctp_completions WHERE organization_id=$1 AND workflow_id=$2",
    )
    .bind(org)
    .bind(parent)
    .fetch_one(&mut *tx)
    .await?;
    if decode(&stored)? != completion {
        return Err(conflict("completed original parent cannot be replaced"));
    }
    if inserted.rows_affected() == 1 {
        event(
            &mut tx,
            org,
            "cross_chain",
            parent,
            "cross_chain.completed_testnet",
            completion,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
pub(in crate::native_financial) async fn reconcile_original(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    plan: &transfers::Plan,
    signed: &VerifiedTransaction,
) -> Result<Value> {
    let row = row(state, org, id).await?;
    if matches!(
        row.try_get::<String, _>("state")?.as_str(),
        "finalized" | "finalized_failed"
    ) {
        return transfers::result(state, org, id).await;
    }
    let rpc = native_wallets::alchemy(&state.config)?;
    let observed = match plan {
        transfers::Plan::CctpSolanaBurn(original) => match rpc
            .observe_solana_cctp_source_original(original, signed)
            .await
            .map_err(|_| conflict("original source remains uncertain"))?
        {
            cctp::SolanaCallObservation::Burn(proof) => {
                accept_source(state, org, id, &row, &proof).await?;
                None
            }
            cctp::SolanaCallObservation::Failed(proof) => Some((proof.document(), false)),
            _ => return Err(conflict("source observation type differs")),
        },
        transfers::Plan::CctpBaseCall(original) => match rpc
            .observe_retained_base_cctp_original(original, signed)
            .await
            .map_err(|_| conflict("original Base leg remains uncertain"))?
        {
            cctp::BaseCallObservation::Approval(proof) => Some((proof.document(), true)),
            cctp::BaseCallObservation::Burn(proof) => {
                accept_source(state, org, id, &row, &proof).await?;
                None
            }
            cctp::BaseCallObservation::Mint(proof) => {
                accept_mint(state, org, id, &row, &proof).await?;
                None
            }
            cctp::BaseCallObservation::Failed(proof) => Some((proof.document(), false)),
        },
        _ => return Err(conflict("exact original cross-chain leg required")),
    };
    if let Some((facts, succeeded)) = observed {
        if succeeded && row.try_get::<String, _>("kind")? != "cctp_approval" {
            return Err(conflict("approval observation cannot settle another leg"));
        }
        let mut tx = state.pool.begin().await?;
        transfers::retain_finalized_in(&mut tx, org, id, envelope(&row, &facts, succeeded)?)
            .await?;
        tx.commit().await?;
    }
    transfers::result(state, org, id).await
}
