//! Customer-held P-256 browser credentials. No private key reaches this service.
use super::*;
use azums_providers::browser_key::{self, BrowserProof};
use data_encoding::BASE64URL_NOPAD;

pub(super) fn enabled(config: &Config) -> bool {
    #[cfg(test)]
    if config.environment == "staging" && local_financial_system::active() {
        return true;
    }
    config.environment == "staging"
        && std::env::var("AZUMS_BROWSER_WALLET_KEYS_ENABLED").as_deref() == Ok("true")
}

pub(super) fn registration_body(
    org: Uuid,
    user: Uuid,
    enrollment: Uuid,
    origin: &str,
    public: &str,
    challenge: &str,
) -> String {
    json!({"purpose":"AZUMS_BROWSER_KEY_REGISTRATION_V1","org_id":org,"user_id":user,
      "enrollment_id":enrollment,"origin":origin,"public_key":public,"challenge":challenge})
    .to_string()
}

pub(super) async fn method(state: &IdentityState, org: Uuid, enrollment: Uuid) -> Result<String> {
    db::query_scalar("SELECT authorization_method FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2")
        .bind(org).bind(enrollment).fetch_optional(&state.pool).await?.ok_or_else(missing)
}

pub(super) async fn registered_public_on(
    conn: &mut PgConnection,
    org: Uuid,
    enrollment: Uuid,
) -> Result<Option<String>> {
    Ok(db::query_scalar("SELECT k.public_key FROM native_browser_wallet_registrations k JOIN native_wallet_enrollments e ON e.organization_id=k.organization_id AND e.id=k.enrollment_id WHERE k.organization_id=$1 AND k.enrollment_id=$2 AND e.authorization_method='browser_key' AND e.state='connected' AND e.created_by=k.created_by AND e.browser_public_key=k.public_key AND e.attestation_sha256=k.registration_sha256")
        .bind(org).bind(enrollment).fetch_optional(conn).await?)
}

pub(super) async fn begin(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if !enabled(&state.config) {
        return Err(denied("browser wallet enrollment is not enabled"));
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        customer_reference: String,
        authorization_method: String,
        browser_public_key: String,
        enrollment_id: Uuid,
    }
    let input: Input = parse(body)?;
    native_wallets::reference(&input.customer_reference)?;
    if input.authorization_method != "browser_key" || input.enrollment_id.is_nil() {
        return Err(bad("browser enrollment identity required"));
    }
    browser_key::validate_public_key(&input.browser_public_key).map_err(bad)?;
    let key = native_wallets::idempotency(headers)?;
    let sha=crypto::hash(&json!({"customer_reference":input.customer_reference,"authorization_method":"browser_key","browser_public_key":input.browser_public_key,"enrollment_id":input.enrollment_id}).to_string());
    let mut tx = state.pool.begin().await?;
    native_wallets::authorize(&mut tx, state, headers, org, true).await?;
    let user = session(&mut tx, headers, true, &state.config).await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_wallet_enrollments WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3")
        .bind(org).bind(&state.config.environment).bind(&key).fetch_optional(&mut *tx).await? {
        if original!=sha {return Err(conflict("original browser enrollment intent differs"));}
        tx.commit().await?;return native_wallets::enrollment(state,org,id).await;
    }
    let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE (organization_id=$1 AND customer_reference=$2 AND state NOT IN ('expired','cancelled_authorization')) OR id=$3)")
        .bind(org).bind(&input.customer_reference).bind(input.enrollment_id).fetch_one(&mut *tx).await?;
    if existing {
        return Err(conflict(
            "inspect the original wallet setup instead of replacing its key",
        ));
    }
    super::wallet_provisioning::check_workspace_capacity(&mut tx, &state.config, org, 1).await?;
    let provisioning_method = "manual_oneoff";
    #[cfg(test)]
    let provisioning_method = if local_financial_system::active()
        && std::env::var("AZUMS_TEST_BROWSER_PLATFORM_COMPATIBILITY").as_deref() == Ok("true")
    {
        "platform_approval"
    } else {
        provisioning_method
    };
    let challenge = BASE64URL_NOPAD
        .encode(&azums_providers::native::unhex(&crypto::random_token()).map_err(|_| internal())?);
    db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,authorization_method,browser_public_key,browser_provisioning_method,last_code) VALUES($1,$2,$3,'staging',$4,$5,$6,$7,$8,'awaiting_credential','browser_key',$9,$10,'customer_browser_key_registration_required')")
        .bind(input.enrollment_id).bind(org).bind(user.user_id).bind(input.customer_reference).bind(key).bind(sha).bind(challenge).bind(&state.config.browser_origin).bind(input.browser_public_key).bind(provisioning_method).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user.user_id,
        "wallet.browser_key_requested",
        input.enrollment_id,
        request,
        json!({"customer_private_key_received":false}),
    )
    .await?;
    tx.commit().await?;
    native_wallets::enrollment(state, org, input.enrollment_id).await
}

