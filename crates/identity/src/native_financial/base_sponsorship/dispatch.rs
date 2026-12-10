use super::*;
#[derive(Clone)]
struct Capacity {
    owner: Value,
    allocation: GasAllocation,
    unsigned_sha: String,
    operation_hash: String,
}
async fn check(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    p: &Capacity,
) -> Result<()> {
    new_work(tx, state, org).await?;
    compliance::check_original(tx, org, id).await?;
    let tenant = p.allocation.tenant(org, now()).map_err(bad)?;
    let observed = p.owner["observed_at_epoch"].as_u64().ok_or_else(internal)?;
    if observed > now() || now().saturating_sub(observed) > 60 {
        return Err(conflict("customer account observation expired"));
    }
    let r=db::query("SELECT t.base_smart_account_id,t.max_fee_raw::text AS maximum,q.quote_document,r.approval_id,r.gas_policy_id,a.document_sha256 FROM native_transfers t JOIN native_base_paymaster_quotes q ON q.organization_id=t.organization_id AND q.transfer_id=t.id JOIN native_base_paymaster_requests r ON r.organization_id=q.organization_id AND r.id=q.request_id JOIN native_base_gas_approvals a ON a.id=r.approval_id WHERE t.organization_id=$1 AND t.id=$2 AND t.base_smart_account_id IS NOT NULL AND t.state='signed' AND t.dispatch_attempts=0 AND t.transaction_id=$3 AND encode(sha256(decode(t.unsigned_hex,'hex')),'hex')=$4 FOR UPDATE OF t,r").bind(org).bind(id).bind(&p.operation_hash).bind(&p.unsigned_sha).fetch_optional(&mut *tx).await?.ok_or_else(||conflict("original operation is closed or changed"))?;
    if r.try_get::<Uuid, _>("approval_id")? != p.allocation.approval_id
        || r.try_get::<String, _>("document_sha256")? != p.allocation.digest().map_err(bad)?
        || exact_prefund(&r.try_get::<String, _>("maximum")?)?
            > exact_prefund(&tenant.per_operation_limit_wei)?
    {
        return Err(denied("current operator gas allocation changed"));
    }
    let binding = decode(&r.try_get::<String, _>("quote_document")?)?;
    if binding["owner"] != p.owner["owner"]
        || binding["account"] != p.owner["account"]
        || binding["nonce"] != p.owner["nonce"]
        || binding["user_operation_hash"] != p.operation_hash
        || binding["expires_at_epoch"]
            .as_u64()
            .is_none_or(|n| n <= now())
    {
        return Err(conflict(
            "original operation eligibility expired or changed",
        ));
    }
    let current:bool=db::query_scalar("SELECT COALESCE((SELECT id=$2 AND enabled AND expires_at>clock_timestamp() FROM native_base_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1),false)").bind(org).bind(r.try_get::<Uuid,_>("gas_policy_id")?).fetch_one(&mut *tx).await?;
    if !current {
        return Err(denied("current Base gas policy is closed"));
    }
    let enough:bool=db::query_scalar("SELECT COALESCE(sum(principal_held),0)<=$3::numeric FROM native_base_paymaster_liabilities WHERE organization_id=$1 AND smart_account_id=$2").bind(org).bind(r.try_get::<Uuid,_>("base_smart_account_id")?).bind(p.owner["usdc_raw"].as_str().ok_or_else(internal)?).fetch_one(&mut *tx).await?;
    if !enough {
        return Err(denied(
            "smart-account USDC no longer covers original reservations",
        ));
    }
    event(tx,org,"transfer",id,"transfer.original_operation_dispatch_admitted",json!({"id":id,"user_operation_hash":p.operation_hash,"unsigned_sha256":p.unsigned_sha,"customer_signature_replaced":false,"provider_invoice_cap_guaranteed":false})).await?;
    transfers::claim_dispatch(tx, org, id).await
}
pub(in crate::native_financial) async fn dispatch(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<Value> {
    if !execution_enabled() {
        return Err(denied(
            "Base sponsorship execution requires separate operator activation",
        ));
    }
    let (operation, signed, binding) = signing::signed(state, org, id).await?;
    let _original = signing::original(state, org, id).await?;
    let (code, provider, allocation) = configuration(state)?;
    allocation.tenant(org, now()).map_err(bad)?;
    let r=db::query("SELECT t.wallet_id,s.salt,s.address,s.owner_address FROM native_transfers t JOIN native_base_smart_accounts s ON s.organization_id=t.organization_id AND s.id=t.base_smart_account_id WHERE t.organization_id=$1 AND t.id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let control = wallet_control(state, org, r.try_get("wallet_id")?).await?;
    if control["network"] != "base_sepolia"
        || control["address"]
            .as_str()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&operation.owner))
    {
        return Err(denied("original customer control requires review"));
    }
    let rpc = native_wallets::alchemy(&state.config)?;
    let owned = rpc
        .observe_light_account(
            &code,
            &operation.owner,
            &operation.account,
            &r.try_get::<String, _>("salt")?,
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fresh original account observation unavailable; nothing submitted",
            )
        })?;
    allocation
        .validate_company_operation(&operation, now())
        .map_err(bad)?;
    let reviewed_paymaster = rpc
        .observe_company_paymaster(&allocation, &owned)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original company paymaster code could not be reverified; nothing submitted",
            )
        })?;
    let capacity = Capacity {
        owner: owned.document(),
        allocation,
        unsigned_sha: azums_providers::digest(&operation.customer_signing_preimage().map_err(bad)?),
        operation_hash: signed.hash(),
    };
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    event(
        &mut tx,
        org,
        "gas",
        id,
        "gas.original_company_paymaster_reverified",
        reviewed_paymaster.document(),
    )
    .await?;
    check(&mut tx, state, org, id, &capacity).await?;
    event(
        &mut tx,
        org,
        "gas",
        id,
        "gas.original_company_paymaster_reverified",
        reviewed_paymaster.document(),
    )
    .await?;
    tx.commit().await?;
    // Every reply stays uncertain until the original EntryPoint operation is
    // independently observed. No retry or replacement UserOperation is issued.
    let _result = rpc
        .submit_base_sponsored_original(&signed, &code, &owned, &provider, &binding)
        .await;
    db::query("UPDATE native_transfers SET state='unknown_outcome',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='dispatching'").bind(org).bind(id).execute(&state.pool).await?;
    transfers::result(state, org, id).await
}

#[cfg(test)]
pub(super) mod tests;
