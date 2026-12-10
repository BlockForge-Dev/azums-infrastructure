//! Genuine SaaS purchases. Token custody and historical fixture billing are separate.
use super::operations::{authenticate_org, require};
use super::paystack_client::{Initialization, Paystack};
use super::paystack_model::Plan;
use super::*;
use serde::Deserialize;

fn unavailable() -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "subscription billing is not ready",
    )
}
pub(super) fn path(path: &str) -> bool {
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    parts.len() >= 5
        && parts[0] == "v1"
        && parts[1] == "organizations"
        && uid(parts[2]).is_ok()
        && matches!(
            &parts[3..],
            [
                "billing",
                "plans"
                    | "status"
                    | "checkout"
                    | "checkouts"
                    | "receipts"
                    | "currencies"
                    | "quotes"
                    | "subscription-offers"
                    | "subscription-quotes"
                    | "subscriptions"
            ] | ["billing", "checkouts", _]
                | ["billing", "checkouts", _, "verify"]
                | ["billing", "quotes", _]
                | ["billing", "subscription-quotes", _]
                | ["billing", "subscriptions", _, "cancel" | "reconcile"]
        )
}
fn provider(config: &Config) -> Result<Paystack> {
    Paystack::load(config)
        .map_err(|_| unavailable())?
        .ok_or_else(unavailable)
}
fn decode(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(|_| internal())
}

pub(super) async fn developer_access(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
) -> Result<bool> {
    if config.environment != "staging" {
        return Ok(false);
    }
    // Free testnet access is not a paid entitlement. A verified paid term that
    // has expired must still follow its cancellation/grace controls.
    Ok(!db::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM commercial_payment_receipts WHERE organization_id=$1)",
    )
    .bind(org)
    .fetch_one(conn)
    .await?)
}
pub(super) async fn team_seat_limit(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
) -> Result<Option<i64>> {
    if developer_access(conn, config, org).await? {
        return super::pricing::catalog()
            .map_err(|_| internal())?
            .plans
            .iter()
            .find(|p| p.id == "developer")
            .and_then(|p| p.team_seats)
            .map(|n| Some(i64::from(n)))
            .ok_or_else(internal);
    }
    if config.environment != "staging" {
        return Ok(None);
    }
    let plan:Option<String>=db::query_scalar("SELECT plan_document::jsonb->>'id' FROM commercial_access_grants g WHERE organization_id=$1 AND valid_from<=now() AND valid_until>now() AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id) ORDER BY valid_until DESC LIMIT 1").bind(org).fetch_optional(&mut *conn).await?;
    let base = plan
        .as_deref()
        .and_then(|p| p.rsplit_once('_'))
        .map(|(base, _)| base);
    Ok(super::pricing::catalog()
        .map_err(|_| internal())?
        .plans
        .iter()
        .find(|p| Some(p.id.as_str()) == base)
        .and_then(|p| p.team_seats)
        .map(i64::from))
}

/// Resolve the purchased provisioning capacity from the immutable paid term.
/// Callers hold the organization lock when admitting work or claiming dispatch.
pub(super) async fn wallet_plan_limit(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
) -> Result<Option<i32>> {
    if !config.real_service() {
        return Ok(None);
    }
    let (has_cap, document, digest): (bool, Option<String>, Option<String>) = db::query_as(
        "WITH bound_grants AS (
           SELECT g.id,g.plan_document,g.plan_sha256,g.valid_from,g.valid_until,
                  r.id AS receipt_id,r.checkout_id
           FROM commercial_access_grants g
           JOIN commercial_payment_receipts r ON r.id=g.receipt_id AND r.organization_id=g.organization_id
           JOIN commercial_checkouts c ON c.id=r.checkout_id AND c.organization_id=r.organization_id
           WHERE g.organization_id=$1 AND c.environment=$2 AND g.valid_from<=statement_timestamp()
         )
         SELECT history.has_cap,eligible.plan_document,eligible.plan_sha256
         FROM (SELECT EXISTS(SELECT 1 FROM bound_grants
                             WHERE plan_document::jsonb ? 'provisioned_wallet_limit') AS has_cap) history
         LEFT JOIN LATERAL (
           SELECT g.plan_document,g.plan_sha256 FROM bound_grants g
           WHERE NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id)
             AND (g.valid_until>statement_timestamp() OR EXISTS(
               SELECT 1 FROM commercial_billing_notifications n
               JOIN commercial_subscription_invoices i ON i.id=n.invoice_id
               JOIN commercial_subscriptions s ON s.id=i.subscription_id AND s.organization_id=n.organization_id
               WHERE n.organization_id=$1 AND i.outcome='failed' AND i.period_start<=statement_timestamp()
                 AND n.grace_until>statement_timestamp() AND g.valid_from<i.period_start AND g.valid_until>=i.period_start
                 AND (g.checkout_id=s.checkout_id OR EXISTS(
                   SELECT 1 FROM commercial_subscription_invoices preceding
                   WHERE preceding.subscription_id=s.id AND preceding.receipt_id=g.receipt_id
                 ))))
           ORDER BY (g.valid_until>statement_timestamp()) DESC,g.valid_from DESC,g.id DESC
           LIMIT 1
         ) eligible ON history.has_cap",
    )
    .bind(org)
    .bind(&config.environment)
    .fetch_one(conn)
    .await?;
    if !has_cap {
        return Ok(None);
    }
    let no_allowance = || {
        Error(
            StatusCode::PAYMENT_REQUIRED,
            "an active plan with a wallet allowance is required",
        )
    };
    let (document, digest) = document.zip(digest).ok_or_else(no_allowance)?;
    if crypto::hash(&document) != digest {
        return Err(internal());
    }
    let plan: Plan = serde_json::from_str(&document).map_err(|_| internal())?;
    plan.provisioned_wallet_limit
        .filter(|limit| *limit > 0)
        .map(Some)
        .ok_or_else(no_allowance)
}
pub(super) async fn require_team_seat(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
    reserve_pending: bool,
) -> Result<()> {
    if let Some(limit) = team_seat_limit(conn, config, org).await? {
        let used:i64=db::query_scalar("SELECT (SELECT count(*) FROM iam_memberships WHERE organization_id=$1 AND active)+(CASE WHEN $2 THEN (SELECT count(DISTINCT email) FROM iam_invitations WHERE organization_id=$1 AND accepted_at IS NULL AND expires_at>now()) ELSE 0 END)").bind(org).bind(reserve_pending).fetch_one(conn).await?;
        if used >= limit {
            return Err(Error(
                StatusCode::PAYMENT_REQUIRED,
                "the current plan's team seats are full",
            ));
        }
    }
    Ok(())
}