pub(super) async fn provision(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if !enabled(&state.config) {
        return Err(denied("browser wallet enrollment is not enabled"));
    }
    let proof: BrowserProof = parse(body)?;
    let mut tx = state.pool.begin().await?;
    native_wallets::authorize(&mut tx, state, headers, org, true).await?;
    let user = session(&mut tx, headers, true, &state.config).await?;
    let row=db::query("SELECT state,created_by,challenge,expected_origin,authorization_method,browser_public_key,browser_provisioning_method,attestation_sha256,expires_at>clock_timestamp() AS valid FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 FOR UPDATE")
        .bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if row.try_get::<Uuid, _>("created_by")? != user.user_id
        || row.try_get::<String, _>("authorization_method")? != "browser_key"
    {
        return Err(denied("original browser wallet owner required"));
    }
    if row.try_get::<String, _>("browser_provisioning_method")? == "scaled_browser" {
        return Err(conflict("use the original wallet provisioning job"));
    }
    let public: String = row.try_get("browser_public_key")?;
    let original = registration_body(
        org,
        user.user_id,
        id,
        &row.try_get::<String, _>("expected_origin")?,
        &public,
        &row.try_get::<String, _>("challenge")?,
    );
    browser_key::verify(original.as_bytes(), &public, &proof).map_err(bad)?;
    let registration_sha = crypto::hash(&original);
    if row.try_get::<String, _>("state")? != "awaiting_credential" {
        if row
            .try_get::<Option<String>, _>("attestation_sha256")?
            .as_deref()
            != Some(&registration_sha)
        {
            return Err(conflict("original browser credential differs"));
        }
        tx.commit().await?;
        return native_wallets::enrollment(state, org, id).await;
    }
    if !row.try_get::<bool, _>("valid")? {
        return Err(conflict("browser credential challenge expired"));
    }
    subscriptions::require_new_chargeable(&mut tx, &state.config, org).await?;
    let manual = row.try_get::<String, _>("browser_provisioning_method")? == "manual_oneoff";
    let automatic = if manual {
        None
    } else {
        let unresolved:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE organization_id=$1 AND id<>$2 AND state IN ('dispatching','unknown_outcome','awaiting_manual_approval'))").bind(org).bind(id).fetch_one(&mut *tx).await?;
        if unresolved {
            return Err(conflict(
                "reconcile the original unresolved wallet before any new provider creation",
            ));
        }
        let (provider, approval, approval_sha) =
            native_wallets::approved_provider(&state.config).await?;
        native_wallets::reserve_approval(&mut tx, &approval, &approval_sha).await?;
        Some((provider, approval))
    };
    let compressed = browser_key::validate_public_key(&public).map_err(bad)?;
    // This is a PUBLIC browser registration envelope, explicitly not WebAuthn.
    let encoded =
        json!({"authorization_method":"browser_key","registration_body":original,"proof":proof})
            .to_string();
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("wallet-attestation:{org}:{id}"),
        encoded.as_bytes(),
    )
    .map_err(|_| internal())?;
    if manual {
        db::query("UPDATE native_wallet_enrollments SET state='awaiting_manual_approval',credential_id=$3,attestation_sha256=$4,attestation_cipher=$5,last_code='customer_browser_key_ready_for_oneoff',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_credential'")
            .bind(org).bind(id).bind(&compressed).bind(&registration_sha).bind(cipher).execute(&mut *tx).await?;
    } else {
        let (_, approval) = automatic.as_ref().ok_or_else(internal)?;
        db::query("UPDATE native_wallet_enrollments SET state='dispatching',credential_id=$3,attestation_sha256=$4,attestation_cipher=$5,approval_id=$6,dispatch_attempts=1,last_code='browser_provider_create_dispatch_persisted',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_credential'")
            .bind(org).bind(id).bind(&compressed).bind(&registration_sha).bind(cipher).bind(approval.id).execute(&mut *tx).await?;
    }
    db::query("INSERT INTO native_browser_wallet_registrations(organization_id,enrollment_id,created_by,public_key,public_key_sha256,registration_document,registration_sha256,proof_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(org).bind(id).bind(user.user_id).bind(&public).bind(crypto::hash(&public)).bind(&original).bind(registration_sha).bind(crypto::hash(&serde_json::to_string(&proof).map_err(|_| internal())?)).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user.user_id,
        if manual { "wallet.browser_key_registered" } else { "wallet.browser_creation_dispatched" },
        id,
        request,
        json!({"approval_id":automatic.as_ref().map(|(_,a)|a.id),"customer_private_key_received":false,"provider_creation_submitted":!manual}),
    )
    .await?;
    tx.commit().await?;
    if manual {
        return native_wallets::enrollment(state, org, id).await;
    }
    let (provider, _) = automatic.ok_or_else(internal)?;
    let response = provider
        .create_customer(&format!("Azums browser {id}"), &compressed)
        .await;
    db::query("UPDATE native_wallet_enrollments SET state='unknown_outcome',last_code='lookup_original_browser_key_required',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='dispatching'")
        .bind(org).bind(id).execute(&state.pool).await?;
    if let Ok(value) = response {
        native_wallets::retain_completed_creation(
            state,
            headers,
            org,
            id,
            &provider,
            &compressed,
            &value,
            request,
        )
        .await?;
    }
    native_wallets::enrollment(state, org, id).await
}

