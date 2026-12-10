//! Local verification of customer-held credential possession. Never calls a provider,
//! creates a wallet, grants signing authority, signs a transfer or moves funds.
use super::*;
use azums_providers::passkey::{Assertion, Attestation, RegisteredCredential};
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage;
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
struct Context {
    enrollment: Uuid,
    owner: Uuid,
    registration_sha: String,
    credential: String,
    registered: RegisteredCredential,
    origin: String,
    child: Uuid,
    wallet: Uuid,
}
pub(super) async fn registration(
    state: &IdentityState,
    org: Uuid,
    enrollment: Uuid,
) -> Result<(Attestation, RegisteredCredential, String, String)> {
    let mut conn = state.pool.acquire().await?;
    registration_on(&mut conn, state, org, enrollment).await
}
pub(super) async fn registration_on(
    conn: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    enrollment: Uuid,
) -> Result<(Attestation, RegisteredCredential, String, String)> {
    let r=db::query("SELECT challenge,expected_origin,attestation_cipher,attestation_sha256 FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2").bind(org).bind(enrollment).fetch_optional(conn).await?.ok_or_else(missing)?;
    let raw = crypto::unseal(
        &state.config.identity_key,
        &format!("wallet-attestation:{org}:{enrollment}"),
        &r.try_get::<Vec<u8>, _>("attestation_cipher")?,
    )
    .map_err(|_| internal())?;
    let text = std::str::from_utf8(&raw).map_err(|_| internal())?;
    let sha: String = r.try_get("attestation_sha256")?;
    if crypto::hash(text) != sha {
        return Err(conflict("original wallet registration differs"));
    }
    let a: Attestation = serde_json::from_slice(&raw).map_err(|_| internal())?;
    let origin: String = r.try_get("expected_origin")?;
    let registered = a
        .public_credential(&r.try_get::<String, _>("challenge")?, &origin)
        .map_err(bad)?;
    Ok((a, registered, origin, sha))
}
async fn context(state: &IdentityState, h: &HeaderMap, org: Uuid, wallet: Uuid) -> Result<Context> {
    let mut conn = state.pool.acquire().await?;
    let actor = operations::authenticate_org(&mut conn, h, org, &state.config).await?;
    operations::require(&actor, "wallets:write", true)?;
    let owner = session(&mut conn, h, true, &state.config).await?;
    let r=db::query("SELECT e.id,e.created_by,e.state,e.provider_suborganization,e.provider_wallet FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE a.organization_id=$1 AND a.id=$2 AND a.environment=$3").bind(org).bind(wallet).bind(&state.config.environment).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
    if r.try_get::<Uuid, _>("created_by")? != owner.user_id
        || r.try_get::<String, _>("state")? != "connected"
    {
        return Err(denied(
            "the original connected wallet owner must verify control",
        ));
    }
    let enrollment: Uuid = r.try_get("id")?;
    drop(conn);
    let (a, registered, origin, registration_sha) = registration(state, org, enrollment).await?;
    Ok(Context {
        enrollment,
        owner: owner.user_id,
        registration_sha,
        credential: a.credential_id,
        registered,
        origin,
        child: r.try_get("provider_suborganization")?,
        wallet: r.try_get("provider_wallet")?,
    })
}
async fn lock_context(conn: &mut PgConnection, org: Uuid, c: &Context) -> Result<()> {
    let same:bool=db::query_scalar("SELECT state='connected' AND created_by=$3 AND attestation_sha256=$4 AND provider_suborganization=$5 AND provider_wallet=$6 FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(c.enrollment).bind(c.owner).bind(&c.registration_sha).bind(c.child).bind(c.wallet).fetch_optional(conn).await?.ok_or_else(missing)?;
    if !same {
        return Err(conflict("customer wallet binding requires review"));
    }
    Ok(())
}
pub(super) async fn verified(state: &IdentityState, org: Uuid, enrollment: Uuid) -> Result<bool> {
    let mut conn = state.pool.acquire().await?;
    verified_on(&mut conn, org, enrollment).await
}
pub(super) async fn verified_on(
    conn: &mut PgConnection,
    org: Uuid,
    enrollment: Uuid,
) -> Result<bool> {
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id JOIN native_wallet_enrollments e ON e.id=p.enrollment_id AND e.organization_id=p.organization_id WHERE p.organization_id=$1 AND p.enrollment_id=$2 AND e.authorization_method='passkey' AND r.enrollment_id=p.enrollment_id AND r.registration_sha256=e.attestation_sha256 AND r.public_key_sha256=p.public_key_sha256 UNION ALL SELECT 1 FROM native_browser_wallet_ownership_proofs p JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id AND r.enrollment_id=p.enrollment_id AND r.public_key_sha256=p.public_key_sha256 JOIN native_browser_wallet_registrations k ON k.organization_id=p.organization_id AND k.enrollment_id=p.enrollment_id AND k.public_key_sha256=p.public_key_sha256 JOIN native_wallet_enrollments e ON e.id=p.enrollment_id AND e.organization_id=p.organization_id JOIN native_wallet_accounts a ON a.organization_id=r.organization_id AND a.id=r.wallet_id AND a.enrollment_id=p.enrollment_id WHERE p.organization_id=$1 AND p.enrollment_id=$2 AND e.authorization_method='browser_key' AND e.state='connected' AND e.created_by=r.created_by AND e.created_by=k.created_by AND e.browser_public_key=k.public_key AND e.attestation_sha256=k.registration_sha256 AND r.registration_sha256=k.registration_sha256)").bind(org).bind(enrollment).fetch_one(conn).await?)
}

