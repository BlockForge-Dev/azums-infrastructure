use super::*;
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Change {
    expected_revision: i64,
    enabled: bool,
    daily_limit_wei: String,
    per_operation_limit_wei: String,
    daily_quote_requests: u32,
    valid_for_seconds: u64,
}
pub(in crate::native_financial) async fn change(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let input: Change = parse(body)?;
    let daily = input
        .daily_limit_wei
        .parse::<u128>()
        .ok()
        .filter(|v| {
            v.to_string() == input.daily_limit_wei && *v > 0 && *v <= 1_000_000_000_000_000_000
        })
        .ok_or_else(|| bad("finite canonical daily prefund budget required"))?;
    let per = exact_prefund(&input.per_operation_limit_wei)?;
    if per > daily
        || !(1..=10000).contains(&input.daily_quote_requests)
        || !(60..=86400).contains(&input.valid_for_seconds)
    {
        return Err(bad("finite explicit Base sponsorship policy required"));
    }
    let k = key(h)?;
    let sha = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let actor = operations::authenticate_org(&mut tx, h, org, &state.config).await?;
    operations::require(&actor, "payouts:approve", true)?;
    if actor.workflow_owner() != Some(user) {
        return Err(denied_human());
    }
    if let Some(old)=db::query_scalar::<_,String>("SELECT request_sha256 FROM native_base_gas_policies WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await? {
        if old!=sha {return Err(conflict("original Base gas policy differs"));}tx.commit().await?;return read(state,org).await;
    }
    let revision: i64 = db::query_scalar(
        "SELECT COALESCE(max(revision),0) FROM native_base_gas_policies WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_one(&mut *tx)
    .await?;
    if revision != input.expected_revision {
        return Err(conflict("Base gas policy changed; refresh first"));
    }
    let mut expiry = now()
        .checked_add(input.valid_for_seconds)
        .ok_or_else(internal)?;
    if input.enabled {
        let (_, provider, allocation) = configuration(state)?;
        let tenant = allocation.tenant(org, now()).map_err(bad)?;
        if daily > tenant.daily_limit_wei.parse().map_err(|_| internal())?
            || per > exact_prefund(&tenant.per_operation_limit_wei)?
            || input.daily_quote_requests > tenant.daily_quote_requests
        {
            return Err(denied(
                "policy exceeds the operator's explicit tenant allocation",
            ));
        }
        let terms = provider.approved_terms(now()).map_err(bad)?;
        if per > exact_prefund(terms["maximum_prefund_wei"].as_str().ok_or_else(internal)?)? {
            return Err(denied("policy exceeds provider prefund approval"));
        }
        expiry = expiry.min(allocation.expires_at_epoch);
        if expiry < now() + 60 {
            return Err(denied("operator allocation expires too soon"));
        }
    }
    let id = Uuid::new_v4();
    let revision = revision.checked_add(1).ok_or_else(internal)?;
    db::query("INSERT INTO native_base_gas_policies(id,organization_id,revision,enabled,daily_limit_wei,per_operation_limit_wei,daily_quote_requests,expires_at,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,$4,$5::numeric,$6::numeric,$7,to_timestamp($8::bigint),$9,$10,$11)").bind(id).bind(org).bind(revision).bind(input.enabled).bind(&input.daily_limit_wei).bind(&input.per_operation_limit_wei).bind(input.daily_quote_requests as i32).bind(expiry as i64).bind(user).bind(k).bind(sha).execute(&mut *tx).await?;
    event(&mut tx,org,"gas",id,"gas.base_policy_changed",json!({"id":id,"revision":revision,"enabled":input.enabled,"daily_limit_wei":input.daily_limit_wei,"per_operation_limit_wei":input.per_operation_limit_wei,"daily_quote_requests":input.daily_quote_requests,"customer_signature_required":true,"customer_collection_authorized":false,"provider_invoice_cap_guaranteed":false})).await?;
    tx.commit().await?;
    read(state, org).await
}
