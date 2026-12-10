mod billing;
mod billing_meter;
mod billing_model;
mod billing_psp;
pub mod payment_currencies;
mod paystack;
mod paystack_client;
mod paystack_model;
mod paystack_operator;
mod paystack_probe;
pub mod pricing;
mod subscription_closure;
mod subscription_model;
mod subscriptions;
pub use paystack::run_worker as run_payment_worker;
pub use paystack_operator::run as run_paystack_test_operator;
pub use subscription_closure::run as run_unaccepted_subscription_closure;
pub fn validate_commercial_configuration(config: &Config) -> std::result::Result<(), &'static str> {
    paystack_client::Paystack::load(config).map(|_| ())
}
pub fn commercial_configuration_status(config: &Config) -> &'static str {
    match paystack_client::Paystack::load(config) {
        Ok(Some(p)) if !p.transport_only => "connected",
        Ok(Some(_)) => "not_connected",
        Ok(None) => "not_connected",
        Err(_) => "configuration_error",
    }
}
mod developer;
mod support;
pub use billing_meter::tick as billing_meter_tick;
pub use billing_psp::{fixture as billing_fixture, tick as billing_collection_tick};
mod evidence;
mod recovery;
mod recovery_model;
pub use evidence::tick as evidence_tick;
mod outcome_model;
mod outcomes;
pub use outcomes::tick as outcome_tick;
mod base;
mod base_sponsorship;
mod batch_model;
mod batches;
mod crosschain;
mod financial;
pub use crosschain::tick as crosschain_tick;
mod risk;
mod treasury;
pub use treasury::tick as treasury_tick;
mod financial_model;
mod sponsor_model;
mod sponsorship;
pub use batches::tick as batch_tick;
mod checkout;
mod checkout_model;
pub use checkout::tick as checkout_tick;
mod collections;
mod webhooks;
pub use collections::{receive as collection_fixture_receive, tick as collection_tick};
pub mod crypto;
mod destinations;
mod onboarding;
mod payouts;
pub use payouts::{fixture_network as payout_fixture_network, tick as payout_tick};
mod integrations;
mod provider_oneoff;
mod services;
mod staff_sections;
mod wallet_continuation;
mod website_leads;
mod workflows;
mod workspace_access;
pub use provider_oneoff::run as run_provider_oneoff_operator;
pub async fn integration_diagnostics(config: &Config) -> std::result::Result<Value, &'static str> {
    if config.environment != "staging" {
        return Err("integration diagnostics are staging-only");
    }
    Ok(integrations::staff_snapshot(config).await)
}
mod mail_delivery;
mod operations;
mod staff;
pub use mail_delivery::run as run_mail_worker;
pub use staff::access_operator as run_staff_access_operator;
mod registry;
mod signers;
mod solana;
pub use base::tick as base_tick;
pub use solana::tick as solana_tick;
mod capacity;
mod manual_reconciliation;
mod native_device_window;
#[cfg(test)]
mod reliability_properties;
mod worker_health;
pub use worker_health::run_native_observer;
mod browser_oneoff;
mod browser_wallet_provisioner;
mod browser_wallets;
pub use browser_oneoff::run as run_browser_oneoff_operator;
pub use browser_wallet_provisioner::run as run_browser_wallet_provisioner;
#[cfg(test)]
mod local_financial_system;
mod manual_wallets;
mod native_financial;
mod native_observer;
mod native_wallets;
#[cfg(test)]
mod test_passkeys;
mod wallet_ownership;
mod wallet_provisioning;
mod wallets;
use axum::{
    Extension, Router,
    body::to_bytes,
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};
use azums_platform::{
    Config, RequestId,
    db::{self, PgPool, Row, postgres::PgConnection},
};
pub use onboarding::review_fixture;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    sync::{Arc, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;
pub use wallets::tick as wallet_tick;

#[derive(Clone)]
pub struct IdentityState {
    pub pool: PgPool,
    pub config: Arc<Config>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Error(StatusCode, &'static str);
type Result<T> = std::result::Result<T, Error>;
impl From<db::Error> for Error {
    fn from(_: db::Error) -> Self {
        Self(
            StatusCode::SERVICE_UNAVAILABLE,
            "identity persistence unavailable",
        )
    }
}
fn bad(message: &'static str) -> Error {
    Error(StatusCode::BAD_REQUEST, message)
}
fn denied(message: &'static str) -> Error {
    Error(StatusCode::FORBIDDEN, message)
}
fn missing() -> Error {
    Error(StatusCode::NOT_FOUND, "object not found")
}
fn unauthorized() -> Error {
    Error(StatusCode::UNAUTHORIZED, "valid authentication required")
}
fn internal() -> Error {
    Error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "identity operation unavailable",
    )
}
fn conflict(message: &'static str) -> Error {
    Error(StatusCode::CONFLICT, message)
}
fn parse<T: DeserializeOwned>(body: Value) -> Result<T> {
    serde_json::from_value(body).map_err(|_| bad("valid request fields required"))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
fn uid(value: &str) -> Result<Uuid> {
    Uuid::parse_str(value).map_err(|_| bad("valid object ID required"))
}
fn name(value: &str) -> Result<String> {
    let value = value.trim();
    if !(2..=80).contains(&value.chars().count()) || value.chars().any(char::is_control) {
        return Err(bad("name must contain 2-80 characters"));
    }
    Ok(value.to_owned())
}
fn email(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    if value.len() > 254 || !value.is_ascii() {
        return Err(bad("valid ASCII email required"));
    }
    let Some((local, domain)) = value.split_once('@') else {
        return Err(bad("valid email required"));
    };
    if local.is_empty()
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || !local
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
        || !domain
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
    {
        return Err(bad("valid email required"));
    }
    Ok(value)
}
fn permissions(role: &str) -> Vec<&'static str> {
    let mut result = vec![
        "support:read",
        "billing:read",
        "organization:read",
        "members:read",
        "jobs:read",
        "signers:read",
        "wallets:read",
        "destinations:read",
        "solana:read",
        "base:read",
        "collections:read",
        "orders:read",
        "outcomes:read",
        "payouts:read",
        "webhooks:read",
    ];
    match role {
        "owner" | "admin" => result.extend([
            "members:write",
            "signers:write",
            "wallets:write",
            "destinations:write",
            "solana:write",
            "base:write",
            "collections:write",
            "orders:write",
            "webhooks:write",
            "keys:read",
            "keys:write",
            "jobs:write",
            "audit:read",
        ]),
        "developer" => result.extend([
            "keys:read",
            "keys:write",
            "jobs:write",
            "signers:write",
            "wallets:write",
            "destinations:write",
            "solana:write",
            "base:write",
            "collections:write",
            "orders:write",
            "webhooks:write",
        ]),
        "operator" => result.extend([
            "jobs:write",
            "signers:write",
            "wallets:write",
            "destinations:write",
            "solana:write",
            "base:write",
            "collections:write",
            "orders:write",
            "webhooks:write",
        ]),
        "finance" | "auditor" => result.push("audit:read"),
        "approver" => result.push("payouts:approve"),
        _ => return vec![],
    }
    if matches!(role, "owner" | "admin" | "developer" | "operator") {
        result.push("payouts:write");
    }
    if matches!(role, "owner" | "admin") {
        result.push("payouts:approve");
    }
    if matches!(
        role,
        "owner" | "admin" | "developer" | "operator" | "finance"
    ) {
        result.push("outcomes:write");
        result.push("support:write");
    }
    if matches!(role, "owner" | "admin" | "finance") {
        result.push("billing:write");
    }
    result
}
const KEY_SCOPES: [&str; 27] = [
    "support:read",
    "billing:read",
    "outcomes:read",
    "outcomes:write",
    "payouts:read",
    "payouts:write",
    "organization:read",
    "members:read",
    "jobs:read",
    "jobs:write",
    "audit:read",
    "signers:read",
    "wallets:read",
    "destinations:read",
    "solana:read",
    "base:read",
    "collections:read",
    "orders:read",
    "webhooks:read",
    "signers:write",
    "wallets:write",
    "destinations:write",
    "solana:write",
    "base:write",
    "collections:write",
    "orders:write",
    "webhooks:write",
];
const ROLES: [&str; 7] = [
    "owner",
    "admin",
    "developer",
    "operator",
    "finance",
    "approver",
    "auditor",
];

struct Reply {
    status: StatusCode,
    body: Value,
    cookie: Option<String>,
}
fn ok(body: Value) -> Reply {
    Reply {
        status: StatusCode::OK,
        body,
        cookie: None,
    }
}
fn created(body: Value) -> Reply {
    Reply {
        status: StatusCode::CREATED,
        body,
        cookie: None,
    }
}
fn session_cookie_name(environment: &str, hosted: bool) -> &'static str {
    match environment {
        "production" if hosted => "__Host-azums_session",
        "staging" if hosted => "__Host-azums_staging_session",
        "sandbox" if hosted => "__Host-azums_sandbox_session",
        "local" => "azums_session",
        "sandbox" => "azums_sandbox_session",
        _ => "azums_disabled_session",
    }
}
fn session_cookie_value(environment: &str, token: &str, max_age: u32, secure: bool) -> String {
    let name = session_cookie_name(environment, secure);
    let secure = if secure { "; Secure" } else { "" };
    format!("{name}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{secure}")
}
fn with_cookie(mut reply: Reply, token: &str, config: &Config) -> Reply {
    reply.cookie = Some(session_cookie_value(
        &config.environment,
        token,
        28800,
        config.browser_boundary.hosted,
    ));
    reply
}
struct Session {
    id: Uuid,
    user_id: Uuid,
    email: String,
    display_name: String,
    email_verified: bool,
    mfa_enabled: bool,
    mfa_verified: bool,
}
fn cookie_token<'a>(headers: &'a HeaderMap, environment: &str, hosted: bool) -> Result<&'a str> {
    let prefix = format!("{}=", session_cookie_name(environment, hosted));
    headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.split(';')
                .map(str::trim)
                .find_map(|p| p.strip_prefix(prefix.as_str()))
        })
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(unauthorized)
}
async fn session(
    conn: &mut PgConnection,
    headers: &HeaderMap,
    require_mfa: bool,
    config: &Config,
) -> Result<Session> {
    let hash = crypto::hash(cookie_token(
        headers,
        &config.environment,
        config.browser_boundary.hosted,
    )?);
    let row=db::query("SELECT s.id,s.user_id,s.mfa_verified,u.email,u.display_name,u.email_verified,u.mfa_cipher IS NOT NULL AS mfa_enabled FROM iam_sessions s JOIN iam_users u ON u.id=s.user_id WHERE s.token_hash=$1 AND s.expires_at>now() AND s.audience='customer'")
        .bind(hash).fetch_optional(conn).await?.ok_or_else(unauthorized)?;
    let result = Session {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        email_verified: row.try_get("email_verified")?,
        mfa_enabled: row.try_get("mfa_enabled")?,
        mfa_verified: row.try_get("mfa_verified")?,
    };
    if require_mfa && !(result.email_verified && result.mfa_enabled && result.mfa_verified) {
        return Err(denied("verified email and MFA are required"));
    }
    Ok(result)
}
async fn new_session(conn: &mut PgConnection, user_id: Uuid, mfa: bool) -> Result<String> {
    let token = crypto::random_token();
    db::query("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,$4)")
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(crypto::hash(&token))
        .bind(mfa)
        .execute(conn)
        .await?;
    Ok(token)
}
async fn audit(
    conn: &mut PgConnection,
    org: Option<Uuid>,
    actor: Uuid,
    action: &str,
    object: Uuid,
    request: Uuid,
    details: Value,
) -> Result<()> {
    db::query("INSERT INTO iam_audit(organization_id,actor_id,action,object_id,request_id,details) VALUES($1,$2,$3,$4,$5,$6::jsonb)").bind(org).bind(actor).bind(action).bind(object).bind(request).bind(details.to_string()).execute(conn).await?;
    Ok(())
}
async fn rate(conn: &mut PgConnection, bucket: &str, limit: i32) -> Result<()> {
    let count:i32=db::query_scalar("INSERT INTO iam_rate_limits(bucket,window_start,count) VALUES($1,floor(extract(epoch FROM now())/60)::bigint,1) ON CONFLICT(bucket,window_start) DO UPDATE SET count=iam_rate_limits.count+1 RETURNING count").bind(crypto::hash(bucket)).fetch_one(conn).await?;
    if count > limit {
        return Err(Error(
            StatusCode::TOO_MANY_REQUESTS,
            "request quota reached; retry in the next minute",
        ));
    }
    Ok(())
}
async fn mail(
    conn: &mut PgConnection,
    config: &Config,
    recipient: &str,
    kind: &str,
    token: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let cipher = crypto::seal(
        &config.identity_key,
        &format!("mail:{id}"),
        token.as_bytes(),
    )
    .map_err(|_| internal())?;
    db::query("INSERT INTO iam_mail_outbox(id,recipient,kind,token_cipher) VALUES($1,$2,$3,$4)")
        .bind(id)
        .bind(recipient)
        .bind(kind)
        .bind(cipher)
        .execute(&mut *conn)
        .await?;
    if config.smtp_delivery {
        db::query("INSERT INTO iam_mail_delivery(outbox_id) VALUES($1)")
            .bind(id)
            .execute(conn)
            .await?;
    }
    Ok(id)
}
async fn billing_notice(conn: &mut PgConnection, config: &Config, recipient: &str) -> Result<Uuid> {
    let id = Uuid::new_v4();
    let cipher = crypto::seal(
        &config.identity_key,
        &format!("mail:{id}"),
        b"billing-failure-notice-v1",
    )
    .map_err(|_| internal())?;
    db::query("INSERT INTO iam_mail_outbox(id,recipient,kind,token_cipher) VALUES($1,$2,'billing_payment_failed',$3)").bind(id).bind(recipient).bind(cipher).execute(&mut *conn).await?;
    if config.smtp_delivery {
        db::query("INSERT INTO iam_mail_delivery(outbox_id) VALUES($1)")
            .bind(id)
            .execute(conn)
            .await?;
    }
    Ok(id)
}
pub async fn local_mailbox(
    pool: &PgPool,
    config: &Config,
    recipient: &str,
) -> std::result::Result<Value, &'static str> {
    if !matches!(config.environment.as_str(), "local" | "sandbox")
        || !config.faults_enabled
        || config.smtp_delivery
    {
        return Err("local delivery fixture is disabled");
    }
    let recipient = email(recipient).map_err(|_| "valid recipient required")?;
    let mut tx = pool.begin().await.map_err(|_| "mailbox unavailable")?;
    let row=db::query("SELECT id,kind,token_cipher FROM iam_mail_outbox WHERE recipient=$1 AND delivered_at IS NULL ORDER BY created_at DESC LIMIT 1 FOR UPDATE SKIP LOCKED").bind(recipient).fetch_optional(&mut *tx).await.map_err(|_|"mailbox unavailable")?.ok_or("no undelivered local message")?;
    let id: Uuid = row.try_get("id").map_err(|_| "mailbox unavailable")?;
    let kind: String = row.try_get("kind").map_err(|_| "mailbox unavailable")?;
    let cipher: Vec<u8> = row
        .try_get("token_cipher")
        .map_err(|_| "mailbox unavailable")?;
    let token = String::from_utf8(
        crypto::unseal(&config.identity_key, &format!("mail:{id}"), &cipher)
            .map_err(|_| "mailbox decryption failed")?,
    )
    .map_err(|_| "mailbox unavailable")?;
    db::query("UPDATE iam_mail_outbox SET delivered_at=now() WHERE id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "mailbox unavailable")?;
    tx.commit().await.map_err(|_| "mailbox unavailable")?;
    Ok(json!({"kind":kind,"token":token,"delivery_mode":"local_fixture"}))
}

