//! Genuine customer passkey enrollment and RPC observations in the existing API.
//! No customer secret, fixture evidence, ledger credit or platform signing path.
use super::operations::{authenticate_org, require};
use super::*;
use azums_providers::{Network, alchemy::Alchemy, passkey::Attestation, turnkey::Turnkey};
use data_encoding::BASE64URL_NOPAD;
use serde::Deserialize;
use std::path::Path;

mod pagination;
pub(super) use pagination::{list_with_query, wallet_list_org};

pub(super) fn enabled(config: &Config) -> bool {
    config.environment == "staging"
        && std::env::var("AZUMS_NATIVE_WALLETS_ENABLED").as_deref() == Ok("true")
}

pub(super) fn path(path: &str) -> bool {
    let p: Vec<_> = path.trim_matches('/').split('/').collect();
    p.len() >= 4
        && p[0] == "v1"
        && p[1] == "organizations"
        && uid(p[2]).is_ok()
        && matches!(
            &p[3..],
            ["wallets"]
                | ["wallets", "capabilities"]
                | ["wallets", _]
                | ["wallets", _, "balances"]
                | ["wallets", _, "reconcile"]
                | ["wallets", _, "ownership"]
                | ["wallets", _, "ownership-request"]
                | ["wallet-enrollments"]
                | ["wallet-enrollments", _]
                | ["wallet-enrollments", _, "credential"]
                | ["wallet-enrollments", _, "reconcile"]
        )
}
fn unavailable() -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "genuine wallet provider or approved provisioning window unavailable",
    )
}
pub(super) fn private_setting(name: &str) -> Option<std::ffi::OsString> {
    #[cfg(test)]
    if crate::local_financial_system::active() {
        return crate::local_financial_system::setting(name);
    }
    std::env::var_os(name)
}
pub(super) fn provider(config: &Config) -> Result<Turnkey> {
    #[cfg(test)]
    if config.environment == "staging"
        && let Some(client) = crate::local_financial_system::turnkey()
    {
        return client;
    }
    if config.environment != "staging" {
        return Err(unavailable());
    }
    let p = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE").map_err(|_| unavailable())?;
    Turnkey::load(&config.environment, Path::new(&p)).map_err(|_| unavailable())
}
pub(super) fn alchemy(config: &Config) -> Result<Alchemy> {
    #[cfg(test)]
    if config.environment == "staging"
        && let Some(client) = crate::local_financial_system::alchemy()
    {
        return Ok(client);
    }
    let p = std::env::var("AZUMS_ALCHEMY_SETTINGS_FILE").map_err(|_| unavailable())?;
    Alchemy::load(&config.environment, Path::new(&p)).map_err(|_| unavailable())
}
pub(super) async fn submit_customer_assertion(
    environment: &str,
    original: &[u8],
    assertion: &azums_providers::passkey::Assertion,
) -> std::result::Result<Value, &'static str> {
    #[cfg(test)]
    if environment == "staging"
        && let Some(result) = crate::local_financial_system::submit(original, assertion).await
    {
        return result;
    }
    azums_providers::passkey::submit_customer_assertion(environment, original, assertion).await
}
pub(super) async fn submit_browser_proof(
    environment: &str,
    original: &[u8],
    expected: &str,
    proof: &azums_providers::browser_key::BrowserProof,
) -> std::result::Result<Value, &'static str> {
    #[cfg(test)]
    if environment == "staging"
        && let Some(result) =
            crate::local_financial_system::submit_browser(original, expected, proof).await
    {
        return result;
    }
    azums_providers::browser_key::submit_customer_proof(environment, original, expected, proof)
        .await
}

