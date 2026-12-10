//! Enforced customer review holds; never vendor screening or sanctions clearance.
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    wallet_id: Uuid,
    recipient: Option<String>,
    reason: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    expected_revision: i64,
    disposition: String,
    reason: String,
}
fn reason(s: &str) -> Result<()> {
    if !(16..=1000).contains(&s.len()) || s.trim() != s || s.chars().any(char::is_control) {
        return Err(bad(
            "review reason must contain 16 to 1000 plain characters",
        ));
    }
    Ok(())
}
async fn reviewer(tx: &mut PgConnection, org: Uuid, user: Uuid) -> Result<()> {
    let role:Option<String>=db::query_scalar("SELECT m.role FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND u.email_verified AND u.mfa_cipher IS NOT NULL").bind(org).bind(user).fetch_optional(tx).await?;
    if role
        .as_ref()
        .is_none_or(|r| !permissions(r).contains(&"payouts:approve"))
    {
        return Err(denied("active financial reviewer with MFA required"));
    }
    Ok(())
}
pub(super) async fn check(
    tx: &mut PgConnection,
    org: Uuid,
    wallet: Uuid,
    recipient: &str,
) -> Result<()> {
    let held:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_compliance_case_states WHERE organization_id=$1 AND wallet_id=$2 AND disposition='held' AND (recipient IS NULL OR recipient=$3))").bind(org).bind(wallet).bind(recipient).fetch_one(tx).await?;
    if held {
        return Err(denied(
            "a compliance review hold prevents new financial execution",
        ));
    }
    Ok(())
}
pub(super) async fn check_original(tx: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    let (wallet, recipient): (Uuid, String) = db::query_as(
        "SELECT wallet_id,recipient FROM native_transfers WHERE organization_id=$1 AND id=$2",
    )
    .bind(org)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(missing)?;
    check(tx, org, wallet, &recipient).await
}
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',c.id,'wallet_id',c.wallet_id,'network',c.network,'recipient',c.recipient,'reason',c.reason,'created_by',c.created_by,'created_at',c.created_at,'revision',c.revision,'disposition',c.disposition,'history',COALESCE((SELECT json_agg(json_build_object('id',r.id,'revision',r.revision,'disposition',r.disposition,'reason',r.reason,'reviewed_by',r.reviewed_by,'reviewed_at',r.reviewed_at) ORDER BY r.revision) FROM native_compliance_reviews r WHERE r.organization_id=c.organization_id AND r.case_id=c.id),'[]'::json))::text FROM native_compliance_case_states c WHERE c.organization_id=$1 ORDER BY (c.disposition='held') DESC,c.created_at DESC,c.id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"cases":rows.iter().map(|r|decode(r)).collect::<Result<Vec<_>>>()?,"limit":100,"provider":"anchain_data","supported_financial_screening_networks":[],"financial_clearance":false,"sanctions_clearance":false,"manual_hold_release_is_provider_clearance":false,"real_money_enabled":false}),
    )
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Create = parse(body.clone())?;
    reason(&input.reason)?;
    let k = key(h)?;
    let sha = crypto::hash(&body.to_string());
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    reviewer(&mut tx, org, user).await?;
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_compliance_cases WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await? {if original!=sha{return Err(conflict("original review hold differs"))}tx.commit().await?;return Ok(json!({"organization_id":org,"id":id,"created":false,"financial_clearance":false}))}
    let network:String=db::query_scalar("SELECT network FROM native_wallet_accounts WHERE organization_id=$1 AND id=$2 AND environment='staging'").bind(org).bind(input.wallet_id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let recipient = match input.recipient {
        Some(s) => {
            if network == "base_sepolia" {
                azums_providers::native::evm_address(&s).map_err(bad)?;
                Some(s.to_ascii_lowercase())
            } else {
                azums_providers::native::solana_public(&s).map_err(bad)?;
                Some(s)
            }
        }
        None => None,
    };
    let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_compliance_case_states WHERE organization_id=$1 AND wallet_id=$2 AND recipient IS NOT DISTINCT FROM $3 AND disposition='held')").bind(org).bind(input.wallet_id).bind(&recipient).fetch_one(&mut *tx).await?;
    if existing {
        return Err(conflict("an original active hold already exists"));
    }
    let id = Uuid::new_v4();
    db::query("INSERT INTO native_compliance_cases(id,organization_id,wallet_id,network,recipient,reason,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(id).bind(org).bind(input.wallet_id).bind(network).bind(recipient).bind(&input.reason).bind(user).bind(k).bind(sha).execute(&mut *tx).await?;
    event(
        &mut tx,
        org,
        "compliance",
        id,
        "compliance.manual_hold",
        json!({"id":id,"wallet_id":input.wallet_id,"financial_clearance":false}),
    )
    .await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.compliance_hold",
        id,
        request,
        json!({"financial_clearance":false}),
    )
    .await?;
    tx.commit().await?;
    Ok(json!({"organization_id":org,"id":id,"created":true,"financial_clearance":false}))
}
pub(super) async fn review(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Review = parse(body.clone())?;
    if input.disposition != "released" || input.expected_revision < 0 {
        return Err(bad(
            "an explicit manual hold release and revision are required",
        ));
    }
    reason(&input.reason)?;
    let k = key(h)?;
    let sha = crypto::hash(&json!({"case_id":id,"review":body}).to_string());
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    reviewer(&mut tx, org, user).await?;
    if let Some(original)=db::query_scalar::<_,String>("SELECT request_sha256 FROM native_compliance_reviews WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await?{if original!=sha{return Err(conflict("original review differs"))}tx.commit().await?;return list(state,org).await}
    let (revision,disposition):(i64,String)=db::query_as("SELECT revision,disposition FROM native_compliance_case_states WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if revision != input.expected_revision || disposition == "released" {
        return Err(conflict(
            "review changed or original hold is already released",
        ));
    }
    db::query("INSERT INTO native_compliance_reviews(id,organization_id,case_id,revision,disposition,reason,reviewed_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(Uuid::new_v4()).bind(org).bind(id).bind(revision+1).bind(&input.disposition).bind(&input.reason).bind(user).bind(k).bind(sha).execute(&mut *tx).await?;
    event(&mut tx,org,"compliance",id,&format!("compliance.manual_review.{}",revision+1),json!({"id":id,"revision":revision+1,"disposition":input.disposition,"financial_clearance":false})).await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.compliance_review",
        id,
        request,
        json!({"revision":revision+1,"financial_clearance":false}),
    )
    .await?;
    tx.commit().await?;
    list(state, org).await
}
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage;