static PASSWORD_SLOTS: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
async fn password_work<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    let permit = PASSWORD_SLOTS
        .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(4)))
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| internal())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(|_| internal())
}

pub fn router(state: IdentityState) -> Router {
    Router::new()
        .route(
            "/v1/organizations/{org}/wallet-provisioning/batches",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-provisioning/batches/{batch}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-provisioning/jobs/{job}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-provisioning/jobs/{job}/credential",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-enrollments",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-enrollments/{enrollment}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-enrollments/{enrollment}/credential",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallet-enrollments/{enrollment}/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallets/{wallet}/balances",
            get(handle),
        )
        .route("/v1/billing/paystack/webhook", post(handle))
        .route("/v1/organizations/{org}/billing/plans", get(handle))
        .route("/v1/organizations/{org}/billing/status", get(handle))
        .route("/v1/organizations/{org}/billing/checkout", post(handle))
        .route("/v1/organizations/{org}/billing/checkouts", get(handle))
        .route(
            "/v1/organizations/{org}/billing/checkouts/{id}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/checkouts/{id}/verify",
            post(handle),
        )
        .route("/v1/organizations/{org}/billing/receipts", get(handle))
        .route("/v1/organizations/{org}/billing/currencies", get(handle))
        .route("/v1/organizations/{org}/billing/quotes", post(handle))
        .route("/v1/organizations/{org}/billing/quotes/{id}", get(handle))
        .route("/v1/organizations/{org}/developer/overview", get(handle))
        .route(
            "/v1/organizations/{org}/developer/transactions/{id}",
            get(handle),
        )
        .route("/v1/organizations/{org}/support/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/support/requests",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/support/requests/{id}", get(handle))
        .route(
            "/v1/organizations/{org}/support/requests/{id}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/support/requests/{id}/actions",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/support/requests/{id}/grants",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/support/requests/{id}/grants/{grant}/revoke",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/support/requests/{id}/grants/{grant}/export",
            get(handle),
        )
        .route("/v1/organizations/{org}/billing/exports", get(handle))
        .route(
            "/v1/organizations/{org}/billing/preview/{month}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/invoices/{invoice}/disputes",
            post(handle),
        )
        .route("/v1/billing/provider-callback", post(handle))
        .route("/v1/organizations/{org}/billing/capabilities", get(handle))
        .route("/v1/organizations/{org}/billing/catalog", get(handle))
        .route(
            "/v1/organizations/{org}/billing/subscription",
            get(handle).put(handle),
        )
        .route("/v1/organizations/{org}/billing/preview", get(handle))
        .route("/v1/organizations/{org}/billing/reconcile", post(handle))
        .route("/v1/organizations/{org}/billing/replay", post(handle))
        .route("/v1/organizations/{org}/billing/usage", get(handle))
        .route("/v1/organizations/{org}/billing/costs", get(handle))
        .route("/v1/organizations/{org}/billing/ledger", get(handle))
        .route("/v1/organizations/{org}/billing/events", get(handle))
        .route(
            "/v1/organizations/{org}/billing/invoices",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/invoices/{invoice}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/invoices/{invoice}/credits",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/invoices/{invoice}/collections",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/collections/{attempt}/lookup",
            post(handle),
        )
        .route("/v1/auth/register", post(handle))
        .route("/v1/auth/login", post(handle))
        .route("/v1/internal/auth/login", post(handle))
        .route("/v1/internal/auth/mfa", post(handle))
        .route("/v1/internal/auth/logout", post(handle))
        .route("/v1/internal/session", get(handle))
        .route(
            "/v1/internal/organizations/{org}/restrictions",
            get(handle).post(handle),
        )
        .route("/v1/internal/overview", get(handle))
        .route("/v1/internal/sections/{section}", get(handle))
        .route("/v1/public/beta-requests", post(handle))
        .route("/v1/internal/integrations", get(handle))
        .route("/v1/organizations/{org}/integrations", get(handle))
        .route("/v1/organizations/{org}/services", get(handle))
        .route("/v1/organizations/{org}/workflows", get(handle))
        .route(
            "/v1/organizations/{org}/workflows/page/{cursor}",
            get(handle),
        )
        .route("/v1/organizations/{org}/workflows/{kind}/{id}", get(handle))
        .route("/v1/organizations/{org}/reliability", get(handle))
        .route("/v1/organizations/{org}/access", get(handle))
        .route("/v1/auth/logout", post(handle))
        .route("/v1/auth/me", get(handle))
        .route("/v1/auth/verify-email", post(handle))
        .route("/v1/auth/resend-verification", post(handle))
        .route("/v1/auth/mfa/enroll", post(handle))
        .route("/v1/auth/mfa/confirm", post(handle))
        .route("/v1/auth/mfa/verify", post(handle))
        .route("/v1/organizations", get(handle).post(handle))
        .route("/v1/organizations/{org}", get(handle))
        .route("/v1/organizations/{org}/members", get(handle))
        .route("/v1/organizations/{org}/members/{member}", patch(handle))
        .route("/v1/organizations/{org}/invitations", post(handle))
        .route("/v1/invitations/accept", post(handle))
        .route("/v1/organizations/{org}/keys", get(handle).post(handle))
        .route("/v1/organizations/{org}/keys/{key}", delete(handle))
        .route("/v1/organizations/{org}/keys/{key}/rotate", post(handle))
        .route("/v1/organizations/{org}/audit", get(handle))
        .route(
            "/v1/organizations/{org}/sandbox/jobs",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/sandbox/jobs/{job}", get(handle))
        .route("/v1/organizations/{org}/production/activate", post(handle))
        .route("/v1/organizations/{org}/onboarding", get(handle))
        .route("/v1/organizations/{org}/onboarding/profile", patch(handle))
        .route("/v1/organizations/{org}/onboarding/plan", put(handle))
        .route(
            "/v1/organizations/{org}/onboarding/kyb",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/onboarding/kyb/{submission}",
            get(handle),
        )
        .route("/v1/organizations/{org}/registry", get(handle))
        .route("/v1/organizations/{org}/registry/resolve", post(handle))
        .route("/v1/organizations/{org}/registry/convert", post(handle))
        .route(
            "/v1/organizations/{org}/registry/source-checks",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/registry/source-checks/{check}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/deposit-destinations/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/deposit-destinations",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/deposit-destinations/{destination}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/deposit-destinations/observations",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/deposit-destinations/observations/{observation}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/examples",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/streams",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/streams/{stream}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/streams/{stream}/control",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/streams/{stream}/pages",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/streams/{stream}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-indexer/pages/{page}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/capabilities",
            get(handle),
        )
        .route("/v1/organizations/{org}/base-indexer/examples", get(handle))
        .route(
            "/v1/organizations/{org}/base-indexer/streams",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/streams/{stream}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/streams/{stream}/control",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/streams/{stream}/pages",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/streams/{stream}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/pages/{page}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-indexer/streams/{stream}/transactions",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/collections/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/collections",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/collections/control",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/collections/reconcile",
            post(handle),
        )
        .route("/v1/organizations/{org}/payouts/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/payouts/control",
            get(handle).patch(handle),
        )
        .route("/v1/organizations/{org}/payouts", get(handle).post(handle))
        .route("/v1/organizations/{org}/payouts/{payout}", get(handle))
        .route(
            "/v1/organizations/{org}/payouts/{payout}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payouts/{payout}/approve",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/payouts/{payout}/signed",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/payouts/{payout}/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/payout-batches/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payout-batches",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/payout-batches/{batch}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payout-batches/{batch}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payout-batches/{batch}/retry-safe",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/payout-batches/{batch}/events/{event}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/financial/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/financial/control",
            get(handle).patch(handle),
        )
        .route(
            "/v1/organizations/{org}/financial/policies",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/financial/budgets", get(handle))
        .route(
            "/v1/organizations/{org}/financial/authorizations",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/financial/authorizations/{authorization}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/financial/authorizations/{authorization}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/control",
            get(handle).patch(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/policies",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/requests",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/reservations",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/reservations/{reservation}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/reservations/{reservation}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/solana-sponsorship/usage",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/control",
            get(handle).patch(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/policies",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/requests",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/reservations",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/reservations/{reservation}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/reservations/{reservation}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/usage",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/accounts",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/base-sponsorship/accounts/{account}",
            patch(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/control",
            get(handle).patch(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/quotes",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}/attestation",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}/cancel",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}/mint-approve",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}/mint-signed",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/crosschain-intents/{intent}/reconcile",
            post(handle),
        )
        .route("/v1/organizations/{org}/risk/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/risk/control",
            get(handle).patch(handle),
        )
        .route("/v1/organizations/{org}/risk/screenings", post(handle))
        .route("/v1/organizations/{org}/risk/cases", get(handle))
        .route(
            "/v1/organizations/{org}/risk/cases/{case}/review",
            post(handle),
        )
        .route("/v1/organizations/{org}/risk/reviews", get(handle))
        .route("/v1/organizations/{org}/risk/authorizations", get(handle))
        .route("/v1/organizations/{org}/treasury", get(handle).post(handle))
        .route("/v1/organizations/{org}/treasury/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/treasury/accounts/{treasury}/confirm",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/treasury/accounts/{treasury}/disable",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/treasury/rules",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/treasury/rules/{rule}/evaluate",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/treasury/rules/{rule}/control",
            post(handle),
        )
        .route("/v1/organizations/{org}/treasury/proposals", get(handle))
        .route(
            "/v1/organizations/{org}/treasury/proposals/{proposal}/attach",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/treasury/proposals/{proposal}/release",
            post(handle),
        )
        .route("/v1/organizations/{org}/treasury/events", get(handle))
        .route("/v1/checkout/{token}", get(handle))
        .route("/v1/native-checkout/{token}", get(handle))
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/fees",
            post(handle),
        )
        .route(
            "/v1/native-checkout/{token}/solana-pay",
            get(handle).post(handle).options(solana_pay_options),
        )
        .route(
            "/v1/organizations/{org}/native/policy",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/native/payouts/{id}", get(handle))
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/signing-request",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/sign",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/signature",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/dispatch",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/cancel",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/collections",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/collections/{id}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/collections/{id}/observe",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/orders",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/native/orders/{id}", get(handle))
        .route(
            "/v1/organizations/{org}/native/cross-chain",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/cancel",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/source/signing-request",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/attestation",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/attestation/retry",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/source/sign",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/source/signature",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/source/signing-reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/source/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/source/dispatch",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/signing-request",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/sign",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/signature",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/signing-reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/fees",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/cross-chain/{id}/destination/dispatch",
            post(handle),
        )
        .route("/v1/organizations/{org}/native/gas", get(handle))
        .route("/v1/organizations/{org}/native/gas/policy", post(handle))
        .route(
            "/v1/organizations/{org}/native/gas/base-accounts",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/native/gas/base", get(handle))
        .route(
            "/v1/organizations/{org}/native/gas/base/policy",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/gas/base/payouts",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/gas/base/requests/{id}/close",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/compliance",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/compliance/{id}/reviews",
            post(handle),
        )
        .route("/v1/organizations/{org}/native/records", get(handle))
        .route(
            "/v1/organizations/{org}/native/treasury/policies",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/treasury/proposals/{id}/prepare",
            post(handle),
        )
        .route("/v1/organizations/{org}/native/outcomes", get(handle))
        .route(
            "/v1/organizations/{org}/native/outcomes/receipts/{id}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/outcomes/{kind}/{id}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/outcomes/{kind}/{id}/issue",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/outcomes/{kind}/{id}/assertions",
            post(handle),
        )
        .route("/v1/organizations/{org}/native/billing", get(handle))
        .route(
            "/v1/organizations/{org}/native/billing/invoices/{id}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/native/billing/invoices",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/payouts/{id}/signing-reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/webhooks/{id}/replay",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/webhooks",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/webhooks/{id}/disable",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/batches",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/native/batches/{id}", get(handle))
        .route(
            "/v1/organizations/{org}/native/batches/{id}/items/{index}/prepare",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/treasury",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/native/treasury/{id}/sweep",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/capabilities",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/allocations",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/acknowledgements",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/disputes",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/disputes/{dispute}/resolve",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/evaluate",
            post(handle),
        )
        .route("/v1/organizations/{org}/recovery/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/recovery/cases",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/recovery/cases/{case}", get(handle))
        .route(
            "/v1/organizations/{org}/recovery/cases/{case}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/recovery/cases/{case}/actions",
            post(handle),
        )
        .route("/v1/organizations/{org}/evidence/capabilities", get(handle))
        .route("/v1/organizations/{org}/evidence/issuer-key", get(handle))
        .route("/v1/organizations/{org}/evidence/receipts", get(handle))
        .route(
            "/v1/organizations/{org}/evidence/receipts/{receipt}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/evidence/receipts/{receipt}/export",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/evidence/receipts/{receipt}/facts",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/evidence/receipts/{receipt}/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/evidence",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/obligations/{obligation}/receipts",
            get(handle).post(handle),
        )
        .route("/v1/organizations/{org}/checkout/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/checkout/settings",
            get(handle).patch(handle),
        )
        .route(
            "/v1/organizations/{org}/payment-orders",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/payment-orders/{order}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payment-orders/{order}/reconcile",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/payment-orders/{order}/allocations",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payment-orders/{order}/events",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/payment-orders/{order}/events/{event}",
            get(handle),
        )
        .route("/v1/organizations/{org}/collections/movements", get(handle))
        .route("/v1/organizations/{org}/collections/unmatched", get(handle))
        .route("/v1/organizations/{org}/collections/events", get(handle))
        .route(
            "/v1/organizations/{org}/collections/events/{event}",
            get(handle),
        )
        .route("/v1/organizations/{org}/webhooks", get(handle).post(handle))
        .route(
            "/v1/organizations/{org}/webhooks/{endpoint}/control",
            post(handle),
        )
        .route("/v1/organizations/{org}/webhooks/deliveries", get(handle))
        .route(
            "/v1/organizations/{org}/webhooks/deliveries/{delivery}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/webhooks/deliveries/{delivery}/replay",
            post(handle),
        )
        .route("/v1/organizations/{org}/webhooks/receipts", get(handle))
        .route("/v1/organizations/{org}/wallets/capabilities", get(handle))
        .route(
            "/v1/organizations/{org}/billing/subscription-offers",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/subscription-quotes",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/subscription-quotes/{id}",
            get(handle),
        )
        .route("/v1/organizations/{org}/billing/subscriptions", get(handle))
        .route(
            "/v1/organizations/{org}/billing/subscriptions/{id}/cancel",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/billing/subscriptions/{id}/reconcile",
            post(handle),
        )
        .route("/v1/organizations/{org}/wallets", get(handle).post(handle))
        .route("/v1/organizations/{org}/wallets/{wallet}", get(handle))
        .route(
            "/v1/organizations/{org}/wallets/{wallet}/ownership",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallets/{wallet}/ownership-request",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/wallets/{wallet}/reconcile",
            post(handle),
        )
        .route("/v1/organizations/{org}/signers/catalog", get(handle))
        .route(
            "/v1/organizations/{org}/signers/bindings",
            get(handle).post(handle),
        )
        .route(
            "/v1/organizations/{org}/signers/bindings/{binding}",
            get(handle),
        )
        .route(
            "/v1/organizations/{org}/signers/bindings/{binding}/requests",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/signers/bindings/{binding}/disable",
            post(handle),
        )
        .route(
            "/v1/organizations/{org}/signers/bindings/{binding}/revoke-challenge",
            post(handle),
        )
        .route("/v1/organizations/{org}/signers/operations", get(handle))
        .route(
            "/v1/organizations/{org}/signers/operations/{operation}",
            get(handle).post(handle),
        )
        .with_state(state)
}

async fn handle(
    State(state): State<IdentityState>,
    Extension(request_id): Extension<RequestId>,
    request: Request,
) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let public_solana_pay =
        native_financial::enabled(&state.config) && native_financial::solana_pay::path(&path);
    let headers = request.headers().clone();
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    let result: Result<Reply> = async {
        if headers
            .get("x-azums-environment")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|v| {
                v != azums_platform::runtime::credential_environment(&state.config.environment)
            })
        {
            return Err(denied(
                "credentials belong to another deployment environment",
            ));
        }
        if path == "/v1/billing/paystack/webhook" && method == Method::POST {
            let raw = to_bytes(request.into_body(), 262144)
                .await
                .map_err(|_| bad("bounded webhook required"))?;
            return paystack::webhook(&state, &headers, &raw).await.map(ok);
        }
        if staff::path(&path) {
            if !staff::enabled(&state.config) {
                return Err(missing());
            }
            if headers.contains_key("authorization") {
                return Err(denied(
                    "staff browser session required; API keys are not staff credentials",
                ));
            }
        }
        let implemented = (native_financial::enabled(&state.config)
            && native_financial::path(&path))
            || workspace_access::path(&path)
            || staff::path(&path)
            || path == website_leads::PATH
            || integrations::path(&path)
            || workflows::path(&path)
            || wallet_provisioning::path(&path)
            || azums_platform::runtime::identity_path(&path)
            || paystack::path(&path)
            || native_wallets::enabled(&state.config) && native_wallets::path(&path);
        if state.config.real_service() && !implemented {
            return Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "a real provider is not configured for this operation",
            ));
        }
        if path == "/v1/billing/provider-callback" && method == Method::POST {
            let raw = to_bytes(request.into_body(), 16384)
                .await
                .map_err(|_| bad("bounded callback required"))?;
            return billing_psp::callback(&state.pool, &state.config, &headers, &raw)
                .await
                .map(ok);
        }
        // Provider callbacks above retain their separate signature boundary.
        // Browser/tenant ingress is restricted to the explicit fixed proxy.
        let peer = state
            .config
            .browser_boundary
            .client_identity(
                peer,
                headers
                    .get("x-azums-client-ip")
                    .and_then(|v| v.to_str().ok()),
                headers.get_all("x-azums-client-ip").iter().count() == 1,
            )
            .map_err(denied)?;
        if public_solana_pay {
            if headers.contains_key("authorization") {
                return Err(denied(
                    "public payer requests do not accept API credentials",
                ));
            }
            let mut conn = state.pool.acquire().await?;
            rate(&mut conn, &format!("native-public-payer:{peer}"), 10).await?;
            rate(&mut conn, "native-public-payer:global", 120).await?;
        } else if method != Method::GET {
            if headers
                .get("origin")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|v| {
                    if path == website_leads::PATH {
                        !website_leads::origin_allowed(
                            &state.config.environment,
                            &state.config.browser_origin,
                            v,
                        )
                    } else {
                        v != state.config.browser_origin
                            && v != state
                                .config
                                .browser_origin
                                .replace("127.0.0.1", "localhost")
                    }
                })
            {
                return Err(denied("origin not allowed"));
            }
            let api_key = headers
                .get("authorization")
                .and_then(|h| h.to_str().ok())
                .is_some_and(|v| {
                    v.strip_prefix("Bearer ").is_some_and(|token| {
                        token.starts_with(azums_platform::runtime::api_key_prefix(
                            &state.config.environment,
                        ))
                    })
                });
            if state.config.browser_boundary.hosted && !api_key && !headers.contains_key("origin") {
                return Err(denied("exact browser origin required"));
            }
            if !api_key && headers.get("x-azums-csrf").and_then(|h| h.to_str().ok()) != Some("1") {
                return Err(denied("CSRF header required"));
            }
        }
        if path == website_leads::PATH {
            if headers.contains_key("authorization") {
                return Err(denied(
                    "public website requests do not accept API credentials",
                ));
            }
            let mut conn = state.pool.acquire().await?;
            rate(&mut conn, &format!("website-beta:{peer}"), 5).await?;
            rate(&mut conn, "website-beta:global", 30).await?;
        }
        if method == Method::GET
            && native_wallets::enabled(&state.config)
            && let Some(org) = native_wallets::wallet_list_org(&path)
            && let Some(query) = request.uri().query()
        {
            return native_wallets::list_with_query(&state, &headers, org, query)
                .await
                .map(ok);
        }
        if (path.starts_with("/v1/auth/") || path.starts_with("/v1/internal/auth/"))
            && method != Method::GET
        {
            let mut conn = state.pool.acquire().await?;
            rate(&mut conn, &format!("auth:{peer}:{path}"), 30).await?;
        }
        let body = if method == Method::GET {
            json!({})
        } else {
            let bytes = to_bytes(
                request.into_body(),
                if path == website_leads::PATH {
                    16384
                } else if path.ends_with("/solana-indexer/streams")
                    || path.ends_with("/base-indexer/streams")
                    || path.ends_with("/pages")
                        && (path.contains("/solana-indexer/") || path.contains("/base-indexer/"))
                {
                    1048576
                } else if path.split('/').nth(4) == Some("payout-batches")
                    || wallet_provisioning::is_batch_collection(&path)
                {
                    32768
                } else if method == Method::POST
                    && path.split('/').nth(4) == Some("base-sponsorship")
                    && path.split('/').nth(5) == Some("policies")
                    && path.split('/').count() == 6
                {
                    // Up to 200 explicit account UUIDs plus bounded policy fields.
                    16384
                } else {
                    4096
                },
            )
            .await
            .map_err(|_| bad("request exceeds input limit"))?;
            if bytes.is_empty() {
                json!({})
            } else {
                serde_json::from_slice(&bytes).map_err(|_| bad("valid JSON required"))?
            }
        };
        if workspace_access::path(&path) {
            return workspace_access::route(&state, &path, &headers).await;
        }
        if path == website_leads::PATH {
            return website_leads::submit(&state, &headers, body).await;
        }
        if method == Method::GET
            && let Some(token) = path.strip_prefix("/v1/checkout/")
        {
            let mut conn = state.pool.acquire().await?;
            rate(&mut conn, &format!("checkout-public:{peer}"), 120).await?;
            return checkout::public(&mut conn, &state.config, token)
                .await
                .map(ok);
        }
        operations::execute(&state, &method, &path, &headers, body, request_id.0).await
    }
    .await;
    let mut reply = match result {
        Ok(reply) => reply,
        Err(Error(status, message)) => {
            if status.is_server_error() {
                tracing::error!(event="identity_operation_failed",request_id=%request_id.0,alert=true)
            }
            let code = match status.as_u16() {
                400 => "invalid_request",
                401 => "unauthorized",
                402 => "billing_overdue",
                403 => "forbidden",
                404 => "not_found",
                409 => "conflict",
                422 => "invalid_semantics",
                429 => "rate_limited",
                _ => "service_unavailable",
            };
            Reply {
                status,
                body: json!({"code":code,"message":message}),
                cookie: None,
            }
        }
    };
    reply.body["request_id"] = json!(request_id.0);
    let mut response = (reply.status, axum::Json(reply.body)).into_response();
    if let Some(cookie) = reply.cookie.and_then(|v| HeaderValue::from_str(&v).ok()) {
        response.headers_mut().insert("set-cookie", cookie);
    }
    if reply.status == StatusCode::TOO_MANY_REQUESTS {
        response
            .headers_mut()
            .insert("retry-after", HeaderValue::from_static("60"));
    }
    if public_solana_pay {
        solana_pay_headers(&mut response);
    }
    response
}

fn solana_pay_headers(response: &mut Response) {
    for (name, value) in [
        ("access-control-allow-origin", "*"),
        ("access-control-allow-methods", "GET, POST, OPTIONS"),
        ("access-control-allow-headers", "Content-Type, Accept"),
        ("cache-control", "no-store"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
}
async fn solana_pay_options(State(state): State<IdentityState>, request: Request) -> Response {
    if !native_financial::enabled(&state.config)
        || !native_financial::solana_pay::path(request.uri().path())
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    solana_pay_headers(&mut response);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosted_session_issuance_and_logout_are_secure_and_host_only() {
        for max_age in [0, 28800] {
            let cookie = session_cookie_value("sandbox", "test-token", max_age, true);
            assert!(cookie.starts_with("__Host-azums_sandbox_session=test-token;"));
            assert!(cookie.contains("; HttpOnly; SameSite=Strict; Path=/;"));
            assert!(cookie.ends_with("; Secure"));
            assert!(!cookie.contains("Domain="));
        }
        assert_eq!(
            session_cookie_value("local", "test-token", 28800, false),
            "azums_session=test-token; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800"
        );
    }
    #[test]
    fn hosted_sessions_do_not_accept_a_legacy_or_sibling_domain_cookie() {
        let legacy = "a".repeat(64);
        let hosted = "b".repeat(64);
        let mut headers = HeaderMap::new();
        let Ok(value) = HeaderValue::from_str(&format!(
            "azums_sandbox_session={legacy}; __Host-azums_sandbox_session={hosted}"
        )) else {
            panic!("invalid cookie fixture")
        };
        headers.insert("cookie", value);
        assert_eq!(
            cookie_token(&headers, "sandbox", true).ok(),
            Some(hosted.as_str())
        );
        assert_eq!(
            cookie_token(&headers, "sandbox", false).ok(),
            Some(legacy.as_str())
        );
        let Ok(value) = HeaderValue::from_str(&format!("azums_sandbox_session={legacy}")) else {
            panic!("invalid cookie fixture")
        };
        headers.insert("cookie", value);
        assert!(cookie_token(&headers, "sandbox", true).is_err());
    }
    #[test]
    fn physical_environments_select_different_browser_cookies() {
        let local = "a".repeat(64);
        let sandbox = "b".repeat(64);
        let mut headers = HeaderMap::new();
        let value = HeaderValue::from_str(&format!(
            "azums_session={local}; azums_sandbox_session={sandbox}"
        ));
        if let Ok(value) = value {
            headers.insert("cookie", value);
        } else {
            panic!("invalid cookie test header");
        }
        assert_eq!(
            cookie_token(&headers, "local", false).ok(),
            Some(local.as_str())
        );
        assert_eq!(
            cookie_token(&headers, "sandbox", false).ok(),
            Some(sandbox.as_str())
        );
        assert!(cookie_token(&headers, "production", false).is_err());
    }
    #[test]
    fn staging_and_production_cannot_share_host_cookies() {
        let mut headers = HeaderMap::new();
        let token = "c".repeat(64);
        headers.insert(
            "cookie",
            HeaderValue::from_str(&format!("__Host-azums_staging_session={token}"))
                .unwrap_or_else(|_| panic!("cookie fixture")),
        );
        assert_eq!(
            cookie_token(&headers, "staging", true).ok(),
            Some(token.as_str())
        );
        assert!(cookie_token(&headers, "production", true).is_err());
        let cookie = session_cookie_value("production", &token, 28800, true);
        assert!(cookie.starts_with("__Host-azums_session="));
        assert!(cookie.ends_with("; Secure"));
        assert!(!cookie.contains("Domain="));
    }
    #[test]
    fn all_roles_have_explicit_restricted_permissions() {
        assert!(permissions("unknown").is_empty());
        for role in ROLES {
            let p = permissions(role);
            assert!(p.contains(&"organization:read"));
            assert_eq!(
                p.contains(&"members:write"),
                matches!(role, "owner" | "admin")
            );
        }
        assert!(!permissions("finance").contains(&"jobs:write"));
        assert!(!permissions("auditor").contains(&"keys:write"));
        assert!(!permissions("approver").contains(&"jobs:write"));
    }
}