pub(super) async fn inspect_customer(
    provider: &Turnkey,
    method: &str,
    child: Uuid,
    credential: &str,
    wallet: Option<Uuid>,
) -> std::result::Result<Value, &'static str> {
    match method {
        "passkey" => {
            provider
                .inspect_passkey_customer(child, credential, wallet)
                .await
        }
        "browser_key" => {
            provider
                .inspect_browser_customer(child, credential, wallet)
                .await
        }
        _ => Err("unsupported customer authorization method"),
    }
}
pub(super) fn idempotency(headers: &HeaderMap) -> Result<String> {
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (8..=80).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or_else(|| bad("original Idempotency-Key required"))?;
    Ok(crypto::hash(key))
}
pub(super) fn reference(v: &str) -> Result<()> {
    if !(2..=80).contains(&v.len())
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err(bad("bounded customer reference required"));
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Approval {
    pub(super) id: Uuid,
    environment: String,
    parent_organization: Uuid,
    platform_user: Uuid,
    policy_id: Uuid,
    issued_epoch: i64,
    expires_epoch: i64,
    maximum_creations: i32,
    policy_time: String,
}
fn approval() -> Result<(Approval, String)> {
    let file =
        private_setting("AZUMS_TURNKEY_PROVISIONING_APPROVAL_FILE").ok_or_else(unavailable)?;
    let bytes = std::fs::read(file).map_err(|_| unavailable())?;
    if bytes.len() > 8192 {
        return Err(unavailable());
    }
    let value: Approval = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| internal())?
        .as_secs();
    if value.environment != "staging"
        || value.maximum_creations != 1
        || value.issued_epoch < 0
        || value.expires_epoch <= value.issued_epoch
        || value.expires_epoch - value.issued_epoch > 3600
        || i64::try_from(now)
            .ok()
            .is_none_or(|now| now < value.issued_epoch || now >= value.expires_epoch)
        || value.policy_time.is_empty()
    {
        return Err(unavailable());
    }
    Ok((
        value,
        crypto::hash(std::str::from_utf8(&bytes).map_err(|_| unavailable())?),
    ))
}
pub(super) async fn reserve_approval(
    conn: &mut PgConnection,
    a: &Approval,
    sha: &str,
) -> Result<()> {
    db::query("INSERT INTO native_provisioning_approvals(id,environment,document_sha256,provider_parent,provider_policy,issued_epoch,expires_epoch,maximum_creations) VALUES($1,'staging',$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING").bind(a.id).bind(sha).bind(a.parent_organization).bind(a.policy_id).bind(a.issued_epoch).bind(a.expires_epoch).bind(a.maximum_creations).execute(&mut *conn).await?;
    let original: String = db::query_scalar(
        "SELECT document_sha256 FROM native_provisioning_approvals WHERE id=$1 FOR UPDATE",
    )
    .bind(a.id)
    .fetch_one(&mut *conn)
    .await?;
    if original != sha {
        return Err(conflict("provider approval identity cannot be changed"));
    }
    let admitted: i64 = db::query_scalar("SELECT count(*) FROM native_wallet_enrollments WHERE approval_id=$1 AND dispatch_attempts=1").bind(a.id).fetch_one(&mut *conn).await?;
    let valid: bool = db::query_scalar("SELECT extract(epoch FROM now()) >= issued_epoch AND extract(epoch FROM now())<expires_epoch FROM native_provisioning_approvals WHERE id=$1").bind(a.id).fetch_one(&mut *conn).await?;
    if !valid || admitted >= i64::from(a.maximum_creations) {
        return Err(denied(
            "approved customer creation allowance exhausted or expired",
        ));
    }
    Ok(())
}
pub(super) async fn approved_provider(config: &Config) -> Result<(Turnkey, Approval, String)> {
    let p = provider(config)?;
    let (a, sha) = approval()?;
    let identity = p
        .validate_platform_identity()
        .await
        .map_err(|_| unavailable())?;
    if p.organization != a.parent_organization
        || identity["platform_user_id"] != a.platform_user.to_string()
    {
        return Err(unavailable());
    }
    let policies = p.policies().await.map_err(|_| unavailable())?;
    let found = policies["policies"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|v| v["policyId"] == a.policy_id.to_string())
        })
        .ok_or_else(unavailable)?;
    if found["effect"] != "EFFECT_ALLOW"
        || found["condition"] != "activity.type == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'"
        || found["consensus"] != format!("approvers.any(user, user.id == '{}')", a.platform_user)
        || found["time"] != a.policy_time
    {
        return Err(unavailable());
    }
    Ok((p, a, sha))
}
pub(super) async fn authorize(
    conn: &mut PgConnection,
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    write: bool,
) -> Result<()> {
    let p = authenticate_org(conn, headers, org, &state.config).await?;
    require(&p, "organization:read", false)?;
    require(&p, "wallets:read", false)?;
    if write {
        require(&p, "wallets:write", true)?;
        let active: bool =
            db::query_scalar("SELECT o.status='active' AND a.allowed FROM organizations o JOIN organization_financial_admission a ON a.id=o.id WHERE o.id=$1 FOR UPDATE OF o")
                .bind(org)
                .fetch_one(&mut *conn)
                .await?;
        if !active {
            return Err(denied("organization is suspended"));
        }
        let p = authenticate_org(conn, headers, org, &state.config).await?;
        require(&p, "wallets:write", true)?;
    }
    Ok(())
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    org: Uuid,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, method != Method::GET).await?;
    tx.commit().await?;
    match rest {
        ["wallets", wallet, "ownership"] if method == Method::GET => {
            super::wallet_ownership::read(state, headers, org, uid(wallet)?).await
        }
        ["wallets", wallet, "ownership"] if method == Method::POST => {
            super::wallet_ownership::finish(state, headers, org, uid(wallet)?, body, request).await
        }
        ["wallets", wallet, "ownership-request"] if method == Method::POST => {
            super::wallet_ownership::begin(state, headers, org, uid(wallet)?, body).await
        }
        ["wallets", "capabilities"] if method == Method::GET => {
            let manual_available = super::manual_wallets::available(state, headers, org).await?;
            let scaled_browser_available =
                super::wallet_provisioning::dashboard::available(state, org).await?;
            let available = if let Ok((_, a, _)) = approved_provider(&state.config).await {
                let used: i64 = db::query_scalar("SELECT count(*) FROM native_wallet_enrollments WHERE approval_id=$1 AND dispatch_attempts=1")
                    .bind(a.id).fetch_one(&state.pool).await?;
                used < i64::from(a.maximum_creations)
            } else {
                false
            };
            Ok(
                json!({"environment":state.config.environment,"mode":"customer_passkey_testnet","wallet_provider_configured":provider(&state.config).is_ok(),"balance_provider_configured":alchemy(&state.config).is_ok(),"provisioning_window_configured":approval().is_ok(),"provisioning_available":available,"manual_enrollment_available":manual_available,"browser_enrollment_available":super::browser_wallets::enabled(&state.config) && enabled(&state.config),"scaled_browser_enrollment_available":scaled_browser_available,"authorization_methods":if super::browser_wallets::enabled(&state.config){json!(["passkey","browser_key"])}else{json!(["passkey"])},"networks":["solana_devnet","base_sepolia"],"assets":["USDC"],"customer_private_keys_required_by_server":false,"mainnet_enabled":false,"balance_is_ledger_credit":false}),
            )
        }
        ["wallets"] if method == Method::GET => wallets(state, org, None).await,
        ["wallets", wallet] if method == Method::GET => {
            wallets(state, org, Some(uid(wallet)?)).await
        }
        ["wallets", wallet, "balances"] if method == Method::GET => {
            wallets(state, org, Some(uid(wallet)?)).await
        }
        ["wallets", wallet, "reconcile"] if method == Method::POST => {
            let _: Empty = parse(body)?;
            refresh_balance(state, headers, org, uid(wallet)?, request).await
        }
        ["wallet-enrollments"] if method == Method::POST => {
            if body.get("provisioning_method").is_some() {
                return super::wallet_provisioning::dashboard::begin(
                    state, headers, org, body, request,
                )
                .await;
            }
            begin(state, headers, org, body, request).await
        }
        ["wallet-enrollments"] if method == Method::GET => {
            let mut tx = state.pool.begin().await?;
            let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
            require(&principal, "wallets:read", true)?;
            let owner = session(&mut tx, headers, true, &state.config).await?;
            // Resume only this authenticated creator's original work. An API key,
            // staff session or another organization member cannot resume it.
            let rows = super::wallet_provisioning::dashboard::pending(
                &mut tx,
                org,
                owner.user_id,
                &state.config.environment,
            )
            .await?;
            tx.commit().await?;
            Ok(json!({"environment":state.config.environment,"limit":20,"enrollments":rows}))
        }
        ["wallet-enrollments", id] if method == Method::GET => {
            let id = uid(id)?;
            if let Some(value) =
                super::wallet_provisioning::dashboard::enrollment(state, headers, org, id).await?
            {
                return Ok(value);
            }
            enrollment(state, org, id).await
        }
        ["wallet-enrollments", id, "credential"] if method == Method::POST => {
            let id = uid(id)?;
            if let Some(value) = super::wallet_provisioning::dashboard::submit_credential(
                state, headers, org, id, &body, request,
            )
            .await?
            {
                return Ok(value);
            }
            provision(state, headers, org, id, body, request).await
        }
        ["wallet-enrollments", id, "reconcile"] if method == Method::POST => {
            let _: Empty = parse(body)?;
            reconcile(state, headers, org, uid(id)?, request).await
        }
        _ => Err(missing()),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
async fn begin(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if body.get("authorization_method").and_then(Value::as_str) == Some("browser_key") {
        return super::browser_wallets::begin(state, headers, org, body, request).await;
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        customer_reference: String,
    }
    let input: Input = parse(body)?;
    reference(&input.customer_reference)?;
    let key = idempotency(headers)?;
    let sha = crypto::hash(&input.customer_reference);
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, true).await?;
    let s = session(&mut tx, headers, true, &state.config).await?;
    let manual = super::manual_wallets::target(&state.config, org, s.user_id);
    if manual.is_some() {
        // Serialize manual enrollment admission, before the idempotency read.
        // The ordinary provider path keeps its existing lock behavior.
        db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .execute(&mut *tx)
            .await?;
    }
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_wallet_enrollments WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&key).fetch_optional(&mut *tx).await?{
        if original!=sha{return Err(conflict("idempotency key identifies another wallet enrollment"));}
        tx.commit().await?;return enrollment(state,org,id).await;
    }
    super::wallet_provisioning::check_workspace_capacity(&mut tx, &state.config, org, 1).await?;
    super::subscriptions::require_new_chargeable(&mut tx, &state.config, org).await?;
    if let Some((scope, _)) = &manual {
        let consumed = super::manual_wallets::consumed(&mut tx, scope).await?;
        if consumed {
            return Err(conflict(
                "inspect the original manually approved customer enrollment",
            ));
        }
    }
    if manual.is_none() {
        approved_provider(&state.config).await?;
    }
    let continuation_candidate = manual
        .as_ref()
        .and_then(|(s, _)| s.continuation_id.map(|_| s.attempt_id));
    db::query("UPDATE native_wallet_enrollments SET state='expired',last_code='credential_window_expired',updated_at=now() WHERE organization_id=$1 AND state='awaiting_credential' AND expires_at<=now() AND ($2::uuid IS NULL OR manual_attempt_id=$2)").bind(org).bind(continuation_candidate).execute(&mut *tx).await?;
    let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE organization_id=$1 AND customer_reference=$2 AND state NOT IN ('expired','cancelled_authorization'))").bind(org).bind(&input.customer_reference).fetch_one(&mut *tx).await?;
    if existing {
        return Err(conflict("inspect the original customer wallet enrollment"));
    }
    let id = Uuid::new_v4();
    let challenge = BASE64URL_NOPAD
        .encode(&azums_providers::native::unhex(&crypto::random_token()).map_err(|_| internal())?);
    db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,manual_attempt_id,manual_parent,manual_scope_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,'awaiting_credential',$10,$11,$12)").bind(id).bind(org).bind(s.user_id).bind(&state.config.environment).bind(&input.customer_reference).bind(key).bind(sha).bind(challenge).bind(&state.config.browser_origin).bind(manual.as_ref().map(|(s,_)|s.attempt_id)).bind(manual.as_ref().map(|(s,_)|s.provider_parent)).bind(manual.as_ref().map(|(_,sha)|sha)).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        s.user_id,
        "wallet.customer_passkey_requested",
        id,
        request,
        json!({"mainnet_enabled":false}),
    )
    .await?;
    tx.commit().await?;
    enrollment(state, org, id).await
}
pub(super) async fn enrollment(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let row=db::query("SELECT id,created_by,authorization_method,browser_public_key,customer_reference,state,challenge,expected_origin,credential_id,provider_suborganization,provider_wallet,provider_customer_root,dispatch_attempts,last_code,to_char(expires_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') AS expires_at,expires_at>now() AS unexpired,EXISTS(SELECT d.enrollment_id FROM native_browser_provisioner_dispatches d WHERE d.enrollment_id=e.id AND d.organization_id=e.organization_id) AS service_dispatch FROM native_wallet_enrollments e WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let authorization_method: String = row.try_get("authorization_method")?;
    let browser_public_key: Option<String> = row.try_get("browser_public_key")?;
    let mut status: String = row.try_get("state")?;
    let mut attempts: i32 = row.try_get("dispatch_attempts")?;
    if row.try_get::<bool, _>("service_dispatch")? {
        attempts = attempts.max(1);
        if status == "awaiting_manual_approval" {
            status = "unknown_outcome".to_owned();
        }
    }
    let challenge: String = row.try_get("challenge")?;
    let origin: String = row.try_get("expected_origin")?;
    let rp = reqwest::Url::parse(&origin)
        .ok()
        .and_then(|v| v.host_str().map(str::to_owned))
        .ok_or_else(internal)?;
    Ok(
        json!({"id":id,"customer_reference":row.try_get::<String,_>("customer_reference")?,"state":status,"credential_id":row.try_get::<Option<String>,_>("credential_id")?,"provider_suborganization":row.try_get::<Option<Uuid>,_>("provider_suborganization")?,"provider_wallet":row.try_get::<Option<Uuid>,_>("provider_wallet")?,"dispatch_attempts":attempts,"last_code":row.try_get::<String,_>("last_code")?,"expires_at":row.try_get::<String,_>("expires_at")?,"unexpired":row.try_get::<bool,_>("unexpired")?,"authorization_method":authorization_method,"browser_public_key":browser_public_key,"registration_body":if authorization_method=="browser_key"{Some(super::browser_wallets::registration_body(org,row.try_get::<Uuid,_>("created_by")?,id,&origin,browser_public_key.as_deref().ok_or_else(internal)?,&challenge))}else{None},"creation_options":if authorization_method=="passkey" && status=="awaiting_credential"{json!({"challenge":challenge,"rp":{"id":rp,"name":"Azums Wallets"},"user":{"id":BASE64URL_NOPAD.encode(id.as_bytes()),"name":format!("azums-wallet-{id}"),"displayName":"Azums customer wallet"},"pubKeyCredParams":[{"type":"public-key","alg":-7}],"authenticatorSelection":{"residentKey":"required","userVerification":"required"},"attestation":"none","timeout":60000})}else{Value::Null},"testnet":true,"mainnet_enabled":false}),
    )
}
async fn provision(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if super::browser_wallets::method(state, org, id).await? == "browser_key" {
        return super::browser_wallets::provision(state, headers, org, id, body, request).await;
    }
    let attestation: Attestation = parse(body)?;
    let encoded = attestation.registration_json().map_err(|_| internal())?;
    let sha = crypto::hash(&encoded);
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, true).await?;
    let s = session(&mut tx, headers, true, &state.config).await?;
    let row=db::query("SELECT state,created_by,challenge,expected_origin,attestation_sha256,manual_attempt_id,manual_parent,manual_scope_sha256,expires_at>now() AS unexpired FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if row.try_get::<Uuid, _>("created_by")? != s.user_id {
        return Err(denied("original customer enrollment session required"));
    }
    if row.try_get::<String, _>("state")? != "awaiting_credential" {
        if row
            .try_get::<Option<String>, _>("attestation_sha256")?
            .as_deref()
            != Some(sha.as_str())
        {
            return Err(conflict("original customer credential is immutable"));
        }
        tx.commit().await?;
        return enrollment(state, org, id).await;
    }
    if !row.try_get::<bool, _>("unexpired")? {
        return Err(conflict("customer credential challenge expired"));
    }
    let challenge: String = row.try_get("challenge")?;
    let origin: String = row.try_get("expected_origin")?;
    attestation.validate(&challenge, &origin).map_err(bad)?;
    if let Some(attempt) = row.try_get::<Option<Uuid>, _>("manual_attempt_id")? {
        let (scope, scope_sha) =
            super::manual_wallets::target(&state.config, org, s.user_id).ok_or_else(unavailable)?;
        if scope.attempt_id != attempt
            || row.try_get::<Option<Uuid>, _>("manual_parent")? != Some(scope.provider_parent)
            || row
                .try_get::<Option<String>, _>("manual_scope_sha256")?
                .as_deref()
                != Some(&scope_sha)
        {
            return Err(conflict("original manual enrollment scope differs"));
        }
        let cipher = crypto::seal(
            &state.config.identity_key,
            &format!("wallet-attestation:{org}:{id}"),
            encoded.as_bytes(),
        )
        .map_err(|_| internal())?;
        db::query("UPDATE native_wallet_enrollments SET state='awaiting_manual_approval',credential_id=$3,attestation_sha256=$4,attestation_cipher=$5,last_code='customer_passkey_ready_for_manual_approval',updated_at=now() WHERE organization_id=$1 AND id=$2 AND state='awaiting_credential'")
            .bind(org).bind(id).bind(&attestation.credential_id).bind(sha).bind(cipher).execute(&mut *tx).await?;
        audit(&mut tx,Some(org),s.user_id,"wallet.manual_passkey_ready",id,request,json!({"attempt_id":attempt,"provider_creation_submitted":false,"signing_authority_granted":false})).await?;
        tx.commit().await?;
        return enrollment(state, org, id).await;
    }
    // Original responses remain replayable after the bounded permission ends.
    // A fresh provider check is required only before the one external dispatch.
    super::subscriptions::require_new_chargeable(&mut tx, &state.config, org).await?;
    let (p, a, approval_sha) = approved_provider(&state.config).await?;
    reserve_approval(&mut tx, &a, &approval_sha).await?;
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("wallet-attestation:{org}:{id}"),
        encoded.as_bytes(),
    )
    .map_err(|_| internal())?;
    db::query("UPDATE native_wallet_enrollments SET state='dispatching',credential_id=$3,attestation_sha256=$4,attestation_cipher=$5,approval_id=$6,dispatch_attempts=1,last_code='provider_create_dispatch_persisted',updated_at=now() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(&attestation.credential_id).bind(sha).bind(cipher).bind(a.id).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        s.user_id,
        "wallet.native_creation_dispatched",
        id,
        request,
        json!({"approval_id":a.id,"customer_key_received":false}),
    )
    .await?;
    tx.commit().await?;
    // The durable boundary is above. No error, timeout or expired session permits another POST.
    let response = p
        .create_passkey_customer(id, &challenge, &origin, &attestation)
        .await;
    db::query("UPDATE native_wallet_enrollments SET state='unknown_outcome',last_code='lookup_original_customer_required',updated_at=now() WHERE organization_id=$1 AND id=$2 AND state='dispatching'").bind(org).bind(id).execute(&state.pool).await?;
    if let Ok(value) = response
        && value.pointer("/activity/status").and_then(Value::as_str)
            == Some("ACTIVITY_STATUS_COMPLETED")
    {
        let result = value
            .pointer("/activity/result/createSubOrganizationResultV8")
            .ok_or_else(unavailable)?;
        let child = uid(result["subOrganizationId"]
            .as_str()
            .ok_or_else(unavailable)?)?;
        let wallet = uid(result["wallet"]["walletId"]
            .as_str()
            .ok_or_else(unavailable)?)?;
        let activity = uid(value["activity"]["id"].as_str().ok_or_else(unavailable)?)?;
        db::query("UPDATE native_wallet_enrollments SET provider_suborganization=$3,provider_wallet=$4,provider_activity=$5,updated_at=now() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(child).bind(wallet).bind(activity).execute(&state.pool).await?;
        bind_verified(
            state,
            headers,
            &p,
            CustomerBinding {
                org,
                id,
                child,
                wallet: Some(wallet),
                credential: &attestation.credential_id,
                manual_resolution: None,
                request,
            },
        )
        .await?;
    }
    enrollment(state, org, id).await
}
pub(super) async fn retain_completed_creation(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    provider: &Turnkey,
    credential: &str,
    value: &Value,
    request: Uuid,
) -> Result<()> {
    let activity = &value["activity"];
    if activity["status"] != "ACTIVITY_STATUS_COMPLETED" {
        return Ok(());
    }
    if activity["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
        || activity["organizationId"] != provider.organization.to_string()
    {
        return Err(conflict(
            "provider creation activity differs from the original request",
        ));
    }
    let result = activity
        .pointer("/result/createSubOrganizationResultV8")
        .ok_or_else(unavailable)?;
    let child = uid(result["subOrganizationId"]
        .as_str()
        .ok_or_else(unavailable)?)?;
    let wallet = uid(result["wallet"]["walletId"]
        .as_str()
        .ok_or_else(unavailable)?)?;
    let activity_id = uid(activity["id"].as_str().ok_or_else(unavailable)?)?;
    db::query("UPDATE native_wallet_enrollments SET provider_suborganization=$3,provider_wallet=$4,provider_activity=$5,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='unknown_outcome'")
        .bind(org).bind(id).bind(child).bind(wallet).bind(activity_id).execute(&state.pool).await?;
    bind_verified(
        state,
        headers,
        provider,
        CustomerBinding {
            org,
            id,
            child,
            wallet: Some(wallet),
            credential,
            manual_resolution: None,
            request,
        },
    )
    .await
}

struct CustomerBinding<'a> {
    org: Uuid,
    id: Uuid,
    child: Uuid,
    wallet: Option<Uuid>,
    credential: &'a str,
    manual_resolution: Option<(Uuid, Uuid)>,
    request: Uuid,
}
async fn bind_verified(
    state: &IdentityState,
    headers: &HeaderMap,
    p: &Turnkey,
    binding: CustomerBinding<'_>,
) -> Result<()> {
    let CustomerBinding {
        org,
        id,
        child,
        wallet,
        credential,
        manual_resolution,
        request,
    } = binding;
    let method = super::browser_wallets::method(state, org, id).await?;
    let verified = inspect_customer(p, &method, child, credential, wallet)
        .await
        .map_err(|_| unavailable())?;
    let wallet = uid(verified["provider_wallet"]
        .as_str()
        .ok_or_else(unavailable)?)?;
    let root = uid(verified["customer_root"].as_str().ok_or_else(unavailable)?)?;
    let accounts = verified["accounts"].as_array().ok_or_else(unavailable)?;
    for account in accounts.iter().filter(|_| manual_resolution.is_none()) {
        let address = account["address"].as_str().ok_or_else(unavailable)?;
        let keccak = account["network"] == "base_sepolia";
        p.test_platform_signature_denial(
            child,
            address,
            format!("AZUMS_CUSTOMER_ENROLLMENT_CONTROL_NOT_A_TRANSACTION:{org}:{id}").as_bytes(),
            keccak,
        )
        .await
        .map_err(|_| unavailable())?;
    }
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, true).await?;
    let s = session(&mut tx, headers, true, &state.config).await?;
    let creator:Uuid=db::query_scalar("SELECT created_by FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if creator != s.user_id {
        return Err(denied("original customer enrollment authority required"));
    }
    if let Some((attempt, activity)) = manual_resolution {
        let resolved:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions r JOIN native_wallet_enrollments e ON e.id=r.enrollment_id AND e.organization_id=r.organization_id WHERE r.attempt_id=$1 AND r.organization_id=$2 AND r.enrollment_id=$3 AND r.provider_activity=$4 AND r.provider_child=$5 AND r.provider_wallet=$6 AND e.manual_attempt_id=r.attempt_id AND e.manual_parent=$7)")
            .bind(attempt).bind(org).bind(id).bind(activity).bind(child).bind(wallet).bind(p.organization).fetch_one(&mut *tx).await?;
        if !resolved {
            return Err(conflict("verified original manual resolution is required"));
        }
        db::query("UPDATE native_wallet_enrollments SET provider_activity=$3 WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(activity).execute(&mut *tx).await?;
    }
    for account in accounts {
        let provider_account = uid(account["provider_account_id"]
            .as_str()
            .ok_or_else(unavailable)?)?;
        let network = account["network"].as_str().ok_or_else(unavailable)?;
        let address = account["address"].as_str().ok_or_else(unavailable)?;
        let address = if network == "base_sepolia" {
            address.to_ascii_lowercase()
        } else {
            address.to_owned()
        };
        db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging',$4,$5,$6) ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(id).bind(network).bind(provider_account).bind(&address).execute(&mut *tx).await?;
        let valid:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=$1 AND enrollment_id=$2 AND network=$3 AND provider_account_id=$4 AND address=$5)").bind(org).bind(id).bind(network).bind(provider_account).bind(address).fetch_one(&mut *tx).await?;
        if !valid {
            return Err(conflict(
                "provider wallet identity cannot cross customer or tenant boundaries",
            ));
        }
    }
    let connected=db::query("UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$3,provider_wallet=$4,provider_customer_root=$5,last_code=$6,updated_at=now() WHERE organization_id=$1 AND id=$2 AND (state IN ('dispatching','unknown_outcome','connected','awaiting_manual_approval') OR (state='expired' AND $7 AND turnkey_finalization_resolution_ready(native_wallet_enrollments)))").bind(org).bind(id).bind(child).bind(wallet).bind(root).bind(if manual_resolution.is_some(){"customer_root_and_manual_device_approval_verified"}else{"customer_root_and_platform_denials_verified"}).bind(manual_resolution.is_some()).execute(&mut *tx).await?.rows_affected();
    if connected != 1 {
        return Err(conflict(
            "original verified wallet connection is unavailable",
        ));
    }
    audit(
        &mut tx,
        Some(org),
        s.user_id,
        "wallet.native_customer_connected",
        id,
        request,
        json!({"customer_root_verified":true,"mainnet_enabled":false}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}
async fn reconcile(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    request: Uuid,
) -> Result<Value> {
    let browser_method: String = db::query_scalar(
        "SELECT browser_provisioning_method FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2",
    )
    .bind(org)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(missing)?;
    if browser_method == "scaled_browser" {
        return Err(conflict("use the original wallet provisioning job"));
    }
    if browser_method == "manual_oneoff" {
        return enrollment(state, org, id).await;
    }
    let p = provider(&state.config)?;
    let row=db::query("SELECT state,authorization_method,credential_id,provider_suborganization,provider_wallet,manual_attempt_id FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if let Some(attempt) = row.try_get::<Option<Uuid>, _>("manual_attempt_id")? {
        let result:Option<(Uuid,Uuid,Uuid)>=db::query_as("SELECT provider_activity,provider_child,provider_wallet FROM turnkey_oneoff_resolutions WHERE attempt_id=$1 AND organization_id=$2 AND enrollment_id=$3").bind(attempt).bind(org).bind(id).fetch_optional(&state.pool).await?;
        if let Some((activity, child, wallet)) = result {
            let credential: String = row
                .try_get::<Option<String>, _>("credential_id")?
                .ok_or_else(unavailable)?;
            bind_verified(
                state,
                headers,
                &p,
                CustomerBinding {
                    org,
                    id,
                    child,
                    wallet: Some(wallet),
                    credential: &credential,
                    manual_resolution: Some((attempt, activity)),
                    request,
                },
            )
            .await?;
        }
        return enrollment(state, org, id).await;
    }
    let status: String = row.try_get("state")?;
    if !matches!(
        status.as_str(),
        "dispatching" | "unknown_outcome" | "connected"
    ) {
        return enrollment(state, org, id).await;
    }
    let credential: String = row
        .try_get::<Option<String>, _>("credential_id")?
        .ok_or_else(unavailable)?;
    let child = if let Some(child) = row.try_get::<Option<Uuid>, _>("provider_suborganization")? {
        Some(child)
    } else {
        let found = if row.try_get::<String, _>("authorization_method")? == "browser_key" {
            p.find_browser_customer(&credential).await
        } else {
            p.find_customer_credential(&credential).await
        }
        .map_err(|_| unavailable())?;
        let ids = found["organizationIds"]
            .as_array()
            .ok_or_else(unavailable)?;
        match ids.len() {
            0 => None,
            1 => Some(uid(ids[0].as_str().ok_or_else(unavailable)?)?),
            _ => {
                return Err(conflict(
                    "ambiguous original provider outcome requires review",
                ));
            }
        }
    };
    if let Some(child) = child {
        bind_verified(
            state,
            headers,
            &p,
            CustomerBinding {
                org,
                id,
                child,
                wallet: row.try_get("provider_wallet")?,
                credential: &credential,
                manual_resolution: None,
                request,
            },
        )
        .await?;
    }
    enrollment(state, org, id).await
}
async fn wallets(state: &IdentityState, org: Uuid, target: Option<Uuid>) -> Result<Value> {
    pagination::read_default(state, org, target).await
}
async fn refresh_balance(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    request: Uuid,
) -> Result<Value> {
    let p = alchemy(&state.config)?;
    let turnkey = provider(&state.config)?;
    let r=db::query("SELECT w.network,w.address,e.id AS enrollment,e.authorization_method,e.credential_id,e.provider_suborganization,e.provider_wallet,e.state FROM native_wallet_accounts w JOIN native_wallet_enrollments e ON e.organization_id=w.organization_id AND e.id=w.enrollment_id WHERE w.organization_id=$1 AND w.id=$2 AND w.environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let child: Uuid = r.try_get("provider_suborganization")?;
    let wallet: Uuid = r.try_get("provider_wallet")?;
    let credential: String = r.try_get("credential_id")?;
    if r.try_get::<String, _>("state")? != "connected" {
        return Err(denied("customer wallet control requires review"));
    }
    let method: String = r.try_get("authorization_method")?;
    if let Err(reason) = inspect_customer(&turnkey, &method, child, &credential, Some(wallet)).await
    {
        if super::native_observer::control_changed(reason) {
            db::query("UPDATE native_wallet_enrollments SET state='quarantined',last_code='customer_control_changed',updated_at=now() WHERE organization_id=$1 AND id=$2 AND state='connected'").bind(org).bind(r.try_get::<Uuid,_>("enrollment")?).execute(&state.pool).await?;
            return Err(denied(
                "customer wallet control changed; wallet quarantined",
            ));
        }
        return Err(unavailable());
    }
    let network: Network = serde_json::from_value(json!(r.try_get::<String, _>("network")?))
        .map_err(|_| internal())?;
    let value = p
        .wallet_balances(network, &r.try_get::<String, _>("address")?)
        .await
        .map_err(|_| unavailable())?;
    let document = serde_json::to_string(&value).map_err(|_| internal())?;
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, true).await?;
    let s = session(&mut tx, headers, true, &state.config).await?;
    db::query("INSERT INTO native_wallet_observations(id,organization_id,wallet_id,document,document_sha256) VALUES($1,$2,$3,$4,$5)").bind(Uuid::new_v4()).bind(org).bind(id).bind(&document).bind(crypto::hash(&document)).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        s.user_id,
        "wallet.native_balance_observed",
        id,
        request,
        json!({"source":"alchemy","ledger_credit_created":false}),
    )
    .await?;
    tx.commit().await?;
    wallets(state, org, Some(id)).await
}

