//! Recheck a frozen incoming mint. No new nonce, message or customer signature.
use super::*;
#[derive(Clone)]
pub(in crate::native_financial) struct MintDispatch {
    parent: Uuid,
    destination: Uuid,
    owner: String,
    unsigned_sha: String,
    message_sha: String,
    document: Value,
    balances: Value,
    original: RetainedBaseCall,
}
impl MintDispatch {
    pub(in crate::native_financial) fn fee(&self) -> Result<u128> {
        let at = self.document["observed_at_epoch"]
            .as_u64()
            .ok_or_else(internal)?;
        let quote: BaseFeeQuote =
            serde_json::from_value(self.document["fee_quote"].clone()).map_err(|_| internal())?;
        quote
            .validate_retained_cctp(&self.original, now())
            .map_err(bad)?;
        if at > now() || now() - at > 60 || self.document["unsigned_sha256"] != self.unsigned_sha {
            return Err(conflict(
                "original destination preparation expired or changed",
            ));
        }
        quote.total().parse().map_err(|_| internal())
    }
}
pub(in crate::native_financial) async fn prepare_destination(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    original: &RetainedBaseCall,
) -> Result<MintDispatch> {
    let r=db::query("SELECT t.cctp_workflow_id,w.destination_wallet_id,a.address,m.message_sha256 FROM native_transfers t JOIN native_cctp_reservations w ON w.organization_id=t.organization_id AND w.id=t.cctp_workflow_id JOIN native_cctp_mint_preparations m ON m.organization_id=t.organization_id AND m.transfer_id=t.id JOIN native_wallet_accounts a ON a.organization_id=w.organization_id AND a.id=w.destination_wallet_id WHERE t.organization_id=$1 AND t.id=$2 AND t.kind='cctp_mint' AND t.wallet_id=w.destination_wallet_id AND t.network='base_sepolia'").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let parent: Uuid = r.try_get("cctp_workflow_id")?;
    let destination = r.try_get("destination_wallet_id")?;
    let wallet = wallet_control(state, org, destination).await?;
    let owner: String = r.try_get("address")?;
    if wallet["network"] != "base_sepolia"
        || wallet["address"]
            .as_str()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&owner))
    {
        return Err(denied("original customer destination changed"));
    }
    let source = super::super::attestation::source_recovered(state, org, parent).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let fresh = rpc
        .prepare_original_base_cctp_mint(original, source.original())
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original destination could not be reverified; nothing submitted",
            )
        })?;
    fresh.validate(now()).map_err(bad)?;
    let guard = MintDispatch {
        parent,
        destination,
        owner,
        unsigned_sha: azums_providers::digest(&original.unsigned().map_err(bad)?),
        message_sha: r.try_get("message_sha256")?,
        document: fresh.document().map_err(bad)?,
        balances: fresh.balances().clone(),
        original: original.clone(),
    };
    guard.fee()?;
    Ok(guard)
}
pub(in crate::native_financial) async fn check_destination(
    tx: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    p: &MintDispatch,
) -> Result<()> {
    recovery_allowed(tx, org, p.parent).await?;
    let fee = p.fee()?;
    let bound:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers t JOIN native_cctp_reservations w ON w.organization_id=t.organization_id AND w.id=t.cctp_workflow_id JOIN native_cctp_mint_preparations r ON r.organization_id=t.organization_id AND r.transfer_id=t.id JOIN native_cctp_attestation_messages m ON m.organization_id=w.organization_id AND m.workflow_id=w.id WHERE t.organization_id=$1 AND t.id=$2 AND w.id=$3 AND t.wallet_id=$4 AND t.kind='cctp_mint' AND t.network='base_sepolia' AND t.state='signed' AND t.dispatch_attempts=0 AND w.destination_spent<=w.destination_fee_budget_raw AND t.max_fee_raw<=w.destination_fee_held AND $5::numeric<=t.max_fee_raw AND r.unsigned_sha256=$6 AND m.message_sha256=$7 AND r.message_sha256=m.message_sha256 AND encode(sha256(decode(t.unsigned_hex,'hex')),'hex')=$6 AND lower(t.recipient)=lower($8))").bind(org).bind(id).bind(p.parent).bind(p.destination).bind(fee.to_string()).bind(&p.unsigned_sha).bind(&p.message_sha).bind(&p.owner).fetch_one(&mut *tx).await?;
    if !bound {
        return Err(conflict(
            "original destination is closed or requires recovery",
        ));
    }
    let covered:bool=db::query_scalar("SELECT COALESCE((SELECT sum(native_raw) FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2),0)<=$3::numeric").bind(org).bind(p.destination).bind(asset(&p.balances,"ETH")?).fetch_one(&mut *tx).await?;
    if !covered {
        return Err(denied(
            "fresh destination ETH does not cover retained native reservations",
        ));
    }
    let controlled:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.organization_id=$1 AND a.id=$2 AND a.network='base_sepolia' AND lower(a.address)=lower($3) AND a.environment='staging' AND e.state='connected' FOR UPDATE OF a,e)").bind(org).bind(p.destination).bind(&p.owner).fetch_one(&mut *tx).await?;
    if !controlled {
        return Err(denied("customer destination requires review"));
    }
    compliance::check(tx, org, p.destination, &p.owner.to_ascii_lowercase()).await?;
    p.fee()?;
    event(tx,org,"cross_chain",p.parent,"cross_chain.destination_dispatch_admitted",json!({"id":p.parent,"destination_transfer_id":id,"original_unsigned_sha256":p.unsigned_sha,"message_sha256":p.message_sha,"current_original_preparation":p.document,"customer_signature_replaced":false,"testnet":true})).await?;
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
