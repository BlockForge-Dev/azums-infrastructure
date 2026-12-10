//! Base sponsored payouts use the existing native financial journal and customer
//! signing boundaries. Quotes and company budgets never grant asset authority.
use super::*;
use azums_providers::native::paymaster::{
    ApprovedAccountCode, GasAllocation, GasManagerPolicy, OperationArchiveContext,
    SponsoredUsdcOperation,
};
use serde::Serialize;

mod admission;
mod dispatch;
mod observations;
mod policy;
mod signing;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    smart_account_id: Uuid,
    recipient: String,
    merchant_reference: String,
    amount_raw: String,
    maximum_prefund_wei: String,
}
fn configuration(
    state: &IdentityState,
) -> Result<(ApprovedAccountCode, GasManagerPolicy, GasAllocation)> {
    let code = base_accounts::code(state)?;
    let path = std::env::var_os("AZUMS_BASE_GAS_POLICY_FILE").ok_or_else(unconfigured)?;
    let provider = GasManagerPolicy::load(&state.config.environment, std::path::Path::new(&path))
        .map_err(|_| unconfigured())?;
    let path = std::env::var_os("AZUMS_BASE_GAS_ALLOCATION_FILE").ok_or_else(unconfigured)?;
    let allocation = GasAllocation::load(&state.config.environment, std::path::Path::new(&path))
        .map_err(|_| unconfigured())?;
    let terms = provider.approved_terms(now()).map_err(|_| unconfigured())?;
    if terms["approval_id"] != json!(allocation.provider_approval_id)
        || terms["approval_sha256"] != allocation.provider_approval_sha256
        || terms["paymaster"]
            .as_str()
            .is_none_or(|a| !a.eq_ignore_ascii_case(&allocation.paymaster))
        || terms["expires_at_epoch"]
            .as_u64()
            .is_none_or(|n| n < allocation.expires_at_epoch)
    {
        return Err(unconfigured());
    }
    Ok((code, provider, allocation))
}
fn unconfigured() -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "Base sponsorship is not configured",
    )
}
fn execution_enabled() -> bool {
    transfers::dispatch_enabled()
        && std::env::var("AZUMS_NATIVE_BASE_PAYMASTER_EXECUTION_ENABLED").as_deref() == Ok("true")
}
fn exact_prefund(value: &str) -> Result<u128> {
    let n = value
        .parse::<u128>()
        .map_err(|_| bad("canonical bounded prefund required"))?;
    if n == 0 || n > 200_000_000_000_000_000 || n.to_string() != value {
        return Err(bad("canonical bounded prefund required"));
    }
    Ok(n)
}
pub(super) fn preparation_available(state: &IdentityState, org: Uuid) -> bool {
    configuration(state).is_ok_and(|(_, _, a)| a.tenant(org, now()).is_ok())
}
pub(super) async fn check_signing(
    state: &IdentityState,
    tx: &mut PgConnection,
    org: Uuid,
    id: Uuid,
) -> Result<()> {
    let original:Option<(Uuid,Uuid,String)>=db::query_as("SELECT r.approval_id,r.gas_policy_id,a.document_sha256 FROM native_base_paymaster_quotes q JOIN native_base_paymaster_requests r ON r.organization_id=q.organization_id AND r.id=q.request_id JOIN native_base_gas_approvals a ON a.id=r.approval_id WHERE q.organization_id=$1 AND q.transfer_id=$2").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    let Some((approval, policy, sha)) = original else {
        return Ok(());
    };
    let (_, _, allocation) = configuration(state)?;
    allocation.tenant(org, now()).map_err(bad)?;
    if approval != allocation.approval_id || sha != allocation.digest().map_err(bad)? {
        return Err(denied("original company gas approval changed"));
    }
    let allowed:bool=db::query_scalar("SELECT COALESCE((SELECT id=$2 AND enabled AND expires_at>clock_timestamp() FROM native_base_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1),false)").bind(org).bind(policy).fetch_one(&mut *tx).await?;
    if !allowed {
        return Err(denied("original company gas policy is closed"));
    }
    Ok(())
}
pub(super) async fn read(state: &IdentityState, org: Uuid) -> Result<Value> {
    let allocation=configuration(state).ok().and_then(|(_,_,a)| {
        a.tenant(org,now()).ok().map(|t|json!({"approval_id":a.approval_id,"paymaster":a.paymaster,"daily_limit_wei":t.daily_limit_wei,"per_operation_limit_wei":t.per_operation_limit_wei,"daily_quote_requests":t.daily_quote_requests,"expires_at_epoch":a.expires_at_epoch,"basis":"entrypoint_prefund_ceiling","provider_invoice_cap_guaranteed":false}))
    });
    let policy:Option<String>=db::query_scalar("SELECT json_build_object('id',id,'revision',revision,'enabled',enabled,'daily_limit_wei',daily_limit_wei::text,'per_operation_limit_wei',per_operation_limit_wei::text,'daily_quote_requests',daily_quote_requests,'expires_at',expires_at)::text FROM native_base_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1").bind(org).fetch_optional(&state.pool).await?;
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'smart_account_id',smart_account_id,'merchant_reference',merchant_reference,'recipient',recipient,'amount_raw',amount_raw::text,'decimals',6,'maximum_prefund_wei',maximum_prefund_wei::text,'principal_held_raw',principal_held::text,'prefund_held_wei',prefund_held::text,'state',state,'provider_attempts',provider_attempts,'transfer_id',transfer_id,'transfer_state',transfer_state,'actual_entrypoint_cost_wei',actual_entrypoint_cost_wei::text,'created_at',created_at,'expires_at',expires_at)::text FROM native_base_paymaster_liabilities WHERE organization_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"network":"base_sepolia","allocation":allocation,"policy":policy.map(|v|decode(&v)).transpose()?,"requests":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"limit":100,"preparation_available":allocation.is_some(),"execution_available":execution_enabled(),"customer_signature_required":true,"customer_collection_authorized":false,"real_money_enabled":false}),
    )
}
pub(super) async fn is_original(state: &IdentityState, org: Uuid, id: Uuid) -> Result<bool> {
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND id=$2 AND base_smart_account_id IS NOT NULL)").bind(org).bind(id).fetch_one(&state.pool).await?)
}
pub(super) fn description(operation: &SponsoredUsdcOperation) -> Result<Value> {
    let mut document = operation.document().map_err(bad)?;
    document["sender"] = json!(operation.account);
    document["execution_model"] = json!("user_operation");
    document["customer_signer"] = json!(operation.owner);
    document["native_value_raw"] = json!("0");
    Ok(document)
}
fn context(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    operation: &SponsoredUsdcOperation,
) -> Result<OperationArchiveContext> {
    Ok(OperationArchiveContext {
        environment: state.config.environment.clone(),
        organization_id: org,
        transfer_id: id,
        user_operation_hash: format!(
            "0x{}",
            azums_providers::native::hex(&operation.hash().map_err(bad)?)
        ),
    })
}
pub(super) use dispatch::dispatch;
pub(super) use observations::reconcile;
pub(super) use policy::change;
pub(super) use signing::accept_signature;

pub(super) use admission::{close, create};

#[cfg(test)]
pub(super) use admission::tests::assert_storage;
