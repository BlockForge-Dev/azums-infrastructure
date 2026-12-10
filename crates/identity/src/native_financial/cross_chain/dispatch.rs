//! Parent-bound original dispatch checks; the common native fence does submission.
use super::*;
use azums_providers::native::cctp::SolanaCctpBurn;

pub(in crate::native_financial) fn enabled() -> bool {
    transfers::dispatch_enabled()
        && std::env::var("AZUMS_NATIVE_CCTP_EXECUTION_ENABLED").as_deref() == Ok("true")
}
#[derive(Clone)]
pub(in crate::native_financial) struct SourceDispatch {
    parent: Uuid,
    source: Uuid,
    destination: Uuid,
    owner: String,
    recipient: String,
    amount: String,
    max_protocol_fee: String,
    network_budget: u64,
    rent_budget: u64,
    destination_budget: String,
    unsigned_sha: String,
    source_document: Value,
    destination_document: Value,
}
impl SourceDispatch {
    fn validate(&self) -> Result<()> {
        for document in [&self.source_document, &self.destination_document] {
            let at = document["observed_at_epoch"]
                .as_u64()
                .ok_or_else(internal)?;
            if at > now() || now() - at > 60 {
                return Err(conflict(
                    "source dispatch capacity expired; nothing submitted",
                ));
            }
        }
        if self.source_document["unsigned_sha256"] != self.unsigned_sha
            || self.destination_document["network"] != "base_sepolia"
            || self.destination_document["owner"]
                .as_str()
                .is_none_or(|v| !v.eq_ignore_ascii_case(&self.recipient))
            || self.destination_document["amount_raw"] != self.amount
            || self.destination_document["native_budget_wei"] != self.destination_budget
            || self.fee()? > u128::from(self.network_budget)
            || self.rent()? > u128::from(self.rent_budget)
        {
            return Err(conflict(
                "exact original dispatch capacity differs or exceeds its budget",
            ));
        }
        Ok(())
    }
    pub(in crate::native_financial) fn fee(&self) -> Result<u128> {
        self.source_document["source_costs"]["network_fee_lamports"]
            .as_str()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0)
            .ok_or_else(internal)
    }
    fn rent(&self) -> Result<u128> {
        self.source_document["source_costs"]["event_account_rent_lamports"]
            .as_str()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0)
            .ok_or_else(internal)
    }
}
pub(in crate::native_financial) async fn prepare_source(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    original: &SolanaCctpBurn,
) -> Result<SourceDispatch> {
    if !enabled() {
        return Err(denied(
            "cross-chain execution requires separate operator activation",
        ));
    }
    let r=db::query("SELECT w.id,w.source_wallet_id,w.destination_wallet_id,w.amount_raw::text,w.max_protocol_fee_raw::text,w.destination_fee_budget_raw::text,a.network_fee_budget_lamports,a.event_rent_budget_lamports FROM native_cctp_workflows w JOIN native_cctp_preparations a ON a.organization_id=w.organization_id AND a.workflow_id=w.id WHERE w.organization_id=$1 AND a.source_transfer_id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let recipient = wallet_control(state, org, r.try_get("destination_wallet_id")?).await?;
    if recipient["network"] != "base_sepolia"
        || recipient["address"]
            .as_str()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&original.base_mint_recipient))
        || original
            .base_destination_caller
            .as_deref()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&original.base_mint_recipient))
    {
        return Err(denied(
            "customer destination control differs from the original burn",
        ));
    }
    let rpc = native_wallets::alchemy(&state.config)?;
    let amount: String = r.try_get("amount_raw")?;
    let destination_budget: String = r.try_get("destination_fee_budget_raw")?;
    let destination = rpc
        .preflight_base_cctp_destination(
            &original.base_mint_recipient,
            &amount,
            &destination_budget,
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "destination capacity unavailable; nothing submitted",
            )
        })?;
    let network_budget = u64::try_from(r.try_get::<i64, _>("network_fee_budget_lamports")?)
        .map_err(|_| internal())?;
    let rent_budget = u64::try_from(r.try_get::<i64, _>("event_rent_budget_lamports")?)
        .map_err(|_| internal())?;
    let source = rpc
        .recheck_solana_cctp_burn(original, network_budget, rent_budget)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original source capacity unavailable; nothing submitted",
            )
        })?;
    source.validate(now()).map_err(bad)?;
    destination
        .validate(
            &original.base_mint_recipient,
            &amount,
            &destination_budget,
            now(),
        )
        .map_err(bad)?;
    let proof = SourceDispatch {
        parent: r.try_get("id")?,
        source: r.try_get("source_wallet_id")?,
        destination: r.try_get("destination_wallet_id")?,
        owner: original.owner.clone(),
        recipient: original.base_mint_recipient.clone(),
        amount,
        max_protocol_fee: r.try_get("max_protocol_fee_raw")?,
        network_budget,
        rent_budget,
        destination_budget,
        unsigned_sha: azums_providers::digest(&original.message().map_err(bad)?),
        source_document: source.document().map_err(bad)?,
        destination_document: destination.document(),
    };
    proof.validate()?;
    Ok(proof)
}
pub(in crate::native_financial) async fn check_source(
    tx: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    proof: &SourceDispatch,
) -> Result<()> {
    proof.validate()?;
    let bound:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_cctp_reservations w JOIN native_transfers t ON t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id JOIN native_cctp_preparations a ON a.organization_id=w.organization_id AND a.workflow_id=w.id WHERE w.organization_id=$1 AND w.id=$2 AND t.id=$3 AND a.source_transfer_id=t.id AND w.source_wallet_id=$4 AND w.destination_wallet_id=$5 AND t.wallet_id=w.source_wallet_id AND t.kind='cctp_burn' AND t.network='solana_devnet' AND w.destination_network='base_sepolia' AND w.amount_raw=$6::numeric AND w.max_protocol_fee_raw=$7::numeric AND NOT w.closed_before_burn AND NOT w.completed AND NOT w.source_failed AND NOT w.source_burned AND NOT w.fee_budget_exceeded AND t.state='signed' AND t.dispatch_attempts=0 AND w.source_authorization_expires_at>clock_timestamp() AND a.network_fee_budget_lamports=$8 AND a.event_rent_budget_lamports=$9 AND w.destination_fee_budget_raw=$10::numeric AND w.source_fee_held>=$11::numeric AND encode(sha256(decode(t.unsigned_hex,'hex')),'hex')=$12)").bind(org).bind(proof.parent).bind(id).bind(proof.source).bind(proof.destination).bind(&proof.amount).bind(&proof.max_protocol_fee).bind(proof.network_budget as i64).bind(proof.rent_budget as i64).bind(&proof.destination_budget).bind((proof.fee()?+proof.rent()?).to_string()).bind(&proof.unsigned_sha).fetch_one(&mut *tx).await?;
    if !bound {
        return Err(conflict(
            "original cross-chain source is closed or requires recovery",
        ));
    }
    let destination_balance = proof.destination_document["native_balance_wei"]
        .as_str()
        .ok_or_else(internal)?;
    let covered:bool=db::query_scalar("SELECT COALESCE((SELECT sum(native_raw) FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2),0)<=$3::numeric").bind(org).bind(proof.destination).bind(destination_balance).fetch_one(&mut *tx).await?;
    if !covered {
        return Err(denied(
            "fresh destination ETH does not cover retained reservations",
        ));
    }
    for (wallet, network, address) in [
        (proof.source, "solana_devnet", proof.owner.as_str()),
        (proof.destination, "base_sepolia", proof.recipient.as_str()),
    ] {
        let connected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.organization_id=$1 AND a.id=$2 AND a.network=$3 AND (CASE WHEN a.network='base_sepolia' THEN lower(a.address)=lower($4) ELSE a.address=$4 END) AND a.environment='staging' AND e.state='connected' FOR UPDATE OF a,e)").bind(org).bind(wallet).bind(network).bind(address).fetch_one(&mut *tx).await?;
        if !connected {
            return Err(denied("customer-controlled route requires review"));
        }
        compliance::check(tx, org, wallet, &proof.recipient.to_ascii_lowercase()).await?;
    }
    proof.validate()?;
    event(tx,org,"cross_chain",proof.parent,"cross_chain.source_dispatch_admitted",json!({"id":proof.parent,"source_transfer_id":id,"original_unsigned_sha256":proof.unsigned_sha,"source_capacity":proof.source_document,"destination_capacity":proof.destination_document,"customer_signature_replaced":false,"testnet":true})).await?;
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