struct Context {
    enrollment: Uuid,
    owner: Uuid,
    public: String,
    registration_sha: String,
    credential: String,
    child: Uuid,
    wallet: Uuid,
}

async fn context(state: &IdentityState, h: &HeaderMap, org: Uuid, wallet: Uuid) -> Result<Context> {
    if !enabled(&state.config) {
        return Err(denied("browser wallet authorization is paused"));
    }
    let mut conn = state.pool.acquire().await?;
    let actor = operations::authenticate_org(&mut conn, h, org, &state.config).await?;
    operations::require(&actor, "wallets:write", true)?;
    let user = session(&mut conn, h, true, &state.config).await?;
    let row=db::query("SELECT e.id,e.created_by,e.credential_id,e.provider_suborganization,e.provider_wallet,k.public_key,k.registration_sha256 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id JOIN native_browser_wallet_registrations k ON k.enrollment_id=e.id AND k.organization_id=e.organization_id WHERE a.organization_id=$1 AND a.id=$2 AND e.state='connected' AND e.authorization_method='browser_key' AND e.created_by=k.created_by AND e.browser_public_key=k.public_key AND e.attestation_sha256=k.registration_sha256 AND a.environment='staging'")
        .bind(org).bind(wallet).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
    let owner: Uuid = row.try_get("created_by")?;
    if owner != user.user_id {
        return Err(denied("original connected browser wallet owner required"));
    }
    Ok(Context {
        enrollment: row.try_get("id")?,
        owner,
        public: row.try_get("public_key")?,
        registration_sha: row.try_get("registration_sha256")?,
        credential: row.try_get("credential_id")?,
        child: row.try_get("provider_suborganization")?,
        wallet: row.try_get("provider_wallet")?,
    })
}

async fn lock_context(conn: &mut PgConnection, org: Uuid, c: &Context) -> Result<()> {
    let same:bool=db::query_scalar("SELECT state='connected' AND authorization_method='browser_key' AND created_by=$3 AND browser_public_key=$4 AND attestation_sha256=$5 AND provider_suborganization=$6 AND provider_wallet=$7 FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 FOR UPDATE")
        .bind(org).bind(c.enrollment).bind(c.owner).bind(&c.public).bind(&c.registration_sha).bind(c.child).bind(c.wallet).fetch_optional(conn).await?.ok_or_else(missing)?;
    if !same {
        return Err(conflict("original browser wallet context changed"));
    }
    Ok(())
}

pub(super) async fn ownership_read(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
) -> Result<Value> {
    let c = context(state, h, org, wallet).await?;
    let row:Option<String>=db::query_scalar("SELECT json_build_object('id',r.id,'wallet_id',r.wallet_id,'original_body',r.original_body,'expires_at_epoch',floor(extract(epoch FROM r.expires_at))::bigint,'unexpired',r.expires_at>clock_timestamp(),'consumed',EXISTS(SELECT 1 FROM native_browser_wallet_ownership_proofs p WHERE p.request_id=r.id))::text FROM native_wallet_ownership_requests r WHERE organization_id=$1 AND enrollment_id=$2 AND created_by=$3 AND wallet_id=$4 ORDER BY created_at DESC,id DESC LIMIT 1")
        .bind(org).bind(c.enrollment).bind(c.owner).bind(wallet).fetch_optional(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"wallet_id":wallet,"enrollment_id":c.enrollment,"ownership_verified":wallet_ownership::verified(state,org,c.enrollment).await?,"credential_id":c.credential,"rp_id":"staging.getazums.com","authorization_method":"browser_key","browser_public_key":c.public,"request":row.map(|v|serde_json::from_str::<Value>(&v).map_err(|_| internal())).transpose()?,"requires_customer_passkey":false,"authorizes_transactions":false,"server_now_epoch":now()}),
    )
}

