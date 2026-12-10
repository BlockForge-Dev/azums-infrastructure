use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    email: String,
    password: String,
    display_name: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    email: String,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Token {
    token: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Otp {
    code: Option<String>,
    recovery_code: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrgInput {
    name: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Invite {
    email: String,
    role: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberChange {
    role: String,
    active: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyInput {
    name: String,
    scopes: Vec<String>,
    environment: String,
    expires_in_seconds: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub(super) struct Principal {
    user: Uuid,
    role: String,
    key: Option<Uuid>,
    scopes: Vec<String>,
}
impl Principal {
    pub(super) fn user_id(&self) -> Uuid {
        self.user
    }

    pub(super) fn workflow_owner(&self) -> Option<Uuid> {
        self.key.is_none().then_some(self.user)
    }
}
pub(super) fn require(principal: &Principal, permission: &str, human: bool) -> Result<()> {
    if human && principal.key.is_some() {
        return Err(denied("this action requires a verified MFA user session"));
    }
    if !permissions(&principal.role).contains(&permission)
        || principal.key.is_some() && !principal.scopes.iter().any(|p| p == permission)
    {
        return Err(denied("permission or API scope is insufficient"));
    }
    Ok(())
}

pub(super) async fn authenticate_org(
    conn: &mut PgConnection,
    headers: &HeaderMap,
    org: Uuid,
    config: &Config,
) -> Result<Principal> {
    if let Some(bearer) = headers.get("authorization").and_then(|h| h.to_str().ok()) {
        let prefix = azums_platform::runtime::api_key_prefix(&config.environment);
        let token = bearer
            .strip_prefix("Bearer ")
            .and_then(|token| token.strip_prefix(prefix))
            .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(unauthorized)?;
        let row=db::query("SELECT k.id,k.organization_id,k.created_by,k.scopes,m.role FROM iam_api_keys k JOIN iam_memberships m ON m.organization_id=k.organization_id AND m.user_id=k.created_by AND m.active JOIN iam_users u ON u.id=m.user_id WHERE k.token_hash=$1 AND k.environment=$2 AND k.revoked_at IS NULL AND k.expires_at>now() AND u.email_verified AND u.mfa_cipher IS NOT NULL")
            .bind(crypto::hash(&format!("{prefix}{token}"))).bind(azums_platform::runtime::credential_environment(&config.environment)).fetch_optional(&mut *conn).await?.ok_or_else(unauthorized)?;
        let key: Uuid = row.try_get("id")?;
        let bound: Uuid = row.try_get("organization_id")?;
        if bound != org {
            return Err(missing());
        }
        // Credential validity and tenant scopes remain authoritative after a
        // subscription expires. Commercial gates belong to new chargeable work;
        // monitoring, recovery, records and exports must retain scoped access.
        // Persist quota independently of the application transaction: denied/rate-limited calls still count.
        let result = Principal {
            user: row.try_get("created_by")?,
            role: row.try_get("role")?,
            key: Some(key),
            scopes: row.try_get("scopes")?,
        };
        Ok(result)
    } else {
        let user = session(conn, headers, true, config).await?;
        let role: Option<String> = db::query_scalar(
            "SELECT role FROM iam_memberships WHERE organization_id=$1 AND user_id=$2 AND active",
        )
        .bind(org)
        .bind(user.user_id)
        .fetch_optional(conn)
        .await?;
        Ok(Principal {
            user: user.user_id,
            role: role.ok_or_else(missing)?,
            key: None,
            scopes: vec![],
        })
    }
}

pub(super) async fn execute(
    state: &IdentityState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    if staff::path(path) {
        return staff::route(state, method, path, headers, body, request).await;
    }
    if integrations::path(path) {
        return integrations::customer(state, method, path, headers).await;
    }
    if workflows::path(path) {
        return workflows::route(state, method, path, headers).await.map(ok);
    }
    if wallet_provisioning::path(path) {
        return wallet_provisioning::route(state, method, path, headers, body, request)
            .await
            .map(ok);
    }
    if native_financial::enabled(&state.config) && native_financial::path(path) {
        return native_financial::route(state, method, path, headers, body, request)
            .await
            .map(ok);
    }
    if native_wallets::enabled(&state.config) && native_wallets::path(path) {
        let parts: Vec<_> = path.trim_matches('/').split('/').collect();
        return native_wallets::route(
            state,
            method,
            uid(parts[2])?,
            &parts[3..],
            headers,
            body,
            request,
        )
        .await
        .map(ok);
    }
    match path {
        "/v1/auth/register" => register(state, body, request).await,
        "/v1/auth/login" => login(state, body).await,
        "/v1/auth/me" => me(state, headers).await,
        "/v1/auth/logout" => {
            let _: Empty = parse(body)?;
            let mut conn = state.pool.acquire().await?;
            let s = session(&mut conn, headers, false, &state.config).await?;
            db::query("DELETE FROM iam_sessions WHERE id=$1")
                .bind(s.id)
                .execute(&mut *conn)
                .await?;
            let mut reply = ok(json!({"signed_out":true}));
            reply.cookie = Some(session_cookie_value(
                &state.config.environment,
                "",
                0,
                state.config.browser_boundary.hosted,
            ));
            Ok(reply)
        }
        "/v1/auth/verify-email" => verify_email(state, headers, body, request).await,
        "/v1/auth/resend-verification" => {
            let _: Empty = parse(body)?;
            resend(state, headers).await
        }
        "/v1/auth/mfa/enroll" => {
            let _: Empty = parse(body)?;
            enroll(state, headers).await
        }
        "/v1/auth/mfa/confirm" => confirm(state, headers, body, request).await,
        "/v1/auth/mfa/verify" => verify_mfa(state, headers, body, request).await,
        "/v1/invitations/accept" => accept_invite(state, headers, body, request).await,
        "/v1/organizations" => {
            if method == Method::GET {
                let mut conn = state.pool.acquire().await?;
                let s = session(&mut conn, headers, true, &state.config).await?;
                Ok(ok(
                    json!({"organizations":organizations(&mut conn,s.user_id).await?}),
                ))
            } else {
                create_org(state, headers, body, request).await
            }
        }
        _ => org_route(state, method, path, headers, body, request).await,
    }
}

async fn register(state: &IdentityState, body: Value, request: Uuid) -> Result<Reply> {
    let input: Register = parse(body)?;
    let email = email(&input.email)?;
    if state.config.browser_boundary.hosted
        && state.config.environment != "production"
        && !state.config.pilot_emails.contains(&email)
    {
        return Err(denied(
            "this deployment is currently limited to invited pilot addresses",
        ));
    }
    let display_name = name(&input.display_name)?;
    if input.password.chars().count() < 12 || input.password.len() > 256 {
        return Err(bad(
            "password needs at least 12 characters and at most 256 bytes",
        ));
    }
    let password = password_work(move || crypto::password_hash(&input.password))
        .await?
        .map_err(|_| internal())?;
    let user = Uuid::new_v4();
    let token = crypto::random_token();
    let mut tx = state.pool.begin().await?;
    let result =
        db::query("INSERT INTO iam_users(id,email,display_name,password_hash) VALUES($1,$2,$3,$4)")
            .bind(user)
            .bind(&email)
            .bind(display_name)
            .bind(password)
            .execute(&mut *tx)
            .await;
    if let Err(error) = result {
        if error
            .as_database_error()
            .is_some_and(|e| e.code().as_deref() == Some("23505"))
        {
            return Err(conflict("account already exists; sign in instead"));
        }
        return Err(error.into());
    }
    db::query("INSERT INTO iam_email_challenges(user_id,token_hash) VALUES($1,$2)")
        .bind(user)
        .bind(crypto::hash(&token))
        .execute(&mut *tx)
        .await?;
    mail(&mut tx, &state.config, &email, "verify_email", &token).await?;
    let cookie = new_session(&mut tx, user, false).await?;
    audit(
        &mut tx,
        None,
        user,
        "account.registered",
        user,
        request,
        json!({"verification_mode":state.config.mail_delivery_mode()}),
    )
    .await?;
    tx.commit().await?;
    Ok(with_cookie(
        created(
            json!({"user_id":user,"email_verification_required":true,"delivery_mode":state.config.mail_delivery_mode(),"mfa_required":true}),
        ),
        &cookie,
        &state.config,
    ))
}
async fn login(state: &IdentityState, body: Value) -> Result<Reply> {
    let input: Login = parse(body)?;
    let email = email(&input.email)?;
    if input.password.len() > 256 {
        return Err(unauthorized());
    }
    let mut conn = state.pool.acquire().await?;
    rate(&mut conn, &format!("login:{email}"), 5).await?;
    let row = db::query("SELECT id,password_hash FROM iam_users WHERE email=$1")
        .bind(email)
        .fetch_optional(&mut *conn)
        .await?;
    drop(conn);
    let user = row.as_ref().and_then(|r| r.try_get::<Uuid, _>("id").ok());
    let encoded = row
        .as_ref()
        .and_then(|r| r.try_get::<String, _>("password_hash").ok());
    static DUMMY: OnceLock<String> = OnceLock::new();
    let valid = password_work(move || {
        let dummy = DUMMY.get_or_init(|| {
            crypto::password_hash("dummy password not used by an account").unwrap_or_default()
        });
        crypto::password_valid(&input.password, encoded.as_deref().unwrap_or(dummy))
    })
    .await?;
    if !valid || user.is_none() {
        return Err(unauthorized());
    }
    let mut conn = state.pool.acquire().await?;
    let cookie = new_session(&mut conn, user.ok_or_else(unauthorized)?, false).await?;
    Ok(with_cookie(
        ok(json!({"mfa_required":true})),
        &cookie,
        &state.config,
    ))
}
async fn organizations(conn: &mut PgConnection, user: Uuid) -> Result<Vec<Value>> {
    let environment: String =
        db::query_scalar("SELECT environment FROM azums_environment WHERE singleton=true")
            .fetch_one(&mut *conn)
            .await?;
    let environment = azums_platform::runtime::credential_environment(&environment);
    let rows=db::query("SELECT o.id,o.name,o.status,o.production_enabled,m.role FROM organizations o JOIN iam_memberships m ON m.organization_id=o.id WHERE m.user_id=$1 AND m.active ORDER BY o.created_at,o.id").bind(user).fetch_all(conn).await?;
    rows.into_iter().map(|r|{let role:String=r.try_get("role")?;Ok(json!({"id":r.try_get::<Uuid,_>("id")?,"name":r.try_get::<String,_>("name")?,"status":r.try_get::<String,_>("status")?,"production_enabled":r.try_get::<bool,_>("production_enabled")?,"environment":environment,"role":role,"permissions":permissions(&role)}))}).collect()
}
async fn me(state: &IdentityState, headers: &HeaderMap) -> Result<Reply> {
    let mut conn = state.pool.acquire().await?;
    let s = session(&mut conn, headers, false, &state.config).await?;
    let orgs = if s.email_verified && s.mfa_verified {
        organizations(&mut conn, s.user_id).await?
    } else {
        vec![]
    };
    Ok(ok(
        json!({"user":{"id":s.user_id,"email":s.email,"display_name":s.display_name,"email_verified":s.email_verified,"email_verification_mode":state.config.mail_delivery_mode(),"mfa_enabled":s.mfa_enabled,"mfa_verified":s.mfa_verified},"organizations":orgs,"production_enabled":false}),
    ))
}
async fn verify_email(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let input: Token = parse(body)?;
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, false, &state.config).await?;
    let changed=db::query("UPDATE iam_email_challenges SET consumed_at=now() WHERE user_id=$1 AND token_hash=$2 AND consumed_at IS NULL AND expires_at>now()").bind(s.user_id).bind(crypto::hash(&input.token)).execute(&mut *tx).await?;
    if changed.rows_affected() != 1 {
        return Err(bad(
            "verification token is invalid, expired or already used",
        ));
    }
    db::query("UPDATE iam_users SET email_verified=true WHERE id=$1")
        .bind(s.user_id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        None,
        s.user_id,
        if state.config.smtp_delivery {
            "email.verified_smtp"
        } else {
            "email.verified_local_fixture"
        },
        s.user_id,
        request,
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(ok(
        json!({"email_verified":true,"verification_mode":state.config.mail_delivery_mode()}),
    ))
}
async fn resend(state: &IdentityState, headers: &HeaderMap) -> Result<Reply> {
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, false, &state.config).await?;
    if s.email_verified {
        return Err(conflict("email already verified"));
    }
    let token = crypto::random_token();
    db::query("INSERT INTO iam_email_challenges(user_id,token_hash) VALUES($1,$2) ON CONFLICT(user_id) DO UPDATE SET token_hash=excluded.token_hash,expires_at=now()+interval '30 minutes',consumed_at=NULL").bind(s.user_id).bind(crypto::hash(&token)).execute(&mut *tx).await?;
    mail(&mut tx, &state.config, &s.email, "verify_email", &token).await?;
    tx.commit().await?;
    Ok(ok(
        json!({"queued":true,"delivery_mode":state.config.mail_delivery_mode()}),
    ))
}
async fn enroll(state: &IdentityState, headers: &HeaderMap) -> Result<Reply> {
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, false, &state.config).await?;
    if !s.email_verified {
        return Err(denied("verify your email before MFA enrollment"));
    }
    let active: bool =
        db::query_scalar("SELECT mfa_cipher IS NOT NULL FROM iam_users WHERE id=$1 FOR UPDATE")
            .bind(s.user_id)
            .fetch_one(&mut *tx)
            .await?;
    if active {
        return Err(conflict("MFA is already enrolled"));
    }
    let seed = crypto::random_seed();
    let secret = data_encoding::BASE32_NOPAD.encode(&seed);
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("totp:{}", s.user_id),
        &seed,
    )
    .map_err(|_| internal())?;
    db::query("UPDATE iam_users SET mfa_pending_cipher=$1,mfa_pending_until=now()+interval '10 minutes' WHERE id=$2").bind(cipher).bind(s.user_id).execute(&mut *tx).await?;
    tx.commit().await?;
    let label: String = s
        .email
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    Ok(ok(
        json!({"secret":secret,"otpauth_uri":format!("otpauth://totp/Azums:{label}?secret={secret}&issuer=Azums&algorithm=SHA1&digits=6&period=30"),"shown_once":true,"expires_in_seconds":600}),
    ))
}
async fn confirm(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let input: Otp = parse(body)?;
    if input.recovery_code.is_some() {
        return Err(bad("authenticator code required for enrollment"));
    }
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, false, &state.config).await?;
    let row=db::query("SELECT mfa_pending_cipher,mfa_pending_until>now() AS valid FROM iam_users WHERE id=$1 AND mfa_cipher IS NULL FOR UPDATE").bind(s.user_id).fetch_optional(&mut *tx).await?.ok_or_else(||conflict("MFA is already enrolled"))?;
    if !row.try_get::<Option<bool>, _>("valid")?.unwrap_or(false) {
        return Err(bad("MFA enrollment expired; start again"));
    }
    let cipher: Option<Vec<u8>> = row.try_get("mfa_pending_cipher")?;
    let cipher = cipher.ok_or_else(|| bad("start MFA enrollment first"))?;
    let seed = crypto::unseal(
        &state.config.identity_key,
        &format!("totp:{}", s.user_id),
        &cipher,
    )
    .map_err(|_| internal())?;
    let step = crypto::verify_totp(&seed, input.code.as_deref().unwrap_or(""), now(), -1)
        .ok_or_else(unauthorized)?;
    db::query("UPDATE iam_users SET mfa_cipher=mfa_pending_cipher,mfa_pending_cipher=NULL,mfa_pending_until=NULL,mfa_last_step=$1 WHERE id=$2").bind(step).bind(s.user_id).execute(&mut *tx).await?;
    let mut recovery = vec![];
    for _ in 0..8 {
        let code = crypto::random_token()[..24].to_owned();
        db::query("INSERT INTO iam_recovery_codes(user_id,code_hash) VALUES($1,$2)")
            .bind(s.user_id)
            .bind(crypto::hash(&code))
            .execute(&mut *tx)
            .await?;
        recovery.push(code);
    }
    db::query("DELETE FROM iam_sessions WHERE id=$1")
        .bind(s.id)
        .execute(&mut *tx)
        .await?;
    let cookie = new_session(&mut tx, s.user_id, true).await?;
    audit(
        &mut tx,
        None,
        s.user_id,
        "mfa.enrolled",
        s.user_id,
        request,
        json!({"recovery_codes_issued":8}),
    )
    .await?;
    let notice = mail(
        &mut tx,
        &state.config,
        &s.email,
        "mfa_enrolled",
        "mfa-enrolled-notice-v1",
    )
    .await?;
    db::query("INSERT INTO iam_mfa_setup_notices(outbox_id,user_id) VALUES($1,$2)")
        .bind(notice)
        .bind(s.user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(with_cookie(
        ok(json!({"mfa_verified":true,"recovery_codes":recovery,"shown_once":true})),
        &cookie,
        &state.config,
    ))
}
async fn verify_mfa(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let input: Otp = parse(body)?;
    if input.code.is_some() == input.recovery_code.is_some() {
        return Err(bad("provide exactly one authenticator or recovery code"));
    }
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, false, &state.config).await?;
    if !s.email_verified || !s.mfa_enabled {
        return Err(denied("verified email and enrolled MFA required"));
    }
    let row = db::query("SELECT mfa_cipher,mfa_last_step FROM iam_users WHERE id=$1 FOR UPDATE")
        .bind(s.user_id)
        .fetch_one(&mut *tx)
        .await?;
    if let Some(code) = input.code {
        let cipher: Vec<u8> = row.try_get("mfa_cipher")?;
        let seed = crypto::unseal(
            &state.config.identity_key,
            &format!("totp:{}", s.user_id),
            &cipher,
        )
        .map_err(|_| internal())?;
        let step = crypto::verify_totp(&seed, &code, now(), row.try_get("mfa_last_step")?)
            .ok_or_else(unauthorized)?;
        db::query("UPDATE iam_users SET mfa_last_step=$1 WHERE id=$2")
            .bind(step)
            .bind(s.user_id)
            .execute(&mut *tx)
            .await?;
    } else if let Some(code) = input.recovery_code {
        let result = db::query("DELETE FROM iam_recovery_codes WHERE user_id=$1 AND code_hash=$2")
            .bind(s.user_id)
            .bind(crypto::hash(&code))
            .execute(&mut *tx)
            .await?;
        if result.rows_affected() != 1 {
            return Err(unauthorized());
        }
    }
    db::query("DELETE FROM iam_sessions WHERE id=$1")
        .bind(s.id)
        .execute(&mut *tx)
        .await?;
    let cookie = new_session(&mut tx, s.user_id, true).await?;
    audit(
        &mut tx,
        None,
        s.user_id,
        "session.mfa_verified",
        s.id,
        request,
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(with_cookie(
        ok(json!({"mfa_verified":true})),
        &cookie,
        &state.config,
    ))
}
async fn create_org(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let input: OrgInput = parse(body)?;
    let name = name(&input.name)?;
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, true, &state.config).await?;
    db::query("SELECT id FROM iam_users WHERE id=$1 FOR UPDATE")
        .bind(s.user_id)
        .fetch_one(&mut *tx)
        .await?;
    let count: i64 =
        db::query_scalar("SELECT count(*) FROM iam_memberships WHERE user_id=$1 AND role='owner'")
            .bind(s.user_id)
            .fetch_one(&mut *tx)
            .await?;
    if count >= 10 {
        return Err(denied("organization limit reached"));
    }
    let org = Uuid::new_v4();
    db::query("INSERT INTO organizations(id,name) VALUES($1,$2)")
        .bind(org)
        .bind(&name)
        .execute(&mut *tx)
        .await?;
    db::query("INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')")
        .bind(org)
        .bind(s.user_id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        Some(org),
        s.user_id,
        "organization.created",
        org,
        request,
        json!({"environment":azums_platform::runtime::credential_environment(&state.config.environment),"production_enabled":false}),
    )
    .await?;
    tx.commit().await?;
    Ok(created(
        json!({"organization":{"id":org,"name":name,"status":"active","legal_status":"pending","production_enabled":false,"environment":azums_platform::runtime::credential_environment(&state.config.environment),"role":"owner","permissions":permissions("owner")}}),
    ))
}
async fn accept_invite(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let input: Token = parse(body)?;
    let mut tx = state.pool.begin().await?;
    let s = session(&mut tx, headers, true, &state.config).await?;
    // Lock organization before invitation so membership changes share the same lock order.
    let org:Option<Uuid>=db::query_scalar("SELECT organization_id FROM iam_invitations WHERE token_hash=$1 AND email=$2 AND accepted_at IS NULL AND expires_at>now()").bind(crypto::hash(&input.token)).bind(&s.email).fetch_optional(&mut *tx).await?;
    let org = org.ok_or_else(missing)?;
    db::query("SELECT id FROM organizations WHERE id=$1 AND status='active' FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    paystack::feature(&mut tx, &state.config, org, "team_management").await?;
    paystack::require_team_seat(&mut tx, &state.config, org, false).await?;
    let row=db::query("UPDATE iam_invitations i SET accepted_at=now() WHERE i.token_hash=$1 AND i.email=$2 AND i.accepted_at IS NULL AND i.expires_at>now() AND EXISTS(SELECT 1 FROM iam_memberships m WHERE m.organization_id=i.organization_id AND m.user_id=i.created_by AND m.active AND m.role IN ('owner','admin') AND (i.role<>'admin' OR m.role='owner')) RETURNING i.id,i.role").bind(crypto::hash(&input.token)).bind(&s.email).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let role: String = row.try_get("role")?;
    let invitation: Uuid = row.try_get("id")?;
    let exists: bool = db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM iam_memberships WHERE organization_id=$1 AND user_id=$2)",
    )
    .bind(org)
    .bind(s.user_id)
    .fetch_one(&mut *tx)
    .await?;
    if exists {
        return Err(conflict(
            "membership already exists; ask the owner to change it",
        ));
    }
    db::query("INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,$3)")
        .bind(org)
        .bind(s.user_id)
        .bind(&role)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        Some(org),
        s.user_id,
        "invitation.accepted",
        invitation,
        request,
        json!({"role":role}),
    )
    .await?;
    tx.commit().await?;
    Ok(ok(json!({"organization_id":org,"role":role})))
}