async fn uses_browser_key(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
) -> Result<bool> {
    let mut conn = state.pool.acquire().await?;
    let actor = operations::authenticate_org(&mut conn, h, org, &state.config).await?;
    operations::require(&actor, "wallets:write", true)?;
    // Keep the existing genuine human session/MFA boundary before mode lookup.
    session(&mut conn, h, true, &state.config).await?;
    let method: String = db::query_scalar("SELECT e.authorization_method FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE a.organization_id=$1 AND a.id=$2 AND a.environment=$3")
        .bind(org).bind(wallet).bind(&state.config.environment).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
    match method.as_str() {
        "passkey" => Ok(false),
        "browser_key" => Ok(true),
        _ => Err(denied(
            "original wallet authorization method requires review",
        )),
    }
}
pub(super) async fn read(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
) -> Result<Value> {
    if uses_browser_key(state, h, org, wallet).await? {
        return super::browser_wallets::ownership_read(state, h, org, wallet).await;
    }
    read_id(state, h, org, wallet, None).await
}
async fn read_id(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
    id: Option<Uuid>,
) -> Result<Value> {
    let c = context(state, h, org, wallet).await?;
    let row:Option<String>=db::query_scalar("SELECT json_build_object('id',r.id,'wallet_id',r.wallet_id,'original_body',r.original_body,'expires_at_epoch',floor(extract(epoch FROM r.expires_at))::bigint,'unexpired',r.expires_at>clock_timestamp(),'consumed',EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p WHERE p.request_id=r.id))::text FROM native_wallet_ownership_requests r WHERE organization_id=$1 AND enrollment_id=$2 AND created_by=$3 AND ($4::uuid IS NULL OR r.id=$4) AND wallet_id=$5 ORDER BY created_at DESC,id DESC LIMIT 1").bind(org).bind(c.enrollment).bind(c.owner).bind(id).bind(wallet).fetch_optional(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"wallet_id":wallet,"enrollment_id":c.enrollment,"ownership_verified":verified(state,org,c.enrollment).await?,"credential_id":c.credential,"rp_id":"staging.getazums.com","request":row.map(|v|serde_json::from_str::<Value>(&v).map_err(|_|internal())).transpose()?,"requires_customer_passkey":true,"authorizes_transactions":false,"server_now_epoch":now()}),
    )
}
pub(super) async fn begin(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
    body: Value,
) -> Result<Value> {
    if uses_browser_key(state, h, org, wallet).await? {
        return super::browser_wallets::ownership_begin(state, h, org, wallet, body).await;
    }
    let _: Empty = parse(body)?;
    let c = context(state, h, org, wallet).await?;
    let k = super::native_financial::key(h)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    lock_context(&mut tx, org, &c).await?;

    if let Some((id,original_wallet))=db::query_as::<_,(Uuid,Uuid)>("SELECT id,wallet_id FROM native_wallet_ownership_requests WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await? {
        if original_wallet!=wallet { return Err(conflict("original ownership request targets a different wallet")); }
        tx.commit().await?;return read_id(state,h,org,wallet,Some(id)).await;
    }
    let pending:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_ownership_requests r WHERE organization_id=$1 AND enrollment_id=$2 AND expires_at>clock_timestamp() AND NOT EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p WHERE p.request_id=r.id))").bind(org).bind(c.enrollment).fetch_one(&mut *tx).await?;
    if pending {
        return Err(conflict("resume the original wallet ownership request"));
    }
    let id = Uuid::new_v4();
    let original=json!({"purpose":"AZUMS_WALLET_OWNERSHIP_V1","request_id":id,"organization_id":org,"enrollment_id":c.enrollment,"wallet_id":wallet,"provider_child":c.child,"provider_wallet":c.wallet,"customer_credential_id":c.credential,"nonce":crypto::random_token(),"authorizes_transactions":false}).to_string();
    db::query("INSERT INTO native_wallet_ownership_requests(id,organization_id,enrollment_id,wallet_id,created_by,idempotency_hash,original_body,body_sha256,registration_sha256,public_key_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)").bind(id).bind(org).bind(c.enrollment).bind(wallet).bind(c.owner).bind(k).bind(&original).bind(crypto::hash(&original)).bind(c.registration_sha).bind(azums_providers::digest(&c.registered.public_key)).execute(&mut *tx).await?;
    tx.commit().await?;
    read_id(state, h, org, wallet, Some(id)).await
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    request_id: Uuid,
    assertion: Assertion,
}
pub(super) async fn finish(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if uses_browser_key(state, h, org, wallet).await? {
        return super::browser_wallets::ownership_finish(state, h, org, wallet, body, request)
            .await;
    }
    let input: Proof = parse(body)?;
    let c = context(state, h, org, wallet).await?;
    let digest = crypto::hash(&serde_json::to_string(&input.assertion).map_err(|_| internal())?);
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    lock_context(&mut tx, org, &c).await?;
    let row=db::query("SELECT r.*,r.expires_at>clock_timestamp() AS unexpired,p.assertion_sha256 FROM native_wallet_ownership_requests r LEFT JOIN native_wallet_ownership_proofs p ON p.request_id=r.id WHERE r.organization_id=$1 AND r.id=$2 AND r.wallet_id=$3 AND r.enrollment_id=$4 AND r.created_by=$5 FOR UPDATE OF r").bind(org).bind(input.request_id).bind(wallet).bind(c.enrollment).bind(c.owner).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if let Some(old) = row.try_get::<Option<String>, _>("assertion_sha256")? {
        if old != digest {
            return Err(conflict("original ownership proof cannot be replaced"));
        }
        tx.commit().await?;
        return read_id(state, h, org, wallet, Some(input.request_id)).await;
    }
    let original: String = row.try_get("original_body")?;
    if !row.try_get::<bool, _>("unexpired")?
        || row.try_get::<String, _>("registration_sha256")? != c.registration_sha
        || row.try_get::<String, _>("body_sha256")? != crypto::hash(&original)
        || row.try_get::<String, _>("public_key_sha256")?
            != azums_providers::digest(&c.registered.public_key)
    {
        return Err(conflict("original ownership request expired or changed"));
    }
    let previous:i64=db::query_scalar("SELECT coalesce(max(authenticator_counter),0)::bigint FROM native_wallet_ownership_proofs WHERE organization_id=$1 AND enrollment_id=$2").bind(org).bind(c.enrollment).fetch_one(&mut *tx).await?;
    let counter = input
        .assertion
        .verify_registered(
            original.as_bytes(),
            &c.origin,
            "staging.getazums.com",
            &c.credential,
            &c.registered,
            u32::try_from(previous).map_err(|_| internal())?,
        )
        .map_err(bad)?;
    db::query("INSERT INTO native_wallet_ownership_proofs(request_id,organization_id,enrollment_id,assertion_sha256,public_key_sha256,authenticator_counter) VALUES($1,$2,$3,$4,$5,$6)").bind(input.request_id).bind(org).bind(c.enrollment).bind(digest).bind(azums_providers::digest(&c.registered.public_key)).bind(i64::from(counter)).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        c.owner,
        "wallet.customer_control_verified",
        wallet,
        request,
        json!({"request_id":input.request_id,"authorizes_transactions":false}),
    )
    .await?;
    tx.commit().await?;
    read_id(state, h, org, wallet, Some(input.request_id)).await
}