pub(super) async fn ownership_begin(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
    body: Value,
) -> Result<Value> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = parse(body)?;
    let c = context(state, h, org, wallet).await?;
    let k = native_financial::key(h)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    lock_context(&mut tx, org, &c).await?;
    if let Some((_,target))=db::query_as::<_,(Uuid,Uuid)>("SELECT id,wallet_id FROM native_wallet_ownership_requests WHERE organization_id=$1 AND idempotency_hash=$2")
        .bind(org).bind(&k).fetch_optional(&mut *tx).await? {
        if target!=wallet{return Err(conflict("original ownership request targets another wallet"));}
        tx.commit().await?;return ownership_read(state,h,org,wallet).await;
    }
    let pending:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_ownership_requests r WHERE organization_id=$1 AND enrollment_id=$2 AND expires_at>clock_timestamp() AND NOT EXISTS(SELECT 1 FROM native_browser_wallet_ownership_proofs p WHERE p.request_id=r.id))")
        .bind(org).bind(c.enrollment).fetch_one(&mut *tx).await?;
    if pending {
        return Err(conflict("resume the original browser ownership request"));
    }
    let id = Uuid::new_v4();
    let original=json!({"purpose":"AZUMS_BROWSER_KEY_OWNERSHIP_V1","request_id":id,"organization_id":org,"enrollment_id":c.enrollment,"wallet_id":wallet,"provider_child":c.child,"provider_wallet":c.wallet,"public_key":c.public,"nonce":crypto::random_token(),"authorizes_transactions":false}).to_string();
    db::query("INSERT INTO native_wallet_ownership_requests(id,organization_id,enrollment_id,wallet_id,created_by,idempotency_hash,original_body,body_sha256,registration_sha256,public_key_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(id).bind(org).bind(c.enrollment).bind(wallet).bind(c.owner).bind(k).bind(&original).bind(crypto::hash(&original)).bind(&c.registration_sha).bind(crypto::hash(&c.public)).execute(&mut *tx).await?;
    tx.commit().await?;
    ownership_read(state, h, org, wallet).await
}

pub(super) async fn ownership_finish(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    wallet: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        request_id: Uuid,
        proof: BrowserProof,
    }
    let input: Input = parse(body)?;
    let c = context(state, h, org, wallet).await?;
    let digest = crypto::hash(&serde_json::to_string(&input.proof).map_err(|_| internal())?);
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    lock_context(&mut tx, org, &c).await?;
    let row=db::query("SELECT r.*,r.expires_at>clock_timestamp() AS valid,p.assertion_sha256 FROM native_wallet_ownership_requests r LEFT JOIN native_browser_wallet_ownership_proofs p ON p.request_id=r.id WHERE r.organization_id=$1 AND r.id=$2 AND r.wallet_id=$3 AND r.enrollment_id=$4 AND r.created_by=$5 FOR UPDATE OF r")
        .bind(org).bind(input.request_id).bind(wallet).bind(c.enrollment).bind(c.owner).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if let Some(old) = row.try_get::<Option<String>, _>("assertion_sha256")? {
        if old != digest {
            return Err(conflict(
                "original browser ownership proof cannot be replaced",
            ));
        }
        tx.commit().await?;
        return ownership_read(state, h, org, wallet).await;
    }
    let original: String = row.try_get("original_body")?;
    if !row.try_get::<bool, _>("valid")?
        || row.try_get::<String, _>("body_sha256")? != crypto::hash(&original)
        || row.try_get::<String, _>("registration_sha256")? != c.registration_sha
        || row.try_get::<String, _>("public_key_sha256")? != crypto::hash(&c.public)
    {
        return Err(conflict(
            "original browser ownership request expired or changed",
        ));
    }
    browser_key::verify(original.as_bytes(), &c.public, &input.proof).map_err(bad)?;
    db::query("INSERT INTO native_browser_wallet_ownership_proofs(request_id,organization_id,enrollment_id,public_key_sha256,assertion_sha256) VALUES($1,$2,$3,$4,$5)")
        .bind(input.request_id).bind(org).bind(c.enrollment).bind(crypto::hash(&c.public)).bind(digest).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        c.owner,
        "wallet.browser_control_verified",
        wallet,
        request,
        json!({"request_id":input.request_id,"authorizes_transactions":false}),
    )
    .await?;
    tx.commit().await?;
    ownership_read(state, h, org, wallet).await
}