async fn org_route(
    state: &IdentityState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    if parts.len() < 3 || parts[1] != "organizations" {
        return Err(missing());
    }
    let org = uid(parts[2])?;
    if state.config.real_service() && super::paystack::path(path) {
        return super::paystack::route(state, method, org, &parts[3..], headers, body)
            .await
            .map(ok);
    }
    // Quotas use a committed update, even if the protected request is rejected.
    if let Some(token) = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
    {
        let mut conn = state.pool.acquire().await?;
        let key:Option<Uuid>=db::query_scalar("SELECT id FROM iam_api_keys WHERE token_hash=$1 AND revoked_at IS NULL AND expires_at>now()").bind(crypto::hash(token)).fetch_optional(&mut *conn).await?;
        if let Some(key) = key {
            rate(&mut conn, &format!("api-key:{key}"), 60).await?;
        }
    } else {
        let mut conn = state.pool.acquire().await?;
        let user = session(&mut conn, headers, true, &state.config).await?;
        rate(&mut conn, &format!("user:{}", user.user_id), 300).await?;
    }
    let _treasury_admission = if method == Method::POST
        && matches!(&parts[3..], ["treasury", "rules", _, "evaluate"])
    {
        {
            let mut conn = state.pool.acquire().await?;
            let principal = authenticate_org(&mut conn, headers, org, &state.config).await?;
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            require(&principal, "payouts:write", true)?;
            if principal.key.is_some() || !matches!(principal.role.as_str(), "owner" | "admin") {
                return Err(denied(
                    "owner/admin MFA session required for treasury management",
                ));
            }
        }
        Some(treasury::evaluation_gate(org).await)
    } else if parts.get(3) == Some(&"billing") {
        {
            let mut conn = state.pool.acquire().await?;
            let principal = authenticate_org(&mut conn, headers, org, &state.config).await?;
            require(&principal, "organization:read", false)?;
            require(&principal, "billing:read", false)?;
        }
        Some(treasury::evaluation_gate(org).await)
    } else if method == Method::POST
        && matches!(
            parts.get(3),
            Some(
                &"wallets"
                    | &"deposit-destinations"
                    | &"payment-orders"
                    | &"payouts"
                    | &"payout-batches"
                    | &"crosschain-intents"
            )
        )
    {
        {
            let mut conn = state.pool.acquire().await?;
            let principal = authenticate_org(&mut conn, headers, org, &state.config).await?;
            require(&principal, "organization:read", false)?;
        }
        Some(treasury::evaluation_gate(org).await)
    } else if matches!(
        parts.get(3),
        Some(&"obligations" | &"evidence" | &"recovery")
    ) {
        {
            let mut conn = state.pool.acquire().await?;
            let principal = authenticate_org(&mut conn, headers, org, &state.config).await?;
            require(&principal, "organization:read", false)?;
            require(&principal, "outcomes:read", false)?;
        }
        Some(treasury::evaluation_gate(org).await)
    } else {
        None
    };
    let mut tx = state.pool.begin().await?;
    // Authenticate before object lookup, then refresh authorization after acquiring
    // the organization lock. Revocation and membership changes use this same lock.
    authenticate_org(&mut tx, headers, org, &state.config).await?;
    let organization=db::query("SELECT id,name,status,legal_status,production_enabled FROM organizations WHERE id=$1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    let status: String = organization.try_get("status")?;
    if method != Method::GET && status != "active" {
        return Err(denied(
            "organization is suspended; existing records remain readable",
        ));
    }
    let rest = &parts[3..];
    let response = match rest {
        ["developer", ..] | ["support", ..] => {
            require(&principal, "organization:read", false)?;
            if rest[0] == "developer" {
                require(&principal, "payouts:read", false)?;
                if rest.get(1) == Some(&"overview") {
                    for scope in [
                        "wallets:read",
                        "orders:read",
                        "collections:read",
                        "billing:read",
                    ] {
                        require(&principal, scope, false)?;
                    }
                }
            } else {
                require(&principal, "support:read", false)?;
            }
            if method != Method::GET {
                require(&principal, "support:write", true)?;
            }
            let actor = signers::Actor {
                org,
                user: principal.user,
                key: principal.key,
                role: &principal.role,
                request,
                environment: &state.config.environment,
            };
            if rest[0] == "developer" {
                developer::route(&mut tx, actor, rest).await?
            } else {
                support::route(&mut tx, actor, method, rest, headers, body).await?
            }
        }

        ["billing", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "billing:read", false)?;
            if method != Method::GET {
                require(&principal, "billing:write", true)?;
            }
            billing::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["solana-sponsorship", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                require(
                    &principal,
                    "payouts:write",
                    rest.get(1) != Some(&"requests"),
                )?;
            }
            sponsorship::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        ["base-sponsorship", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                require(
                    &principal,
                    "payouts:write",
                    rest.get(1) != Some(&"requests"),
                )?;
            }
            base_sponsorship::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        ["treasury", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                require(&principal, "payouts:write", true)?;
            }
            treasury::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        ["crosschain-intents", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                require(
                    &principal,
                    if matches!(rest.get(2), Some(&"mint-approve") | Some(&"mint-signed")) {
                        "payouts:approve"
                    } else {
                        "payouts:write"
                    },
                    method == Method::PATCH
                        || matches!(
                            rest.get(2),
                            Some(&"mint-approve") | Some(&"mint-signed") | Some(&"cancel")
                        ),
                )?;
            }
            crosschain::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["risk", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                require(
                    &principal,
                    if rest.get(3) == Some(&"review") {
                        "payouts:approve"
                    } else {
                        "payouts:write"
                    },
                    true,
                )?;
            }
            risk::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        ["financial", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                require(&principal, "payouts:write", true)?;
            }
            financial::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        [resource @ ("payouts" | "payout-batches"), ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "payouts:read", false)?;
            if method != Method::GET {
                if rest.get(2) == Some(&"approve") {
                    require(&principal, "payouts:approve", true)?;
                } else {
                    require(&principal, "payouts:write", false)?;
                }
            }
            let actor = signers::Actor {
                org,
                user: principal.user,
                key: principal.key,
                role: &principal.role,
                request,
                environment: &state.config.environment,
            };
            if *resource == "payout-batches" {
                batches::route(&mut tx, &state.config, actor, method, rest, headers, body).await?
            } else {
                payouts::route(
                    &mut tx,
                    &state.config,
                    signers::Actor {
                        org,
                        user: principal.user,
                        key: principal.key,
                        role: &principal.role,
                        request,
                        environment: &state.config.environment,
                    },
                    method,
                    rest,
                    headers,
                    body,
                )
                .await?
            }
        }
        ["recovery", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "outcomes:read", false)?;
            if method != Method::GET {
                require(&principal, "outcomes:write", true)?;
            }
            recovery::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["evidence", ..] | ["obligations", _, "evidence" | "receipts"] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "outcomes:read", false)?;
            if method != Method::GET {
                require(&principal, "outcomes:write", false)?;
            }
            evidence::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["obligations", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "outcomes:read", false)?;
            if method != Method::GET
                && !matches!(rest.get(2).copied(), Some("acknowledgements" | "disputes"))
            {
                require(&principal, "outcomes:write", false)?;
            }
            outcomes::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["checkout", ..] | ["payment-orders", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "orders:read", false)?;
            if method != Method::GET {
                require(&principal, "orders:write", false)?;
            }
            checkout::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        [resource @ ("collections" | "webhooks"), ..] => {
            require(&principal, "organization:read", false)?;
            require(
                &principal,
                if *resource == "collections" {
                    "collections:read"
                } else {
                    "webhooks:read"
                },
                false,
            )?;
            if method != Method::GET {
                require(
                    &principal,
                    if *resource == "collections" {
                        "collections:write"
                    } else {
                        "webhooks:write"
                    },
                    false,
                )?;
            }
            collections::route(
                &mut tx,
                &state.config,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["solana-indexer", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "solana:read", false)?;
            if method != Method::GET {
                require(&principal, "solana:write", false)?;
            }
            solana::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["base-indexer", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "base:read", false)?;
            if method != Method::GET {
                require(&principal, "base:write", false)?;
            }
            base::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["deposit-destinations", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "destinations:read", false)?;
            if method != Method::GET {
                require(&principal, "destinations:write", false)?;
            }
            destinations::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["wallets", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "wallets:read", false)?;
            if method != Method::GET {
                require(&principal, "wallets:write", false)?;
            }
            wallets::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                headers,
                body,
            )
            .await?
        }
        ["signers", ..] => {
            require(&principal, "organization:read", false)?;
            require(&principal, "signers:read", false)?;
            if method != Method::GET {
                require(&principal, "signers:write", false)?;
            }
            signers::route(
                &mut tx,
                signers::Actor {
                    org,
                    user: principal.user,
                    key: principal.key,
                    role: &principal.role,
                    request,
                    environment: &state.config.environment,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        ["registry", ..] => {
            require(&principal, "organization:read", false)?;
            if rest.get(1) == Some(&"source-checks") {
                require(
                    &principal,
                    if method == Method::POST {
                        "jobs:write"
                    } else {
                        "jobs:read"
                    },
                    false,
                )?;
            }
            registry::route(
                &mut tx,
                onboarding::Actor {
                    org,
                    user: principal.user,
                    role: &principal.role,
                    service_key: principal.key.is_some(),
                    request,
                },
                principal.key,
                method,
                rest,
                body,
                &state.config.environment,
            )
            .await?
        }
        ["onboarding", ..] => {
            require(&principal, "organization:read", false)?;
            onboarding::route(
                &mut tx,
                onboarding::Actor {
                    org,
                    user: principal.user,
                    role: &principal.role,
                    service_key: principal.key.is_some(),
                    request,
                },
                method,
                rest,
                body,
            )
            .await?
        }
        [] => {
            require(&principal, "organization:read", false)?;
            ok(
                json!({"organization":{"id":org,"name":organization.try_get::<String,_>("name")?,"status":status,"legal_status":organization.try_get::<String,_>("legal_status")?,"production_enabled":organization.try_get::<bool,_>("production_enabled")?,"environment":azums_platform::runtime::credential_environment(&state.config.environment)},"role":principal.role}),
            )
        }
        ["production", "activate"] => {
            let _: Empty = parse(body)?;
            require(&principal, "organization:read", false)?;
            audit(
                &mut tx,
                Some(org),
                principal.user,
                "production.activation_denied",
                org,
                request,
                json!({"production_enabled":false,"blockers":onboarding::blockers()}),
            )
            .await?;
            tx.commit().await?;
            return Err(denied(
                "production activation requires future legal, security and release approvals",
            ));
        }
        ["members"] => {
            require(&principal, "members:read", false)?;
            let rows=db::query("SELECT m.user_id,u.email,u.display_name,m.role,m.active FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 ORDER BY u.display_name").bind(org).fetch_all(&mut *tx).await?;
            let mut members = vec![];
            for r in rows {
                members.push(json!({"user_id":r.try_get::<Uuid,_>("user_id")?,"email":r.try_get::<String,_>("email")?,"display_name":r.try_get::<String,_>("display_name")?,"role":r.try_get::<String,_>("role")?,"active":r.try_get::<bool,_>("active")?}));
            }
            ok(json!({"members":members}))
        }
        ["members", member] => {
            require(&principal, "members:write", true)?;
            let target = uid(member)?;
            let input: MemberChange = parse(body)?;
            if !ROLES.contains(&input.role.as_str()) || input.role == "owner" {
                return Err(bad(
                    "select a non-owner role; ownership transfer is outside this milestone",
                ));
            }
            let old: Option<String> = db::query_scalar(
                "SELECT role FROM iam_memberships WHERE organization_id=$1 AND user_id=$2",
            )
            .bind(org)
            .bind(target)
            .fetch_optional(&mut *tx)
            .await?;
            let old = old.ok_or_else(missing)?;
            if old == "owner" {
                return Err(conflict(
                    "the organization owner cannot be demoted or disabled",
                ));
            }
            if principal.role == "admin" && (old == "admin" || input.role == "admin") {
                return Err(denied("only the owner can manage administrators"));
            }
            let was_active: bool = db::query_scalar(
                "SELECT active FROM iam_memberships WHERE organization_id=$1 AND user_id=$2",
            )
            .bind(org)
            .bind(target)
            .fetch_one(&mut *tx)
            .await?;
            if input.active && !was_active {
                paystack::require_team_seat(&mut tx, &state.config, org, true).await?;
            }
            db::query("UPDATE iam_memberships SET role=$1,active=$2 WHERE organization_id=$3 AND user_id=$4").bind(&input.role).bind(input.active).bind(org).bind(target).execute(&mut *tx).await?;
            audit(
                &mut tx,
                Some(org),
                principal.user,
                "membership.changed",
                target,
                request,
                json!({"role":input.role,"active":input.active}),
            )
            .await?;
            ok(json!({"user_id":target,"role":input.role,"active":input.active}))
        }
        ["invitations"] => {
            paystack::feature(&mut tx, &state.config, org, "team_management").await?;
            require(&principal, "members:write", true)?;
            let input: Invite = parse(body)?;
            let recipient = email(&input.email)?;
            if state.config.browser_boundary.hosted
                && state.config.environment != "production"
                && !state.config.pilot_emails.contains(&recipient)
            {
                return Err(denied(
                    "this deployment is currently limited to invited pilot addresses",
                ));
            }
            if !ROLES.contains(&input.role.as_str()) || input.role == "owner" {
                return Err(bad("select a non-owner role"));
            }
            if input.role == "admin" && principal.role != "owner" {
                return Err(denied("only the owner can invite administrators"));
            }
            let member_exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND u.email=$2)").bind(org).bind(&recipient).fetch_one(&mut *tx).await?;
            if member_exists {
                return Err(conflict(
                    "this person is already a workspace member; edit their membership",
                ));
            }
            if let Some((id,previous_role,creator))=db::query_as::<_,(Uuid,String,Uuid)>("SELECT id,role,created_by FROM iam_invitations WHERE organization_id=$1 AND email=$2 AND accepted_at IS NULL AND expires_at>now() ORDER BY expires_at DESC,id LIMIT 1").bind(org).bind(&recipient).fetch_optional(&mut *tx).await? {
                if previous_role!=input.role || creator!=principal.user { return Err(conflict("an invitation for this recipient is already pending")); }
                return Ok(created(json!({"invitation_id":id,"delivery_mode":state.config.mail_delivery_mode(),"expires_in_seconds":172800})));
            }
            paystack::require_team_seat(&mut tx, &state.config, org, true).await?;
            let id = Uuid::new_v4();
            let token = crypto::random_token();
            db::query("INSERT INTO iam_invitations(id,organization_id,email,role,token_hash,created_by) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(org).bind(&recipient).bind(&input.role).bind(crypto::hash(&token)).bind(principal.user).execute(&mut *tx).await?;
            mail(&mut tx, &state.config, &recipient, "invitation", &token).await?;
            audit(
                &mut tx,
                Some(org),
                principal.user,
                "invitation.created",
                id,
                request,
                json!({"role":input.role}),
            )
            .await?;
            created(
                json!({"invitation_id":id,"delivery_mode":state.config.mail_delivery_mode(),"expires_in_seconds":172800}),
            )
        }
        ["keys"] if method == Method::GET => {
            require(&principal, "keys:read", true)?;
            let rows=db::query("SELECT id,name,prefix,scopes,created_by,to_json(expires_at)#>>'{}' AS expires_at,to_json(revoked_at)#>>'{}' AS revoked_at FROM iam_api_keys WHERE organization_id=$1 AND ($2 OR created_by=$3) AND environment=$4 ORDER BY created_at DESC").bind(org).bind(principal.role!="developer").bind(principal.user).bind(azums_platform::runtime::credential_environment(&state.config.environment)).fetch_all(&mut *tx).await?;
            let mut keys = vec![];
            for r in rows {
                keys.push(json!({"id":r.try_get::<Uuid,_>("id")?,"name":r.try_get::<String,_>("name")?,"prefix":r.try_get::<String,_>("prefix")?,"scopes":r.try_get::<Vec<String>,_>("scopes")?,"created_by":r.try_get::<Uuid,_>("created_by")?,"environment":azums_platform::runtime::credential_environment(&state.config.environment),"expires_at":r.try_get::<String,_>("expires_at")?,"revoked_at":r.try_get::<Option<String>,_>("revoked_at")?}));
            }
            ok(json!({"keys":keys}))
        }
        ["keys"] => {
            paystack::feature(&mut tx, &state.config, org, "api_keys").await?;
            require(&principal, "keys:write", true)?;
            let input: KeyInput = parse(body)?;
            let key_environment =
                azums_platform::runtime::credential_environment(&state.config.environment);
            if input.environment != key_environment {
                return Err(denied("API credentials must match the current deployment"));
            }
            if !(60..=7776000).contains(&input.expires_in_seconds) {
                return Err(bad("key lifetime must be 60 seconds to 90 days"));
            }
            if input.scopes.is_empty()
                || input.scopes.len() > KEY_SCOPES.len()
                || input.scopes.iter().any(|s| {
                    !KEY_SCOPES.contains(&s.as_str())
                        || !permissions(&principal.role).contains(&s.as_str())
                })
            {
                return Err(denied(
                    "requested scopes exceed the role or supported scope catalog",
                ));
            }
            let key_name = name(&input.name)?;
            let id = Uuid::new_v4();
            let token = format!(
                "{}{}",
                azums_platform::runtime::api_key_prefix(&state.config.environment),
                crypto::random_token()
            );
            db::query("INSERT INTO iam_api_keys(id,organization_id,created_by,name,token_hash,prefix,scopes,expires_at,environment) VALUES($1,$2,$3,$4,$5,$6,$7,now()+$8*interval '1 second',$9)").bind(id).bind(org).bind(principal.user).bind(key_name).bind(crypto::hash(&token)).bind(&token[..20]).bind(&input.scopes).bind(input.expires_in_seconds as f64).bind(key_environment).execute(&mut *tx).await?;
            audit(
                &mut tx,
                Some(org),
                principal.user,
                "api_key.issued",
                id,
                request,
                json!({"scopes":input.scopes,"environment":key_environment}),
            )
            .await?;
            created(
                json!({"id":id,"secret":token,"shown_once":true,"environment":key_environment,"scopes":input.scopes}),
            )
        }
        ["keys", key] | ["keys", key, "rotate"] => {
            let _: Empty = parse(body)?;
            require(&principal, "keys:write", true)?;
            let id = uid(key)?;
            let row=db::query("SELECT created_by,name,scopes,expires_at>now() AS unexpired,revoked_at IS NOT NULL AS revoked FROM iam_api_keys WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(azums_platform::runtime::credential_environment(&state.config.environment)).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
            let creator: Uuid = row.try_get("created_by")?;
            if principal.role == "developer" && creator != principal.user {
                return Err(missing());
            }
            let revoked: bool = row.try_get("revoked")?;
            if method == Method::DELETE {
                if !revoked {
                    db::query("UPDATE iam_api_keys SET revoked_at=now() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
                    audit(
                        &mut tx,
                        Some(org),
                        principal.user,
                        "api_key.revoked",
                        id,
                        request,
                        json!({}),
                    )
                    .await?;
                }
                ok(json!({"id":id,"revoked":true}))
            } else {
                if revoked || !row.try_get::<bool, _>("unexpired")? {
                    return Err(conflict("revoked or expired credentials cannot be rotated"));
                }
                let scopes: Vec<String> = row.try_get("scopes")?;
                if scopes
                    .iter()
                    .any(|s| !permissions(&principal.role).contains(&s.as_str()))
                {
                    return Err(denied("current role no longer permits these scopes"));
                }
                let new = Uuid::new_v4();
                let token = format!(
                    "{}{}",
                    azums_platform::runtime::api_key_prefix(&state.config.environment),
                    crypto::random_token()
                );
                db::query(
                    "UPDATE iam_api_keys SET revoked_at=now() WHERE organization_id=$1 AND id=$2",
                )
                .bind(org)
                .bind(id)
                .execute(&mut *tx)
                .await?;
                db::query("INSERT INTO iam_api_keys(id,organization_id,created_by,name,token_hash,prefix,scopes,expires_at,environment) SELECT $1,organization_id,created_by,name,$2,$3,scopes,expires_at,environment FROM iam_api_keys WHERE organization_id=$4 AND id=$5").bind(new).bind(crypto::hash(&token)).bind(&token[..20]).bind(org).bind(id).execute(&mut *tx).await?;
                audit(
                    &mut tx,
                    Some(org),
                    principal.user,
                    "api_key.rotated",
                    new,
                    request,
                    json!({"previous_id":id}),
                )
                .await?;
                created(
                    json!({"id":new,"previous_id":id,"secret":token,"shown_once":true,"environment":azums_platform::runtime::credential_environment(&state.config.environment),"scopes":scopes}),
                )
            }
        }
        ["audit"] => {
            require(&principal, "audit:read", false)?;
            let rows=db::query("SELECT sequence,actor_id,action,object_id,request_id,details::text,to_json(created_at)#>>'{}' AS created_at FROM iam_audit WHERE organization_id=$1 ORDER BY sequence DESC LIMIT 100").bind(org).fetch_all(&mut *tx).await?;
            let mut events = vec![];
            for r in rows {
                let details: String = r.try_get("details")?;
                events.push(json!({"sequence":r.try_get::<i64,_>("sequence")?,"actor_id":r.try_get::<Uuid,_>("actor_id")?,"action":r.try_get::<String,_>("action")?,"object_id":r.try_get::<Uuid,_>("object_id")?,"request_id":r.try_get::<Uuid,_>("request_id")?,"details":serde_json::from_str::<Value>(&details).map_err(|_|internal())?,"created_at":r.try_get::<String,_>("created_at")?}));
            }
            ok(json!({"events":events,"limit":100}))
        }
        ["sandbox", "jobs"] if method == Method::POST => {
            require(&principal, "jobs:write", false)?;
            let input: azums_domain::DiagnosticRequest = parse(body)?;
            input
                .validate(state.config.faults_enabled)
                .map_err(|m| Error(StatusCode::UNPROCESSABLE_ENTITY, m))?;
            if input.scenario == azums_domain::Scenario::CrashOnce {
                return Err(denied(
                    "process crash simulation is reserved for local operator diagnostics",
                ));
            }
            let key = headers
                .get("idempotency-key")
                .and_then(|v| v.to_str().ok())
                .filter(|v| {
                    !v.is_empty()
                        && v.len() <= 128
                        && v.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                })
                .ok_or_else(|| bad("valid Idempotency-Key required"))?;
            let job = azums_platform::enqueue_on(
                &mut tx,
                &state.config.environment,
                Some(org),
                key,
                request,
                &input,
            )
            .await
            .map_err(|e| match e {
                azums_platform::EnqueueError::Conflict => {
                    conflict("idempotency key identifies different input")
                }
                azums_platform::EnqueueError::Database => Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "diagnostic persistence unavailable",
                ),
            })?;
            Reply {
                status: StatusCode::ACCEPTED,
                body: json!({"job":job,"evidence_mode":"simulated"}),
                cookie: None,
            }
        }
        ["sandbox", "jobs"] => {
            require(&principal, "jobs:read", false)?;
            let jobs=db::query_as::<_,azums_platform::Job>("SELECT id,organization_id,request_id,network,asset,scenario,state,attempts,result_code FROM diagnostic_jobs WHERE organization_id=$1 AND environment=$2 ORDER BY created_at DESC LIMIT 50").bind(org).bind(&state.config.environment).fetch_all(&mut *tx).await?;
            ok(json!({"jobs":jobs,"evidence_mode":"simulated","limit":50}))
        }
        ["sandbox", "jobs", job] => {
            require(&principal, "jobs:read", false)?;
            let job=db::query_as::<_,azums_platform::Job>("SELECT id,organization_id,request_id,network,asset,scenario,state,attempts,result_code FROM diagnostic_jobs WHERE organization_id=$1 AND environment=$2 AND id=$3").bind(org).bind(&state.config.environment).bind(uid(job)?).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
            ok(json!({"job":job,"evidence_mode":"simulated"}))
        }
        _ => return Err(missing()),
    };
    tx.commit().await?;
    Ok(response)
}