#[cfg(test)]
pub(super) async fn assert_storage_boundaries(pool: &PgPool, org: Uuid, buyer: Uuid) {
    fn need<T, E>(v: std::result::Result<T, E>) -> T {
        v.unwrap_or_else(|_| panic!("isolated native storage boundary"))
    }
    let other = Uuid::new_v4();
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated native other tenant')")
            .bind(other)
            .execute(pool)
            .await,
    );
    let epoch: i64 = need(
        db::query_scalar("SELECT extract(epoch FROM now())::bigint")
            .fetch_one(pool)
            .await,
    );
    let a = Approval {
        id: Uuid::new_v4(),
        environment: "staging".into(),
        parent_organization: Uuid::new_v4(),
        platform_user: Uuid::new_v4(),
        policy_id: Uuid::new_v4(),
        issued_epoch: epoch - 60,
        expires_epoch: epoch + 1800,
        maximum_creations: 1,
        policy_time: "isolated local test".into(),
    };
    let sha = "a".repeat(64);
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    for (id, label) in [(first, "first"), (second, "second")] {
        need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state) VALUES($1,$2,$3,'staging',$4,$5,$5,'isolated-challenge','https://staging.getazums.com','awaiting_credential')").bind(id).bind(org).bind(buyer).bind(label).bind(crypto::hash(label)).execute(pool).await);
    }
    async fn dispatch(pool: &PgPool, a: &Approval, sha: &str, id: Uuid) -> bool {
        let Ok(mut tx) = pool.begin().await else {
            return false;
        };
        if reserve_approval(&mut tx, a, sha).await.is_err() {
            return false;
        }
        if db::query("UPDATE native_wallet_enrollments SET state='dispatching',credential_id=$2,attestation_sha256=$3,attestation_cipher=$4,approval_id=$5,dispatch_attempts=1 WHERE id=$1").bind(id).bind(id.to_string()).bind(sha).bind(vec![1_u8,2,3]).bind(a.id).execute(&mut *tx).await.is_err(){return false;}
        tx.commit().await.is_ok()
    }
    let (x, y) = tokio::join!(
        dispatch(pool, &a, &sha, first),
        dispatch(pool, &a, &sha, second)
    );
    assert_ne!(
        x, y,
        "one bounded creation admitted across concurrent requests"
    );
    let winner = if x { first } else { second };
    need(
        db::query("UPDATE native_wallet_enrollments SET state='unknown_outcome' WHERE id=$1")
            .bind(winner)
            .execute(pool)
            .await,
    );
    assert!(
        !dispatch(pool, &a, &sha, if x { second } else { first }).await,
        "unknown results consume the allowance"
    );
    assert!(
        db::query("UPDATE native_wallet_enrollments SET dispatch_attempts=0 WHERE id=$1")
            .bind(winner)
            .execute(pool)
            .await
            .is_err()
    );
    assert!(
        db::query("UPDATE native_wallet_enrollments SET customer_reference='rebound' WHERE id=$1")
            .bind(winner)
            .execute(pool)
            .await
            .is_err()
    );
    let wallet = Uuid::new_v4();
    assert!(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,'0x123')").bind(wallet).bind(other).bind(winner).bind(Uuid::new_v4()).execute(pool).await.is_err(),"cross-tenant provider binding rejected");
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,'0x123')").bind(wallet).bind(org).bind(winner).bind(Uuid::new_v4()).execute(pool).await);
    assert!(
        db::query("UPDATE native_wallet_accounts SET organization_id=$2 WHERE id=$1")
            .bind(wallet)
            .bind(other)
            .execute(pool)
            .await
            .is_err()
    );
    assert!(db::query("INSERT INTO native_wallet_observations(id,organization_id,wallet_id,document,document_sha256) VALUES($1,$2,$3,'{}',$4)").bind(Uuid::new_v4()).bind(other).bind(wallet).bind(&sha).execute(pool).await.is_err());
    assert!(
        db::query("DELETE FROM native_provisioning_approvals WHERE id=$1")
            .bind(a.id)
            .execute(pool)
            .await
            .is_err()
    );
}