pub(super) async fn feature(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
    name: &str,
) -> Result<()> {
    if !config.real_service() {
        return Ok(());
    }
    if matches!(name, "api_keys" | "team_management") && developer_access(conn, config, org).await?
    {
        return Ok(());
    }
    let allowed:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_access_grants g WHERE organization_id=$1 AND valid_from<=now() AND valid_until>now() AND (plan_document::jsonb->'features') ? $2 AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id)) OR EXISTS(SELECT 1 FROM commercial_billing_notifications n JOIN commercial_subscription_invoices i ON i.id=n.invoice_id JOIN commercial_subscriptions s ON s.id=i.subscription_id WHERE n.organization_id=$1 AND i.outcome='failed' AND i.period_start<=now() AND n.grace_until>now() AND EXISTS(SELECT 1 FROM commercial_access_grants g JOIN commercial_payment_receipts r ON r.id=g.receipt_id WHERE g.organization_id=$1 AND g.valid_from<i.period_start AND g.valid_until>=i.period_start AND (g.plan_document::jsonb->'features') ? $2 AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations x WHERE x.grant_id=g.id) AND (r.checkout_id=s.checkout_id OR EXISTS(SELECT 1 FROM commercial_subscription_invoices previous WHERE previous.subscription_id=s.id AND previous.receipt_id=r.id))))").bind(org).bind(name).fetch_one(conn).await?;
    if !allowed {
        return Err(Error(
            StatusCode::PAYMENT_REQUIRED,
            "an active paid plan with this feature is required",
        ));
    }
    Ok(())
}

pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    org: Uuid,
    parts: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    require(&principal, "organization:read", false)?;
    require(&principal, "billing:read", false)?;
    if method != Method::GET {
        require(&principal, "billing:write", true)?;
        let active: bool =
            db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
                .bind(org)
                .fetch_one(&mut *tx)
                .await?;
        if !active {
            return Err(denied("organization is suspended"));
        }
        let refreshed = authenticate_org(&mut tx, headers, org, &state.config).await?;
        require(&refreshed, "billing:write", true)?;
    }
    tx.commit().await?;
    if method != Method::GET {
        let mut conn = state.pool.acquire().await?;
        rate(&mut conn, &format!("commercial:{org}"), 10).await?;
    }
    match parts {
        [
            "billing",
            "subscription-offers" | "subscription-quotes" | "subscriptions",
        ]
        | ["billing", "subscription-quotes", _]
        | ["billing", "subscriptions", _, "cancel" | "reconcile"] => {
            super::subscriptions::route(state, method, org, parts, headers, body).await
        }
        ["billing", "currencies"] if method == Method::GET => {
            super::payment_currencies::catalog().map_err(|_| unavailable())
        }
        ["billing", "quotes"] if method == Method::POST => {
            super::payment_currencies::route(state, org, parts, headers, body).await
        }
        ["billing", "quotes", _] if method == Method::GET => {
            super::payment_currencies::route(state, org, parts, headers, body).await
        }
        ["billing", "plans"] if method == Method::GET => {
            match Paystack::load(&state.config).map_err(|_| unavailable())? {
                Some(p)
                    if !p.transport_only
                        && super::paystack_client::purchase_allowed(&state.config, org) =>
                {
                    Ok(
                        json!({"configured":true,"catalog_version":p.catalog.version,"plans":p.catalog.plans,"environment":state.config.environment}),
                    )
                }
                None | Some(_) => Ok(
                    json!({"configured":false,"plans":[],"environment":state.config.environment,"reason":"Production purchases are closed; supported currencies, proposed tariff approval and recurring-lifecycle acceptance are outstanding"}),
                ),
            }
        }
        ["billing", "status"] if method == Method::GET => {
            let raw:String=db::query_scalar("SELECT jsonb_build_object('environment',$2::text,'grants',COALESCE((SELECT jsonb_agg(jsonb_build_object('id',id,'plan',plan_document::jsonb,'valid_from',valid_from,'valid_until',valid_until)) FROM commercial_access_grants g WHERE organization_id=$1 AND valid_from<=now() AND valid_until>now() AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id)),'[]'::jsonb))::text").bind(org).bind(&state.config.environment).fetch_one(&state.pool).await?;
            decode(raw)
        }
        ["billing", "checkout"] if method == Method::POST => {
            initialize(state, org, headers, body).await
        }
        ["billing", "checkouts"] if method == Method::GET => {
            let ids:Vec<Uuid>=db::query_scalar("SELECT id FROM commercial_checkouts WHERE organization_id=$1 AND environment=$2 ORDER BY created_at DESC LIMIT 50").bind(org).bind(&state.config.environment).fetch_all(&state.pool).await?;
            let mut values = Vec::new();
            for id in ids {
                values.push(checkout(state, org, id).await?);
            }
            Ok(json!({"checkouts":values}))
        }
        ["billing", "checkouts", id] if method == Method::GET => {
            checkout(state, org, uid(id)?).await
        }
        ["billing", "checkouts", id, "verify"] if method == Method::POST => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Empty {}
            let _: Empty = parse(body)?;
            let id = uid(id)?;
            let p = provider(&state.config)?;
            let reference:String=db::query_scalar("SELECT provider_reference FROM commercial_checkouts WHERE id=$1 AND organization_id=$2 AND environment=$3").bind(id).bind(org).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
            reconcile(state, &p, &reference).await?;
            checkout(state, org, id).await
        }
        ["billing", "receipts"] if method == Method::GET => {
            let raw:String=db::query_scalar("SELECT COALESCE(jsonb_agg(row_to_json(r)),'[]'::jsonb)::text FROM (SELECT id,checkout_id,provider_transaction_id,provider_reference,amount_minor::text,currency,fees_minor::text,verified_at,EXISTS(SELECT 1 FROM commercial_access_grants g JOIN commercial_access_revocations v ON v.grant_id=g.id WHERE g.receipt_id=p.id) AS reversed FROM commercial_payment_receipts p WHERE organization_id=$1 ORDER BY verified_at DESC LIMIT 100) r").bind(org).fetch_one(&state.pool).await?;
            Ok(json!({"receipts":decode(raw)?}))
        }
        _ => Err(missing()),
    }
}

pub(super) async fn checkout(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let row=db::query("SELECT id,plan_document,amount_minor::text AS amount,currency,state,provider_reference,authorization_cipher,created_at::text AS created_at FROM commercial_checkouts WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let status: String = row.try_get("state")?;
    let cipher: Option<Vec<u8>> = row.try_get("authorization_cipher")?;
    let url = if status == "ready" {
        cipher
            .map(|c| {
                crypto::unseal(
                    &state.config.identity_key,
                    &format!("paystack-checkout:{id}"),
                    &c,
                )
                .map_err(|_| internal())
                .and_then(|v| String::from_utf8(v).map_err(|_| internal()))
            })
            .transpose()?
    } else {
        None
    };
    Ok(
        json!({"id":id,"plan":decode(row.try_get("plan_document")?)?,"amount_minor":row.try_get::<String,_>("amount")?,"currency":row.try_get::<String,_>("currency")?,"state":status,"reference":row.try_get::<String,_>("provider_reference")?,"authorization_url":url,"created_at":row.try_get::<String,_>("created_at")?}),
    )
}

async fn initialize(
    state: &IdentityState,
    org: Uuid,
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    if !super::paystack_client::purchase_allowed(&state.config, org) {
        return Err(unavailable());
    }
    if body.get("offer_id").is_some() {
        return super::subscriptions::initialize(state, org, headers, body).await;
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        plan_id: String,
        catalog_version: String,
    }
    let input: Input = parse(body)?;
    let p = provider(&state.config)?;
    if p.transport_only {
        return Err(unavailable());
    }
    if input.catalog_version != p.catalog.version {
        return Err(conflict("plan catalogue changed; review current prices"));
    }
    let plan = p
        .catalog
        .plans
        .iter()
        .find(|v| v.id == input.plan_id)
        .ok_or_else(|| bad("choose an available plan"))?;
    if plan.renewal != "manual" {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "recurring checkout is disabled until explicit renewal consent subscription invoice cancellation and grace-period reconciliation are accepted",
        ));
    }
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (8..=80).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or_else(|| bad("original idempotency key required"))?;
    let key = crypto::hash(key);
    let document = serde_json::to_string(plan).map_err(|_| internal())?;
    let digest = crypto::hash(&document);
    let request_hash = crypto::hash(&format!("{}:{}:{}", p.catalog.version, plan.id, digest));
    let mut tx = state.pool.begin().await?;
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    require(&principal, "billing:write", true)?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    if !active {
        return Err(denied("organization is suspended"));
    }
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    require(&principal, "billing:write", true)?;
    if let Some(row)=db::query("SELECT id,request_sha256 FROM commercial_checkouts WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&key).fetch_optional(&mut *tx).await? {
        if row.try_get::<String,_>("request_sha256")?!=request_hash{return Err(conflict("idempotency key identifies another purchase"));}
        let id=row.try_get("id")?;tx.commit().await?;return checkout(state,org,id).await;
    }
    let unresolved:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_checkouts WHERE organization_id=$1 AND state IN ('initializing','initialization_unknown','ready','pending'))").bind(org).fetch_one(&mut *tx).await?;
    if unresolved {
        return Err(conflict(
            "resolve the original purchase before starting another",
        ));
    }
    db::query("INSERT INTO commercial_catalogs(version,document,document_sha256) VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(&p.catalog.version).bind(&p.catalog_document).bind(&p.catalog_sha256).execute(&mut *tx).await?;
    let original: String =
        db::query_scalar("SELECT document_sha256 FROM commercial_catalogs WHERE version=$1")
            .bind(&p.catalog.version)
            .fetch_one(&mut *tx)
            .await?;
    if original != p.catalog_sha256 {
        return Err(conflict("catalogue versions are immutable"));
    }
    let s = session(&mut tx, headers, true, &state.config).await?;
    let id = Uuid::new_v4();
    let reference = format!("azums-{}-{id}", state.config.environment);
    let metadata = json!({"azums_checkout":id,"organization_id":org,"environment":state.config.environment,"catalog_version":p.catalog.version,"plan_sha256":digest});
    db::query("INSERT INTO commercial_checkouts(id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::numeric,$10,$11,$12,$13,$14,'initializing')").bind(id).bind(org).bind(s.user_id).bind(&state.config.environment).bind(&p.catalog.version).bind(&plan.id).bind(&document).bind(&digest).bind(&plan.amount_minor).bind(&plan.currency).bind(&s.email).bind(&reference).bind(&key).bind(&request_hash).execute(&mut *tx).await?;
    // This commit is the dispatch boundary. A crash/timeout is never permission to POST again.
    tx.commit().await?;
    let (status, cipher) = match p
        .initialize(
            &s.email,
            plan,
            &reference,
            metadata,
            &state.config.browser_origin,
        )
        .await
    {
        Initialization::Ready(url) => (
            "ready",
            Some(
                crypto::seal(
                    &state.config.identity_key,
                    &format!("paystack-checkout:{id}"),
                    url.as_bytes(),
                )
                .map_err(|_| internal())?,
            ),
        ),
        Initialization::Rejected => ("failed", None),
        Initialization::Unknown => ("initialization_unknown", None),
    };
    db::query("UPDATE commercial_checkouts SET state=$2,authorization_cipher=$3,updated_at=now() WHERE id=$1 AND state='initializing'").bind(id).bind(status).bind(cipher).execute(&state.pool).await?;
    checkout(state, org, id).await
}

async fn reconcile(state: &IdentityState, p: &Paystack, reference: &str) -> Result<()> {
    let (payment, evidence) = p.verify(reference).await.map_err(|_| unavailable())?;
    apply_verified(state, reference, payment.clone(), &evidence).await?;
    super::subscriptions::start(state, p, reference, &payment).await
}

pub(super) async fn apply_verified(
    state: &IdentityState,
    reference: &str,
    payment: super::paystack_model::VerifiedPayment,
    evidence: &str,
) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    let org:Uuid=db::query_scalar("SELECT organization_id FROM commercial_checkouts WHERE provider_reference=$1 AND environment=$2").bind(reference).bind(&state.config.environment).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row=db::query("SELECT id,amount_minor::text AS amount,currency,buyer_email,catalog_version,plan_document,plan_sha256,state FROM commercial_checkouts WHERE provider_reference=$1 FOR UPDATE").bind(reference).fetch_one(&mut *tx).await?;
    let id: Uuid = row.try_get("id")?;
    let amount: String = row.try_get("amount")?;
    let currency: String = row.try_get("currency")?;
    let document: String = row.try_get("plan_document")?;
    let digest: String = row.try_get("plan_sha256")?;
    let status: String = row.try_get("state")?;
    let plan: Plan = serde_json::from_str(&document).map_err(|_| internal())?;
    if plan.renewal == "automatic" {
        let consent:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_renewal_consents WHERE checkout_id=$1 AND organization_id=$2)").bind(id).bind(org).fetch_one(&mut *tx).await?;
        if !consent
            || payment.customer_code.is_none()
            || payment.authorization_code.is_none()
            || payment.paid_at.is_none()
        {
            return Err(conflict(
                "fixed renewal consent and verified customer authorization required",
            ));
        }
    }
    let metadata = json!({"azums_checkout":id,"organization_id":org,"environment":state.config.environment,"catalog_version":row.try_get::<String,_>("catalog_version")?,"plan_sha256":digest});
    if payment.reference != reference
        || payment.amount.to_string() != amount
        || payment.currency != currency
        || payment.customer_email != row.try_get::<String, _>("buyer_email")?
        || metadata.as_object().is_none_or(|expected| {
            expected
                .iter()
                .any(|(k, v)| payment.metadata.get(k) != Some(v))
        })
    {
        return Err(conflict(
            "provider evidence does not match the original purchase",
        ));
    }
    if status == "reversed" {
        return Ok(());
    }
    let existing: Option<(Uuid, String)> = db::query_as(
        "SELECT id,provider_transaction_id FROM commercial_payment_receipts WHERE checkout_id=$1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((_, ref original_id)) = existing
        && *original_id != payment.transaction_id
    {
        return Err(conflict("provider transaction identity changed"));
    }
    if payment.status == "success" && existing.is_none() {
        let receipt = Uuid::new_v4();
        db::query("INSERT INTO commercial_payment_receipts(id,checkout_id,organization_id,provider_transaction_id,provider_reference,amount_minor,currency,fees_minor,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6::numeric,$7,$8::numeric,$9)").bind(receipt).bind(id).bind(org).bind(&payment.transaction_id).bind(reference).bind(&amount).bind(&currency).bind(payment.fees.map(|v|v.to_string())).bind(evidence).execute(&mut *tx).await?;
        // Calendar periods, never floating-point days. Renewals start after the last
        // unrevoked grant; the UI discloses this before redirecting to Paystack.
        if plan.renewal == "automatic" {
            let paid = payment.paid_at.as_ref().ok_or_else(internal)?;
            let valid:bool=db::query_scalar("SELECT $1::text::timestamptz<=now()+interval '5 minutes' AND $1::text::timestamptz>= (SELECT created_at-interval '5 minutes' FROM commercial_checkouts WHERE id=$2)").bind(paid).bind(id).fetch_one(&mut *tx).await?;
            if !valid {
                return Err(conflict(
                    "verified payment date does not belong to this checkout",
                ));
            }
            db::query("INSERT INTO commercial_access_grants(id,organization_id,receipt_id,plan_document,plan_sha256,valid_from,valid_until) VALUES($1,$2,$3,$4,$5,$6::text::timestamptz,(($6::text::timestamptz AT TIME ZONE 'UTC')+CASE $7 WHEN 'monthly' THEN interval '1 month' ELSE interval '1 year' END) AT TIME ZONE 'UTC')").bind(Uuid::new_v4()).bind(org).bind(receipt).bind(&document).bind(&digest).bind(paid).bind(&plan.interval).execute(&mut *tx).await?;
        } else {
            db::query("INSERT INTO commercial_access_grants(id,organization_id,receipt_id,plan_document,plan_sha256,valid_from,valid_until) SELECT $1,$2,$3,$4,$5,start_at,((start_at AT TIME ZONE 'UTC')+CASE $6 WHEN 'monthly' THEN interval '1 month' ELSE interval '1 year' END) AT TIME ZONE 'UTC' FROM (SELECT greatest(now(),COALESCE(max(valid_until),now())) AS start_at FROM commercial_access_grants g WHERE organization_id=$2 AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id)) s").bind(Uuid::new_v4()).bind(org).bind(receipt).bind(&document).bind(&digest).bind(&plan.interval).execute(&mut *tx).await?;
        }
        journal(
            &mut tx,
            org,
            receipt,
            "purchase",
            &currency,
            &amount,
            payment.fees.map(|v| v.to_string()),
        )
        .await?;
        db::query("UPDATE commercial_checkouts SET state='paid',next_verify_at=now()+interval '1 day',updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await?;
    } else if payment.status == "reversed" {
        if let Some((receipt, _)) = existing {
            db::query("INSERT INTO commercial_access_revocations(grant_id,reason,evidence_sha256) SELECT id,'provider_payment_reversed',$2 FROM commercial_access_grants WHERE receipt_id=$1 ON CONFLICT DO NOTHING").bind(receipt).bind(evidence).execute(&mut *tx).await?;
            let fees: Option<String> = db::query_scalar(
                "SELECT fees_minor::text FROM commercial_payment_receipts WHERE id=$1",
            )
            .bind(receipt)
            .fetch_one(&mut *tx)
            .await?;
            journal(&mut tx, org, receipt, "reversal", &currency, &amount, fees).await?;
        }
        db::query("UPDATE commercial_checkouts SET state='reversed',updated_at=now() WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    } else {
        let next = if matches!(payment.status.as_str(), "failed" | "abandoned") {
            "failed"
        } else {
            "pending"
        };
        db::query("UPDATE commercial_checkouts SET state=CASE WHEN state='paid' THEN state ELSE $2 END,next_verify_at=now()+CASE WHEN state='paid' THEN interval '1 day' ELSE interval '1 minute' END,updated_at=now() WHERE id=$1").bind(id).bind(next).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn journal(
    conn: &mut PgConnection,
    org: Uuid,
    receipt: Uuid,
    kind: &str,
    currency: &str,
    amount: &str,
    fees: Option<String>,
) -> Result<()> {
    let id = Uuid::new_v4();
    let inserted=db::query("INSERT INTO commercial_payment_journals(id,organization_id,receipt_id,kind,currency) VALUES($1,$2,$3,$4,$5) ON CONFLICT(receipt_id,kind) DO NOTHING").bind(id).bind(org).bind(receipt).bind(kind).bind(currency).execute(&mut *conn).await?.rows_affected();
    if inserted == 0 {
        return Ok(());
    }
    let gross = amount.parse::<u64>().map_err(|_| internal())?;
    let fee = fees
        .as_deref()
        .map(str::parse::<u64>)
        .transpose()
        .map_err(|_| internal())?;
    let mut entries = vec![
        ("processor_receivable", "DEBIT", gross - fee.unwrap_or(0)),
        ("deferred_subscription_revenue", "CREDIT", gross),
    ];
    if let Some(fee) = fee {
        entries.push(("processing_fee_expense", "DEBIT", fee));
    }
    if kind == "reversal" {
        // A payment reversal does not prove the processor refunded its fee.
        entries = vec![
            ("processor_receivable", "DEBIT", gross),
            ("deferred_subscription_revenue", "CREDIT", gross),
        ];
    }
    for (account, direction, value) in entries {
        let direction = if kind == "reversal" {
            if direction == "DEBIT" {
                "CREDIT"
            } else {
                "DEBIT"
            }
        } else {
            direction
        };
        db::query("INSERT INTO commercial_payment_entries(id,organization_id,journal_id,account,direction,amount_minor) VALUES($1,$2,$3,$4,$5,$6::numeric)").bind(Uuid::new_v4()).bind(org).bind(id).bind(account).bind(direction).bind(value.to_string()).execute(&mut *conn).await?;
    }
    Ok(())
}

pub(super) async fn webhook(
    state: &IdentityState,
    headers: &HeaderMap,
    raw: &[u8],
) -> Result<Value> {
    let p = provider(&state.config)?;
    let modern = headers
        .get("paystack-signature")
        .and_then(|v| v.to_str().ok());
    let legacy = headers
        .get("x-paystack-signature")
        .and_then(|v| v.to_str().ok());
    if !p.webhook_valid(raw, modern, legacy, now()) {
        return Err(unauthorized());
    }
    let payload: Value =
        serde_json::from_slice(raw).map_err(|_| bad("valid webhook JSON required"))?;
    if state.config.environment == "production"
        && payload
            .pointer("/data/reference")
            .and_then(Value::as_str)
            .is_some_and(|r| r.starts_with("azums-staging-"))
    {
        p.forward_staging(raw.to_vec(), modern, legacy)
            .await
            .map_err(|_| unavailable())?;
        return Ok(json!({"received":true}));
    }
    let reference = payload
        .pointer("/data/reference")
        .and_then(Value::as_str)
        .unwrap_or("");
    if p.transport_only
        || (!owns_reference(state, reference).await?
            && !super::subscriptions::owns_event(state, &payload).await?)
    {
        // A shared provider account may emit events for other deployments or
        // products. Authenticate and acknowledge them without copying their
        // customer payloads into this deployment's inbox.
        tracing::info!(
            event = "paystack_authenticated_event_ignored",
            mode = p.mode,
            financial_effects = false
        );
        return Ok(json!({"received":true}));
    }
    let hash = crypto::hash(std::str::from_utf8(raw).map_err(|_| bad("UTF-8 webhook required"))?);
    let id = Uuid::new_v4();
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("paystack-webhook:{id}"),
        raw,
    )
    .map_err(|_| internal())?;
    db::query("INSERT INTO commercial_webhook_inbox(id,payload_sha256,payload_cipher,signature_scheme) VALUES($1,$2,$3,$4) ON CONFLICT(payload_sha256) DO NOTHING").bind(id).bind(hash).bind(cipher).bind(if modern.is_some(){"timestamped"}else{"legacy"}).execute(&state.pool).await?;
    Ok(json!({"received":true}))
}

async fn owns_reference(state: &IdentityState, reference: &str) -> Result<bool> {
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_checkouts WHERE provider_reference=$1 AND environment=$2)").bind(reference).bind(&state.config.environment).fetch_one(&state.pool).await?)
}

pub async fn run_worker(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    if !config.real_service() {
        return Err("real payment worker requires staging or production");
    }
    let state = IdentityState {
        pool: pool.clone(),
        config: Arc::new(config.clone()),
    };
    let instance = Uuid::new_v4();
    loop {
        let (healthy, code) = match Paystack::load(config) {
            Ok(Some(p)) => {
                if tick(&state, &p).await.is_err() {
                    tracing::warn!(event = "commercial_reconciliation_deferred");
                    (false, "provider_deferred")
                } else {
                    (true, "poll_complete")
                }
            }
            Ok(None) => (false, "not_configured"),
            Err(_) => return Err("invalid live billing configuration"),
        };
        if super::worker_health::record(pool, config, "payment-worker", instance, healthy, code)
            .await
            .is_err()
        {
            tracing::warn!(event = "payment_worker_heartbeat_unavailable");
        }
        tokio::select! {_ = azums_platform::shutdown()=>return Ok(()),_ = tokio::time::sleep(std::time::Duration::from_secs(10))=>{}}
    }
}

async fn tick(state: &IdentityState, p: &Paystack) -> Result<()> {
    let rows=db::query("SELECT id,payload_cipher FROM commercial_webhook_inbox WHERE state='pending' AND next_attempt_at<=now() ORDER BY received_at LIMIT 10").fetch_all(&state.pool).await?;
    for row in rows {
        let id: Uuid = row.try_get("id")?;
        let cipher: Vec<u8> = row.try_get("payload_cipher")?;
        let raw = crypto::unseal(
            &state.config.identity_key,
            &format!("paystack-webhook:{id}"),
            &cipher,
        )
        .map_err(|_| internal())?;
        let payload: Value = serde_json::from_slice(&raw).map_err(|_| internal())?;
        let reference = payload
            .pointer("/data/reference")
            .and_then(Value::as_str)
            .unwrap_or("");
        let known:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_checkouts WHERE provider_reference=$1 AND environment=$2)").bind(reference).bind(&state.config.environment).fetch_one(&state.pool).await?;
        let status = if !known && super::subscriptions::owns_event(state, &payload).await? {
            if super::subscriptions::tick(state, p).await.is_ok() {
                "handled"
            } else {
                "pending"
            }
        } else if !known {
            "ignored"
        } else if reconcile(state, p, reference).await.is_ok() {
            "handled"
        } else {
            "pending"
        };
        db::query("UPDATE commercial_webhook_inbox SET state=$2,attempts=attempts+1,next_attempt_at=now()+interval '1 minute' WHERE id=$1").bind(id).bind(status).execute(&state.pool).await?;
    }
    let references:Vec<String>=db::query_scalar("UPDATE commercial_checkouts SET next_verify_at=now()+interval '2 minutes' WHERE id IN (SELECT id FROM commercial_checkouts WHERE environment=$1 AND state NOT IN ('failed','reversed') AND (plan_document::jsonb->>'renewal'='manual' OR EXISTS(SELECT 1 FROM commercial_renewal_consents rc WHERE rc.checkout_id=commercial_checkouts.id)) AND next_verify_at<=now() ORDER BY next_verify_at LIMIT 10 FOR UPDATE SKIP LOCKED) RETURNING provider_reference").bind(&state.config.environment).fetch_all(&state.pool).await?;
    for reference in references {
        if reconcile(state, p, &reference).await.is_err() {
            tracing::warn!(event = "commercial_provider_verification_pending");
        }
    }
    super::subscriptions::tick(state, p).await?;
    Ok(())
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    fn need<T, E>(result: std::result::Result<T, E>) -> T {
        result.unwrap_or_else(|_| panic!("isolated commercial regression failed"))
    }
    #[tokio::test]
    #[ignore = "requires a fresh explicitly named azums_commercial_qa PostgreSQL database"]
    async fn verified_purchase_is_tenant_bound_exact_atomic_and_idempotent() {
        let url = need(std::env::var("AZUMS_TEST_DATABASE_URL"));
        let plan_only = std::env::var("AZUMS_TEST_WALLET_PLAN_ONLY").as_deref() == Ok("true");
        let expected_database = if plan_only {
            let parsed = need(reqwest::Url::parse(&url));
            assert_eq!(parsed.host_str(), Some("127.0.0.1"));
            assert_eq!(parsed.path(), "/azums_wallet_plan_qa");
            "azums_wallet_plan_qa"
        } else {
            "azums_commercial_qa"
        };
        let pool = need(
            db::postgres::PgPoolOptions::new()
                .max_connections(5)
                .connect(&url)
                .await,
        );
        let database: String = need(
            db::query_scalar("SELECT current_database()")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(database, expected_database);
        // Reproduce the actual hosted migration gap: 32-34 already exist before
        // the reserved recurring migration 31 is accepted and deployed.
        let all = azums_platform::migrator();
        let baseline = azums_platform::db::migrate::Migrator {
            migrations: std::borrow::Cow::Owned(
                all.migrations
                    .iter()
                    .filter(|m| m.version != 31 && m.version != 38)
                    .cloned()
                    .collect(),
            ),
            ..azums_platform::db::migrate::Migrator::DEFAULT
        };
        baseline
            .run(&pool)
            .await
            .unwrap_or_else(|error| panic!("isolated test database migration failed: {error}"));
        let before: Vec<(i64, Vec<u8>)> = need(
            db::query_as("SELECT version,checksum FROM _sqlx_migrations ORDER BY version")
                .fetch_all(&pool)
                .await,
        );
        need(all.run(&pool).await);
        let after: Vec<(i64, Vec<u8>)> = need(
            db::query_as(
                "SELECT version,checksum FROM _sqlx_migrations WHERE version NOT IN (31,38) ORDER BY version",
            )
            .fetch_all(&pool)
            .await,
        );
        assert_eq!(
            before, after,
            "filling migration 31 preserves every applied checksum"
        );
        let users: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_users")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(users, 0, "QA database must be fresh");
        let config = Config {
            environment: "production".into(),
            database_url: url,
            sandbox_token: "isolated-unused-token".repeat(3),
            api_bind: ([127, 0, 0, 1], 8080).into(),
            faults_enabled: false,
            identity_key: [7; 32],
            browser_origin: "https://app.getazums.com".into(),
            browser_boundary: need(azums_platform::browser::BrowserBoundary::configure(
                "production",
                "https://app.getazums.com",
                Some("https://app.getazums.com"),
                Some("172.29.45.10"),
            )),
            smtp_delivery: true,
            pilot_emails: vec![],
        };
        let state = IdentityState {
            pool: pool.clone(),
            config: Arc::new(config),
        };
        let (org, buyer, id) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let reference = format!("azums-production-{id}");
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash) VALUES($1,'isolated@example.test','QA','unusable-test-hash')").bind(buyer).execute(&pool).await);
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated commercial QA')")
                .bind(org)
                .execute(&pool)
                .await,
        );
        let plan=json!({"id":"approved_qa","name":"Isolated test price","currency":"NGN","amount_minor":"9007199254740993","interval":"monthly","renewal":"manual","features":["api_keys","team_management"],"provisioned_wallet_limit":11}).to_string();
        let digest = crypto::hash(&plan);
        need(db::query("INSERT INTO commercial_catalogs(version,document,document_sha256) VALUES('isolated_qa','{}',$1)").bind(&digest).execute(&pool).await);
        need(db::query("INSERT INTO commercial_checkouts(id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state) VALUES($1,$2,$3,'production','isolated_qa','approved_qa',$4,$5,9007199254740993,'NGN','isolated@example.test',$6,$7,$7,'initialization_unknown')").bind(id).bind(org).bind(buyer).bind(&plan).bind(&digest).bind(&reference).bind(&digest).execute(&pool).await);
        let response = json!({"status":true,"data":{"domain":"live","id":18446744073709551615u64,"reference":reference,"amount":9007199254740993u64,"currency":"NGN","customer":{"email":"isolated@example.test"},"metadata":{"azums_checkout":id,"organization_id":org,"environment":"production","catalog_version":"isolated_qa","plan_sha256":digest},"fees":100,"status":"success"}});
        let valid = need(super::super::paystack_model::verified_payment(&response));
        let mut bad = valid.clone();
        bad.amount -= 1;
        assert!(
            apply_verified(&state, &reference, bad, &digest)
                .await
                .is_err()
        );
        let mut bad = valid.clone();
        bad.currency = "USD".into();
        assert!(
            apply_verified(&state, &reference, bad, &digest)
                .await
                .is_err()
        );
        let mut bad = valid.clone();
        bad.metadata["organization_id"] = json!(Uuid::new_v4());
        assert!(
            apply_verified(&state, &reference, bad, &digest)
                .await
                .is_err()
        );
        let mut stage = state.clone();
        let mut config = (*stage.config).clone();
        config.environment = "staging".into();
        stage.config = Arc::new(config);
        if std::env::var("AZUMS_TEST_LOCAL_FUNDED_ONLY").as_deref() == Ok("true") {
            Box::pin(super::super::local_financial_system::assert_workflows(
                &stage,
            ))
            .await;
            return;
        }

        assert!(need(owns_reference(&state, &reference).await));
        assert!(!need(owns_reference(&stage, &reference).await));
        assert!(!need(
            owns_reference(&state, "another-product-reference").await
        ));
        assert!(
            apply_verified(&stage, &reference, valid.clone(), &digest)
                .await
                .is_err()
        );
        let (a, b) = tokio::join!(
            apply_verified(&state, &reference, valid.clone(), &digest),
            apply_verified(&state, &reference, valid.clone(), &digest)
        );
        assert!(a.is_ok() && b.is_ok());
        for table in [
            "commercial_payment_receipts",
            "commercial_access_grants",
            "commercial_payment_journals",
        ] {
            let count: i64 = need(
                db::query_scalar(&format!("SELECT count(*) FROM {table}"))
                    .fetch_one(&pool)
                    .await,
            );
            assert_eq!(count, 1);
        }
        let original_id = valid.transaction_id.clone();
        let mut bad = valid.clone();
        bad.transaction_id = "5".into();
        assert!(
            apply_verified(&state, &reference, bad, &digest)
                .await
                .is_err()
        );
        let mut delayed = valid.clone();
        delayed.status = "pending".into();
        need(apply_verified(&state, &reference, delayed, &digest).await);
        let status: String = need(
            db::query_scalar("SELECT state FROM commercial_checkouts WHERE id=$1")
                .bind(id)
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(status, "paid");
        let mut conn = need(pool.acquire().await);
        need(feature(&mut conn, &state.config, org, "api_keys").await);
        assert_eq!(
            need(wallet_plan_limit(&mut conn, &state.config, org).await),
            Some(11)
        );
        assert_eq!(
            need(wallet_plan_limit(&mut conn, &stage.config, org).await),
            None
        );
        drop(conn);
        let mut empty = need(pool.begin().await);
        need(db::query("INSERT INTO commercial_payment_journals(id,organization_id,receipt_id,kind,currency) SELECT $1,organization_id,id,'reversal','NGN' FROM commercial_payment_receipts").bind(Uuid::new_v4()).execute(&mut *empty).await);
        assert!(
            empty.commit().await.is_err(),
            "a header without balanced entries must fail commit"
        );
        let mut reversed = valid.clone();
        reversed.status = "reversed".into();
        need(apply_verified(&state, &reference, reversed.clone(), &digest).await);
        need(apply_verified(&state, &reference, reversed, &digest).await);
        need(apply_verified(&state, &reference, valid, &digest).await); // stale success cannot resurrect reversed access
        let count: i64 = need(
            db::query_scalar("SELECT count(*) FROM commercial_payment_journals")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(count, 2);
        let mut conn = need(pool.acquire().await);
        assert!(
            feature(&mut conn, &state.config, org, "api_keys")
                .await
                .is_err()
        );
        assert_eq!(
            wallet_plan_limit(&mut conn, &state.config, org)
                .await
                .err()
                .map(|err| err.0),
            Some(StatusCode::PAYMENT_REQUIRED)
        );
        drop(conn);
        let fee:String=need(db::query_scalar("SELECT sum(CASE direction WHEN 'DEBIT' THEN amount_minor ELSE -amount_minor END)::text FROM commercial_payment_entries WHERE account='processing_fee_expense'").fetch_one(&pool).await);
        assert_eq!(fee, "100");
        let stored: String = need(
            db::query_scalar("SELECT provider_transaction_id FROM commercial_payment_receipts")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(stored, original_id);
        assert!(
            db::query("UPDATE commercial_payment_receipts SET amount_minor=1")
                .execute(&pool)
                .await
                .is_err()
        );
        assert!(
            db::query("UPDATE commercial_checkouts SET amount_minor=1")
                .execute(&pool)
                .await
                .is_err()
        );
        // Cross-currency and cross-tenant receipt bindings are enforced by SQL.
        assert!(db::query("INSERT INTO commercial_payment_journals(id,organization_id,receipt_id,kind,currency) SELECT $1,organization_id,id,'reversal','USD' FROM commercial_payment_receipts").bind(Uuid::new_v4()).execute(&pool).await.is_err());
        if plan_only {
            super::super::subscriptions::assert_lifecycle_boundaries(&stage, buyer).await;
            pool.close().await;
            return;
        }
        super::super::native_wallets::assert_storage_boundaries(&pool, org, buyer).await;
        super::super::payment_currencies::assert_quote_boundaries(&state, org, buyer).await;
        super::super::subscriptions::assert_lifecycle_boundaries(&stage, buyer).await;
        super::super::workspace_access::assert_identity_boundaries(&stage).await;
        super::super::provider_oneoff::assert_guard_boundaries(&pool, org, buyer).await;
        super::super::manual_wallets::assert_storage_boundaries(&stage).await;
        super::super::workflows::assert_storage_boundaries(&stage).await;
        super::super::native_financial::tests::assert_storage_boundaries(&stage).await;
        Box::pin(super::super::local_financial_system::assert_workflows(
            &stage,
        ))
        .await;
        pool.close().await;
    }
}
