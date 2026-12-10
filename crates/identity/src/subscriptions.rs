//! Fixed-fee test subscriptions inside the existing identity and commercial ledger.
//! No live transport, variable collection or frontend-confirmed entitlement exists here.
use super::operations::{authenticate_org, require};
use super::paystack_client::{Initialization, Paystack};
use super::paystack_model::{Plan, VerifiedPayment};
use super::subscription_model as model;
use super::*;
use serde::Deserialize;

fn unavailable() -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "subscription provider verification is unavailable",
    )
}
fn decoded(raw: String) -> Result<Value> {
    serde_json::from_str(&raw).map_err(|_| internal())
}
fn key(headers: &HeaderMap) -> Result<String> {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (8..=80).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .map(crypto::hash)
        .ok_or_else(|| bad("original Idempotency-Key required"))
}
fn provider(state: &IdentityState) -> Result<Paystack> {
    let p = Paystack::load(&state.config)
        .map_err(|_| unavailable())?
        .filter(|p| !p.transport_only && p.mode == "test")
        .ok_or_else(unavailable)?;
    if state.config.environment != "staging" {
        return Err(unavailable());
    }
    Ok(p)
}
async fn offer(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let row=db::query("SELECT document,expires_at>now() AS unexpired FROM commercial_subscription_offers WHERE id=$1 AND organization_id=$2 AND environment=$3").bind(id).bind(org).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let mut doc = decoded(row.try_get("document")?)?;
    doc["unexpired"] = json!(row.try_get::<bool, _>("unexpired")?);
    Ok(doc)
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    org: Uuid,
    parts: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    match parts {
        ["billing", "subscription-offers"] if method == Method::GET => match provider(state) {
            Ok(p) if super::paystack_client::purchase_allowed(&state.config, org) => Ok(
                json!({"configured":true,"environment":"staging","catalog_version":p.catalog.version,"plans":p.catalog.plans,"terms_version":model::TERMS,"disclosure":model::DISCLOSURE,"live_collections_enabled":false}),
            ),
            Err(_) | Ok(_) => Ok(
                json!({"configured":false,"environment":state.config.environment,"plans":[],"reason":"Fixed subscription checkout is not connected","live_collections_enabled":false}),
            ),
        },
        ["billing", "subscription-quotes"] if method == Method::POST => {
            create_offer(state, org, headers, body).await
        }
        ["billing", "subscription-quotes", id] if method == Method::GET => {
            offer(state, org, uid(id)?).await
        }
        ["billing", "subscriptions"] if method == Method::GET => status(state, org).await,
        ["billing", "subscriptions", id, "cancel"] if method == Method::POST => {
            cancel(state, org, uid(id)?, headers, body).await
        }
        ["billing", "subscriptions", id, "reconcile"] if method == Method::POST => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Empty {}
            let _: Empty = parse(body)?;
            let id = uid(id)?;
            let p = provider(state)?;
            observe(state, &p, org, id).await?;
            status(state, org).await
        }
        _ => Err(missing()),
    }
}
async fn create_offer(
    state: &IdentityState,
    org: Uuid,
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    if !super::paystack_client::purchase_allowed(&state.config, org) {
        return Err(unavailable());
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        plan_id: String,
        catalog_version: String,
        currency: String,
    }
    let input: Input = parse(body)?;
    let p = provider(state)?;
    let idem = key(headers)?;
    let request = crypto::hash(&format!(
        "{}:{}:{}:{}",
        input.catalog_version, input.plan_id, input.currency, p.catalog_sha256
    ));
    if let Some((id,old))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM commercial_subscription_offers WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&idem).fetch_optional(&state.pool).await?{if old!=request{return Err(conflict("original key identifies another fixed offer"));}return offer(state,org,id).await;}
    if input.catalog_version != p.catalog.version {
        return Err(conflict("catalog changed; review current terms"));
    }
    let plan = p
        .catalog
        .plans
        .iter()
        .find(|v| v.id == input.plan_id && v.currency == input.currency && v.renewal == "automatic")
        .ok_or_else(|| bad("selected fixed subscription is unavailable"))?;
    let code = plan.provider_plan_code.as_deref().ok_or_else(unavailable)?;
    let observed = p.resource("plan", code).await.map_err(|_| unavailable())?;
    let integration = model::plan_identity(&observed, plan)
        .map_err(|_| conflict("provider plan differs from the quoted terms"))?;
    let doc = serde_json::to_string(plan).map_err(|_| internal())?;
    let sha = crypto::hash(&doc);
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 AND status='active' FOR UPDATE")
        .bind(org)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| denied("organization is unavailable"))?;
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    require(&principal, "billing:write", true)?;
    let buyer = session(&mut tx, headers, true, &state.config).await?;
    if let Some((id,old))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM commercial_subscription_offers WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&idem).fetch_optional(&mut *tx).await?{if old!=request{return Err(conflict("original key identifies another fixed offer"));}tx.commit().await?;return offer(state,org,id).await;}
    let id = Uuid::new_v4();
    let epoch: i64 = db::query_scalar("SELECT extract(epoch FROM transaction_timestamp())::bigint")
        .fetch_one(&mut *tx)
        .await?;
    let proposal = super::pricing::catalog().map_err(|_| internal())?;
    let base = plan.id.rsplit_once('_').map(|v| v.0).ok_or_else(internal)?;
    let proposed = proposal
        .plans
        .iter()
        .find(|p| p.id == base)
        .ok_or_else(internal)?;
    let usd = if plan.interval == "monthly" {
        &proposed.monthly_minor
    } else {
        &proposed.annual_minor
    };
    let terms = json!({"terms_version":model::TERMS,"disclosure":model::DISCLOSURE,"catalog_version":p.catalog.version,"plan":plan,"catalog_currency":"USD","catalog_amount_minor":usd,"settlement_reference":p.catalog.settlement_reference,"renewal":"automatic_fixed_fee","variable_collection_authorized":false,"grace_days":7,"preserve_paid_term_on_cancel":true,"environment":"staging"});
    let terms_encoded = serde_json::to_string(&terms).map_err(|_| internal())?;
    let value = json!({"id":id,"environment":"staging","plan":plan,"terms":terms,"terms_sha256":crypto::hash(&terms_encoded),"created_epoch":epoch,"expires_epoch":epoch+600,"unexpired":true,"quote_kind":"fixed_subscription_offer","live_collections_enabled":false});
    db::query("INSERT INTO commercial_subscription_offers(id,organization_id,environment,created_by,idempotency_hash,request_sha256,catalog_version,plan_document,plan_sha256,document,provider_plan_code,provider_integration) VALUES($1,$2,'staging',$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(id).bind(org).bind(buyer.user_id).bind(idem).bind(request).bind(&p.catalog.version).bind(doc).bind(sha).bind(value.to_string()).bind(code).bind(integration as i64).execute(&mut *tx).await?;
    tx.commit().await?;
    offer(state, org, id).await
}

pub(super) async fn initialize(
    state: &IdentityState,
    org: Uuid,
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    if !super::paystack_client::purchase_allowed(&state.config, org) {
        return Err(unavailable());
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        offer_id: Uuid,
        terms_sha256: String,
        accept_fixed_renewal: bool,
        accept_currency: bool,
    }
    let input: Input = parse(body)?;
    if !input.accept_fixed_renewal || !input.accept_currency {
        return Err(bad(
            "explicit fixed renewal and displayed charge currency consent required",
        ));
    }
    let p = provider(state)?;
    let idem = key(headers)?;
    let request = crypto::hash(&format!("{}:{}", input.offer_id, input.terms_sha256));
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 AND status='active' FOR UPDATE")
        .bind(org)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| denied("organization is unavailable"))?;
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    require(&principal, "billing:write", true)?;
    let buyer = session(&mut tx, headers, true, &state.config).await?;
    if let Some((id,old))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM commercial_checkouts WHERE organization_id=$1 AND environment='staging' AND idempotency_hash=$2").bind(org).bind(&idem).fetch_optional(&mut *tx).await?{if old!=request{return Err(conflict("original key identifies another checkout"));}tx.commit().await?;return super::paystack::checkout(state,org,id).await;}
    let row=db::query("SELECT document,plan_document,plan_sha256,created_by,provider_plan_code,provider_integration FROM commercial_subscription_offers WHERE id=$1 AND organization_id=$2 AND environment='staging' AND expires_at>now()").bind(input.offer_id).bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||conflict("fixed offer expired or unavailable; request and confirm a new offer"))?;
    let quoted = decoded(row.try_get("document")?)?;
    if quoted["terms_sha256"].as_str() != Some(&input.terms_sha256)
        || row.try_get::<Uuid, _>("created_by")? != buyer.user_id
    {
        return Err(conflict("review and accept your original fixed offer"));
    }
    let doc: String = row.try_get("plan_document")?;
    let plan: Plan = serde_json::from_str(&doc).map_err(|_| internal())?;
    if !p
        .catalog
        .plans
        .iter()
        .any(|v| serde_json::to_value(v).ok() == serde_json::to_value(&plan).ok())
    {
        return Err(conflict(
            "fixed price configuration changed; request a new offer",
        ));
    }
    let unresolved:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_checkouts WHERE organization_id=$1 AND state IN ('initializing','initialization_unknown','ready','pending')) OR EXISTS(SELECT 1 FROM commercial_access_grants g WHERE organization_id=$1 AND valid_until>now() AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id)) OR EXISTS(SELECT 1 FROM commercial_subscriptions s WHERE organization_id=$1 AND NOT EXISTS(SELECT 1 FROM commercial_subscription_cancellations c WHERE c.subscription_id=s.id AND c.state='confirmed'))").bind(org).fetch_one(&mut *tx).await?;
    if unresolved {
        return Err(conflict(
            "resolve the existing checkout or subscription before purchasing another",
        ));
    }
    // Independently check the provider plan before the durable initialization boundary.
    let provider_plan = p
        .resource(
            "plan",
            row.try_get::<String, _>("provider_plan_code")?.as_str(),
        )
        .await
        .map_err(|_| unavailable())?;
    if model::plan_identity(&provider_plan, &plan).map_err(|_| unavailable())?
        != row.try_get::<i64, _>("provider_integration")? as u64
    {
        return Err(conflict("provider account changed"));
    }
    db::query("INSERT INTO commercial_catalogs(version,document,document_sha256) VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(&p.catalog.version).bind(&p.catalog_document).bind(&p.catalog_sha256).execute(&mut *tx).await?;
    let old: String =
        db::query_scalar("SELECT document_sha256 FROM commercial_catalogs WHERE version=$1")
            .bind(&p.catalog.version)
            .fetch_one(&mut *tx)
            .await?;
    if old != p.catalog_sha256 {
        return Err(conflict("published fixed catalog is immutable"));
    }
    let id = Uuid::new_v4();
    let reference = format!("azums-staging-{id}");
    let sha: String = row.try_get("plan_sha256")?;
    db::query("INSERT INTO commercial_checkouts(id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state) VALUES($1,$2,$3,'staging',$4,$5,$6,$7,$8::numeric,$9,$10,$11,$12,$13,'initializing')").bind(id).bind(org).bind(buyer.user_id).bind(&p.catalog.version).bind(&plan.id).bind(&doc).bind(&sha).bind(&plan.amount_minor).bind(&plan.currency).bind(&buyer.email).bind(&reference).bind(idem).bind(request).execute(&mut *tx).await?;
    let terms = quoted["terms"].to_string();
    db::query("INSERT INTO commercial_renewal_consents(checkout_id,organization_id,offer_id,accepted_by,terms_version,terms_document,terms_sha256) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(id).bind(org).bind(input.offer_id).bind(buyer.user_id).bind(model::TERMS).bind(terms).bind(&input.terms_sha256).execute(&mut *tx).await?;
    tx.commit().await?;
    // The initial payment is deliberately one transaction. Only after independent
    // success verification is a future subscription created from its exact customer
    // and authorization. No ambiguous customer-email webhook can bind a subscription.
    let metadata = json!({"azums_checkout":id,"organization_id":org,"environment":"staging","catalog_version":p.catalog.version,"plan_sha256":sha});
    let (next, cipher) = match p
        .initialize(
            &buyer.email,
            &plan,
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
    db::query("UPDATE commercial_checkouts SET state=$2,authorization_cipher=$3,updated_at=now() WHERE id=$1 AND state='initializing'").bind(id).bind(next).bind(cipher).execute(&state.pool).await?;
    super::paystack::checkout(state, org, id).await
}

pub(super) async fn start(
    state: &IdentityState,
    p: &Paystack,
    reference: &str,
    payment: &VerifiedPayment,
) -> Result<()> {
    if payment.status != "success" {
        return Ok(());
    }
    let row=db::query("SELECT c.id,c.organization_id,c.plan_document,o.provider_integration,to_char(g.valid_until AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS start_at FROM commercial_checkouts c JOIN commercial_renewal_consents t ON t.checkout_id=c.id JOIN commercial_subscription_offers o ON o.id=t.offer_id JOIN commercial_payment_receipts r ON r.checkout_id=c.id JOIN commercial_access_grants g ON g.receipt_id=r.id WHERE c.provider_reference=$1 AND c.environment='staging' AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations v WHERE v.grant_id=g.id)").bind(reference).fetch_optional(&state.pool).await?;
    let Some(row) = row else {
        return Ok(());
    };
    let checkout: Uuid = row.try_get("id")?;
    let org: Uuid = row.try_get("organization_id")?;
    let plan: Plan = serde_json::from_str(&row.try_get::<String, _>("plan_document")?)
        .map_err(|_| internal())?;
    let customer = payment.customer_code.as_ref().ok_or_else(unavailable)?;
    let authorization = payment
        .authorization_code
        .as_ref()
        .ok_or_else(unavailable)?;
    let start: String = row.try_get("start_at")?;
    let code = plan.provider_plan_code.as_deref().ok_or_else(unavailable)?;
    let integration = row.try_get::<i64, _>("provider_integration")?;
    let observed = p.resource("plan", code).await.map_err(|_| unavailable())?;
    if model::plan_identity(&observed, &plan).map_err(|_| unavailable())? != integration as u64 {
        return Err(conflict("fixed plan changed before renewal creation"));
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let inserted=db::query("INSERT INTO commercial_subscription_dispatches(checkout_id,organization_id,customer_code,authorization_sha256,provider_plan_code,provider_integration,start_at,state) SELECT $1,$2,$3,$4,$5,$6,$7::text::timestamptz,'dispatching' WHERE $7::text::timestamptz>now() ON CONFLICT DO NOTHING").bind(checkout).bind(org).bind(customer).bind(crypto::hash(authorization)).bind(code).bind(integration).bind(&start).execute(&mut *tx).await?.rows_affected();
    tx.commit().await?;
    if inserted == 1 {
        let (next, subcode) = match p
            .create_fixed_subscription(customer, authorization, code, &start)
            .await
        {
            Ok(v) => ("dispatching", Some(v)),
            Err(Initialization::Rejected) => ("rejected", None),
            Err(_) => ("unknown", None),
        };
        db::query("UPDATE commercial_subscription_dispatches SET state=$2,provider_subscription_code=$3 WHERE checkout_id=$1 AND state='dispatching'").bind(checkout).bind(next).bind(subcode).execute(&state.pool).await?;
    }
    connect_dispatch(state, p, checkout).await
}

async fn connect_dispatch(state: &IdentityState, p: &Paystack, checkout: Uuid) -> Result<()> {
    let row=db::query("SELECT d.*,c.plan_document FROM commercial_subscription_dispatches d JOIN commercial_checkouts c ON c.id=d.checkout_id WHERE d.checkout_id=$1 AND d.state='dispatching' AND d.provider_subscription_code IS NOT NULL").bind(checkout).fetch_optional(&state.pool).await?;
    let Some(row) = row else {
        return Ok(());
    };
    let code: String = row.try_get("provider_subscription_code")?;
    let org: Uuid = row.try_get("organization_id")?;
    let plan: Plan = serde_json::from_str(&row.try_get::<String, _>("plan_document")?)
        .map_err(|_| internal())?;
    let raw = p
        .resource("subscription", &code)
        .await
        .map_err(|_| unavailable())?;
    let sub = model::subscription(
        &raw,
        &plan,
        row.try_get::<i64, _>("provider_integration")? as u64,
    )
    .map_err(|_| unavailable())?;
    if sub.code != code
        || sub.customer != row.try_get::<String, _>("customer_code")?
        || sub.authorization_hash != row.try_get::<String, _>("authorization_sha256")?
    {
        return Err(conflict(
            "subscription is not the original dispatched customer authorization",
        ));
    }
    let starts_as_consented:bool=db::query_scalar("SELECT $2::text::timestamptz=start_at FROM commercial_subscription_dispatches WHERE checkout_id=$1").bind(checkout).bind(sub.next_payment.as_deref()).fetch_one(&state.pool).await?;
    if !starts_as_consented {
        return Err(conflict(
            "provider renewal start differs from the paid term",
        ));
    }
    let id = Uuid::new_v4();
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("paystack-subscription:{id}"),
        sub.token.as_bytes(),
    )
    .map_err(|_| internal())?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    db::query("INSERT INTO commercial_subscriptions(id,organization_id,checkout_id,provider_subscription_code,customer_code,authorization_sha256,provider_plan_code,provider_integration,cancellation_token_cipher) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(checkout_id) DO NOTHING").bind(id).bind(org).bind(checkout).bind(&code).bind(&sub.customer).bind(&sub.authorization_hash).bind(plan.provider_plan_code).bind(row.try_get::<i64,_>("provider_integration")?).bind(cipher).execute(&mut *tx).await?;
    db::query(
        "UPDATE commercial_subscription_dispatches SET state='connected' WHERE checkout_id=$1",
    )
    .bind(checkout)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn status(state: &IdentityState, org: Uuid) -> Result<Value> {
    let raw:String=db::query_scalar("SELECT COALESCE(jsonb_agg(row_to_json(v)),'[]'::jsonb)::text FROM (SELECT s.id,s.checkout_id,c.plan_document::jsonb AS plan,s.created_at,(SELECT o.provider_status FROM commercial_subscription_observations o WHERE o.subscription_id=s.id ORDER BY observed_at DESC,id DESC LIMIT 1) AS provider_status,(SELECT max(g.valid_until) FROM commercial_access_grants g JOIN commercial_payment_receipts r ON r.id=g.receipt_id WHERE g.organization_id=s.organization_id AND (r.checkout_id=s.checkout_id OR EXISTS(SELECT 1 FROM commercial_subscription_invoices i WHERE i.receipt_id=r.id AND i.subscription_id=s.id)) AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations x WHERE x.grant_id=g.id)) AS paid_until,(SELECT cc.state FROM commercial_subscription_cancellations cc WHERE cc.subscription_id=s.id) AS cancellation_state,(SELECT min(n.grace_until) FROM commercial_billing_notifications n JOIN commercial_subscription_invoices i ON i.id=n.invoice_id WHERE i.subscription_id=s.id AND i.outcome='failed') AS grace_until FROM commercial_subscriptions s JOIN commercial_checkouts c ON c.id=s.checkout_id WHERE s.organization_id=$1 ORDER BY s.created_at DESC LIMIT 20) v").bind(org).fetch_one(&state.pool).await?;
    let invoices:String=db::query_scalar("SELECT COALESCE(jsonb_agg(row_to_json(v)),'[]'::jsonb)::text FROM (SELECT id,subscription_id,provider_invoice_code,period_start,period_end,amount_minor::text,currency,outcome,receipt_id,observed_at FROM commercial_subscription_invoices WHERE organization_id=$1 ORDER BY period_start DESC LIMIT 100) v").bind(org).fetch_one(&state.pool).await?;
    let dispatches:String=db::query_scalar("SELECT COALESCE(jsonb_agg(row_to_json(v)),'[]'::jsonb)::text FROM (SELECT checkout_id,state,dispatch_at FROM commercial_subscription_dispatches WHERE organization_id=$1 ORDER BY dispatch_at DESC LIMIT 20) v").bind(org).fetch_one(&state.pool).await?;
    Ok(
        json!({"environment":state.config.environment,"subscriptions":decoded(raw)?,"invoices":decoded(invoices)?,"dispatches":decoded(dispatches)?,"live_collections_enabled":false,"variable_collection_authorized":false}),
    )
}

async fn cancel(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    let _: Empty = parse(body)?;
    let p = provider(state)?;
    let idem = key(headers)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let principal = authenticate_org(&mut tx, headers, org, &state.config).await?;
    require(&principal, "billing:write", true)?;
    let buyer = session(&mut tx, headers, true, &state.config).await?;
    let row=db::query("SELECT provider_subscription_code,cancellation_token_cipher FROM commercial_subscriptions WHERE id=$1 AND organization_id=$2").bind(id).bind(org).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let inserted=db::query("INSERT INTO commercial_subscription_cancellations(subscription_id,organization_id,requested_by,idempotency_hash,state) VALUES($1,$2,$3,$4,'dispatching') ON CONFLICT DO NOTHING").bind(id).bind(org).bind(buyer.user_id).bind(idem).execute(&mut *tx).await?.rows_affected();
    tx.commit().await?;
    if inserted == 1 {
        let token = crypto::unseal(
            &state.config.identity_key,
            &format!("paystack-subscription:{id}"),
            &row.try_get::<Vec<u8>, _>("cancellation_token_cipher")?,
        )
        .map_err(|_| internal())?;
        let token = String::from_utf8(token).map_err(|_| internal())?;
        let _ = p
            .cancel_fixed_subscription(
                &row.try_get::<String, _>("provider_subscription_code")?,
                &token,
            )
            .await;
        db::query("UPDATE commercial_subscription_cancellations SET state='unknown' WHERE subscription_id=$1 AND state='dispatching'").bind(id).execute(&state.pool).await?;
    }
    // Only an independently fetched stopped-renewal state confirms cancellation.
    observe(state, &p, org, id).await?;
    status(state, org).await
}

async fn observe(state: &IdentityState, p: &Paystack, org: Uuid, id: Uuid) -> Result<()> {
    let row=db::query("SELECT s.*,c.plan_document FROM commercial_subscriptions s JOIN commercial_checkouts c ON c.id=s.checkout_id WHERE s.id=$1 AND s.organization_id=$2").bind(id).bind(org).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let code: String = row.try_get("provider_subscription_code")?;
    let plan: Plan = serde_json::from_str(&row.try_get::<String, _>("plan_document")?)
        .map_err(|_| internal())?;
    let integration = row.try_get::<i64, _>("provider_integration")? as u64;
    let raw = p
        .resource("subscription", &code)
        .await
        .map_err(|_| unavailable())?;
    let sub = model::subscription(&raw, &plan, integration).map_err(|_| unavailable())?;
    if sub.code != code
        || sub.customer != row.try_get::<String, _>("customer_code")?
        || sub.authorization_hash != row.try_get::<String, _>("authorization_sha256")?
    {
        return Err(conflict("immutable subscription authority changed"));
    }
    let sha = crypto::hash(&raw.to_string());
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    db::query("INSERT INTO commercial_subscription_observations(id,organization_id,subscription_id,provider_status,evidence_sha256,next_payment_at) VALUES($1,$2,$3,$4,$5,$6::text::timestamptz)").bind(Uuid::new_v4()).bind(org).bind(id).bind(&sub.status).bind(&sha).bind(sub.next_payment).execute(&mut *tx).await?;
    if matches!(
        sub.status.as_str(),
        "non-renewing" | "cancelled" | "complete" | "completed"
    ) {
        db::query("UPDATE commercial_subscription_cancellations SET state='confirmed',confirmed_at=COALESCE(confirmed_at,now()) WHERE subscription_id=$1").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    for value in sub.invoices {
        if value.get("subscription").and_then(Value::as_u64)
            != raw.get("id").and_then(Value::as_u64)
            || value.get("customer").and_then(Value::as_u64)
                != raw.pointer("/customer/id").and_then(Value::as_u64)
            || value.get("subscription").and_then(Value::as_u64).is_none()
        {
            return Err(conflict(
                "provider invoice belongs to another subscription or customer",
            ));
        }
        apply_invoice(
            state,
            p,
            InvoiceBinding {
                org,
                subscription: id,
                row: &row,
                plan: &plan,
                integration,
            },
            value,
            &sha,
        )
        .await?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct InvoiceBinding<'a> {
    org: Uuid,
    subscription: Uuid,
    row: &'a db::postgres::PgRow,
    plan: &'a Plan,
    integration: u64,
}
async fn apply_invoice(
    state: &IdentityState,
    p: &Paystack,
    context: InvoiceBinding<'_>,
    value: Value,
    subscription_sha: &str,
) -> Result<()> {
    let InvoiceBinding {
        row: binding,
        plan,
        integration,
        ..
    } = context;
    let invoice = model::invoice(&value, plan, integration).map_err(|_| unavailable())?;
    let payment = if let Some(ref transaction) = invoice.transaction_id {
        let transaction = p
            .resource("transaction", transaction)
            .await
            .map_err(|_| unavailable())?;
        let reference = transaction
            .get("reference")
            .and_then(Value::as_str)
            .ok_or_else(unavailable)?;
        let (payment, sha) = p.verify(reference).await.map_err(|_| unavailable())?;
        if payment.transaction_id != *invoice.transaction_id.as_ref().ok_or_else(unavailable)?
            || payment.customer_code.as_deref()
                != Some(&binding.try_get::<String, _>("customer_code")?)
            || payment.amount.to_string() != plan.amount_minor
            || payment.currency != plan.currency
            || payment
                .authorization_code
                .as_ref()
                .map(|v| crypto::hash(v))
                .as_deref()
                != Some(&binding.try_get::<String, _>("authorization_sha256")?)
        {
            return Err(conflict(
                "invoice transaction does not match the original subscription",
            ));
        }
        Some((payment, sha))
    } else {
        None
    };
    let outcome = match payment.as_ref().map(|v| v.0.status.as_str()) {
        Some("reversed") => "reversed",
        Some("success") if invoice.paid => "paid",
        _ if invoice.failed => "failed",
        _ => "pending",
    };
    persist_invoice(state, context, &invoice, outcome, payment, subscription_sha).await
}

async fn persist_invoice(
    state: &IdentityState,
    context: InvoiceBinding<'_>,
    invoice: &model::Invoice,
    outcome: &str,
    payment: Option<(VerifiedPayment, String)>,
    subscription_sha: &str,
) -> Result<()> {
    let InvoiceBinding {
        org,
        subscription,
        row: binding,
        plan,
        ..
    } = context;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    // Periods are provider evidence, checked in PostgreSQL's timestamp/calendar domain.
    let period_ok:bool=db::query_scalar("SELECT $2::text::timestamptz>$1::text::timestamptz AND $1::text::timestamptz<=now()+interval '5 minutes' AND $2::text::timestamptz<=$1::text::timestamptz+CASE $3 WHEN 'monthly' THEN interval '1 month 1 day' ELSE interval '1 year 1 day' END").bind(&invoice.period_start).bind(&invoice.period_end).bind(&plan.interval).fetch_one(&mut *tx).await?;
    if !period_ok {
        return Err(conflict("unverified or future invoice period"));
    }
    let prior=db::query("SELECT id,subscription_id,provider_invoice_id,period_start=$2::text::timestamptz AND period_end=$3::text::timestamptz AS same_period,outcome,receipt_id FROM commercial_subscription_invoices WHERE provider_invoice_code=$1 FOR UPDATE").bind(&invoice.code).bind(&invoice.period_start).bind(&invoice.period_end).fetch_optional(&mut *tx).await?;
    if let Some(ref old) = prior {
        if old.try_get::<Uuid, _>("subscription_id")? != subscription
            || old.try_get::<String, _>("provider_invoice_id")? != invoice.id
            || !old.try_get::<bool, _>("same_period")?
        {
            return Err(conflict("original invoice identity changed"));
        }
        let status: String = old.try_get("outcome")?;
        if status == "reversed" || (status == "paid" && outcome != "reversed") {
            return Ok(());
        }
        if status == "failed" && outcome == "pending" {
            return Ok(());
        }
    }
    let invoice_id = prior
        .as_ref()
        .map(|r| r.try_get::<Uuid, _>("id"))
        .transpose()?
        .unwrap_or_else(Uuid::new_v4);
    let mut receipt = prior
        .as_ref()
        .map(|r| r.try_get::<Option<Uuid>, _>("receipt_id"))
        .transpose()?
        .flatten();
    if matches!(outcome, "paid" | "reversed") {
        let (payment, sha) = payment.as_ref().ok_or_else(unavailable)?;
        let date_valid:bool=db::query_scalar("SELECT $1::text::timestamptz >= $2::text::timestamptz-interval '5 minutes' AND $1::text::timestamptz < $3::text::timestamptz+interval '5 minutes'").bind(payment.paid_at.as_deref()).bind(&invoice.period_start).bind(&invoice.period_end).fetch_one(&mut *tx).await?;
        if !date_valid {
            return Err(conflict(
                "verified transaction date does not belong to the invoice period",
            ));
        }
        if outcome == "reversed" && receipt.is_none() {
            return Err(conflict(
                "reversed invoice has no verified original receipt",
            ));
        }
        if outcome == "paid" && receipt.is_none() {
            let checkout = Uuid::new_v4();
            let reference = &payment.reference;
            let doc = serde_json::to_string(plan).map_err(|_| internal())?;
            let plan_sha = crypto::hash(&doc);
            // A renewal is admitted by the original immutable fixed-fee consent,
            // subscription identity and independently verified provider invoice.
            let source = binding.try_get::<Uuid, _>("checkout_id")?;
            let duplicated:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_payment_receipts WHERE provider_transaction_id=$1 OR provider_reference=$2)").bind(&payment.transaction_id).bind(reference).fetch_one(&mut *tx).await?;
            if duplicated {
                return Err(conflict(
                    "provider payment already belongs to another invoice",
                ));
            }
            db::query("INSERT INTO commercial_checkouts(id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state) SELECT $1,organization_id,buyer_id,environment,catalog_version,plan_id,$2,$3,amount_minor,currency,buyer_email,$4,$5,$5,'paid' FROM commercial_checkouts WHERE id=$6 AND organization_id=$7").bind(checkout).bind(&doc).bind(&plan_sha).bind(reference).bind(crypto::hash(&format!("subscription-invoice:{}",invoice.code))).bind(source).bind(org).execute(&mut *tx).await?;
            let paid_receipt = Uuid::new_v4();
            db::query("INSERT INTO commercial_payment_receipts(id,checkout_id,organization_id,provider_transaction_id,provider_reference,amount_minor,currency,fees_minor,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6::text::numeric,$7,$8::text::numeric,$9)").bind(paid_receipt).bind(checkout).bind(org).bind(&payment.transaction_id).bind(reference).bind(&plan.amount_minor).bind(&plan.currency).bind(payment.fees.map(|v|v.to_string())).bind(sha).execute(&mut *tx).await?;
            db::query("INSERT INTO commercial_access_grants(id,organization_id,receipt_id,plan_document,plan_sha256,valid_from,valid_until) VALUES($1,$2,$3,$4,$5,$6::text::timestamptz,$7::text::timestamptz)").bind(Uuid::new_v4()).bind(org).bind(paid_receipt).bind(&doc).bind(&plan_sha).bind(&invoice.period_start).bind(&invoice.period_end).execute(&mut *tx).await?;
            super::paystack::journal(
                &mut tx,
                org,
                paid_receipt,
                "purchase",
                &plan.currency,
                &plan.amount_minor,
                payment.fees.map(|v| v.to_string()),
            )
            .await?;
            receipt = Some(paid_receipt);
        } else if outcome == "reversed" {
            let original = receipt.ok_or_else(internal)?;
            let transaction:String=db::query_scalar("SELECT provider_transaction_id FROM commercial_payment_receipts WHERE id=$1 AND organization_id=$2").bind(original).bind(org).fetch_one(&mut *tx).await?;
            if transaction != payment.transaction_id {
                return Err(conflict("reversal transaction identity changed"));
            }
            db::query("INSERT INTO commercial_access_revocations(grant_id,reason,evidence_sha256) SELECT id,'provider_payment_reversed',$2 FROM commercial_access_grants WHERE receipt_id=$1 ON CONFLICT DO NOTHING").bind(original).bind(sha).execute(&mut *tx).await?;
            super::paystack::journal(
                &mut tx,
                org,
                original,
                "reversal",
                &plan.currency,
                &plan.amount_minor,
                None,
            )
            .await?;
        }
    }
    db::query("INSERT INTO commercial_subscription_invoices(id,organization_id,subscription_id,provider_invoice_code,provider_invoice_id,period_start,period_end,amount_minor,currency,outcome,receipt_id,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6::text::timestamptz,$7::text::timestamptz,$8::text::numeric,$9,$10,$11,$12) ON CONFLICT(provider_invoice_code) DO UPDATE SET outcome=excluded.outcome,receipt_id=excluded.receipt_id,evidence_sha256=excluded.evidence_sha256,observed_at=now()").bind(invoice_id).bind(org).bind(subscription).bind(&invoice.code).bind(&invoice.id).bind(&invoice.period_start).bind(&invoice.period_end).bind(&plan.amount_minor).bind(&plan.currency).bind(outcome).bind(receipt).bind(crypto::hash(&format!("{subscription_sha}:{}",invoice.code))).execute(&mut *tx).await?;
    if outcome == "failed" {
        let sent: bool = db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM commercial_billing_notifications WHERE invoice_id=$1)",
        )
        .bind(invoice_id)
        .fetch_one(&mut *tx)
        .await?;
        if !sent {
            let recipient: String = db::query_scalar(
                "SELECT buyer_email FROM commercial_checkouts WHERE id=$1 AND organization_id=$2",
            )
            .bind(binding.try_get::<Uuid, _>("checkout_id")?)
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
            let mail_id = super::billing_notice(&mut tx, &state.config, &recipient).await?;
            db::query("INSERT INTO commercial_billing_notifications(invoice_id,organization_id,grace_until,mail_outbox_id) VALUES($1,$2,$3::text::timestamptz+interval '7 days',$4)").bind(invoice_id).bind(org).bind(&invoice.period_start).bind(mail_id).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn tick(state: &IdentityState, p: &Paystack) -> Result<()> {
    if p.transport_only || state.config.environment != "staging" {
        return Ok(());
    }
    let pending:Vec<Uuid>=db::query_scalar("SELECT checkout_id FROM commercial_subscription_dispatches WHERE state='dispatching' AND provider_subscription_code IS NOT NULL ORDER BY dispatch_at LIMIT 20").fetch_all(&state.pool).await?;
    for id in pending {
        if connect_dispatch(state, p, id).await.is_err() {
            tracing::warn!(event = "subscription_binding_verification_pending");
        }
    }
    let ids:Vec<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM commercial_subscriptions s WHERE NOT EXISTS(SELECT 1 FROM commercial_subscription_observations o WHERE o.subscription_id=s.id AND o.observed_at>now()-interval '1 minute') ORDER BY created_at LIMIT 20").fetch_all(&state.pool).await?;
    for (org, id) in ids {
        if observe(state, p, org, id).await.is_err() {
            tracing::warn!(event = "subscription_verification_pending");
        }
    }
    Ok(())
}

pub(super) async fn owns_event(state: &IdentityState, payload: &Value) -> Result<bool> {
    let code = payload
        .pointer("/data/subscription/subscription_code")
        .or_else(|| payload.pointer("/data/subscription_code"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !code.starts_with("SUB_") || !super::paystack_model::identifier(code, 128) {
        return Ok(false);
    }
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_subscriptions s JOIN commercial_checkouts c ON c.id=s.checkout_id WHERE s.provider_subscription_code=$1 AND c.environment=$2)").bind(code).bind(&state.config.environment).fetch_one(&state.pool).await?)
}

pub(super) async fn require_new_chargeable(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
) -> Result<()> {
    let subscribed:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_renewal_consents c JOIN commercial_payment_receipts r ON r.checkout_id=c.checkout_id WHERE c.organization_id=$1)").bind(org).fetch_one(&mut *conn).await?;
    if subscribed {
        super::paystack::feature(conn, config, org, "api_keys").await?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) async fn assert_lifecycle_boundaries(state: &IdentityState, buyer: Uuid) {
    #[track_caller]
    fn need<T, E: std::fmt::Debug>(value: std::result::Result<T, E>) -> T {
        match value {
            Ok(value) => value,
            Err(e) => panic!("isolated recurring lifecycle regression: {e:?}"),
        }
    }
    let pool = &state.pool;
    let org = Uuid::new_v4();
    let other = Uuid::new_v4();
    let original = Uuid::new_v4();
    let quoted = Uuid::new_v4();
    let sub = Uuid::new_v4();
    let sha = crypto::hash("isolated fixed recurring terms");
    for id in [org, other] {
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated recurring QA')")
                .bind(id)
                .execute(pool)
                .await,
        );
    }
    let plan = Plan {
        id: "launch_monthly".into(),
        name: "Isolated fixed fee".into(),
        currency: "NGN".into(),
        amount_minor: "1000".into(),
        interval: "monthly".into(),
        renewal: "automatic".into(),
        provider_plan_code: Some("PLN_isolated".into()),
        provisioned_wallet_limit: Some(7),
        features: vec!["api_keys".into()],
    };
    let doc = need(serde_json::to_string(&plan));
    let plan_sha = crypto::hash(&doc);
    let reference = format!("azums-staging-{original}");
    need(db::query("INSERT INTO commercial_catalogs(version,document,document_sha256) VALUES('recurring_isolated','{}',$1)").bind(&sha).execute(pool).await);
    need(db::query("INSERT INTO commercial_checkouts(id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state,created_at) VALUES($1,$2,$3,'staging','recurring_isolated','launch_monthly',$4,$5,1000,'NGN','isolated@example.test',$6,$7,$7,'ready',now()-interval '1 month 5 seconds')").bind(original).bind(org).bind(buyer).bind(&doc).bind(&plan_sha).bind(&reference).bind(&sha).execute(pool).await);
    let paid_at: String = need(
        db::query_scalar(
            "SELECT to_char(now()-interval '1 month','YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')",
        )
        .fetch_one(pool)
        .await,
    );
    let proof = json!({"status":true,"data":{"id":80001,"reference":reference,"amount":1000,"currency":"NGN","domain":"test","status":"success","paid_at":paid_at,"customer":{"email":"isolated@example.test","customer_code":"CUS_isolated"},"authorization":{"authorization_code":"AUTH_isolated","reusable":true},"metadata":{"azums_checkout":original,"organization_id":org,"environment":"staging","catalog_version":"recurring_isolated","plan_sha256":plan_sha},"fees":5}});
    let payment = need(super::paystack_model::verified_payment_for(&proof, "test"));
    assert!(
        super::paystack::apply_verified(state, &reference, payment.clone(), &sha)
            .await
            .is_err(),
        "payment without accepted renewal consent cannot grant recurring access"
    );
    need(db::query("INSERT INTO commercial_subscription_offers(id,organization_id,environment,created_by,idempotency_hash,request_sha256,catalog_version,plan_document,plan_sha256,document,provider_plan_code,provider_integration,created_at,expires_at) VALUES($1,$2,'staging',$3,$4,$4,'recurring_isolated',$5,$6,'{}','PLN_isolated',123,now()-interval '1 month 5 minutes',now()-interval '1 month')").bind(quoted).bind(org).bind(buyer).bind(&sha).bind(&doc).bind(&plan_sha).execute(pool).await);
    assert!(db::query("INSERT INTO commercial_renewal_consents(checkout_id,organization_id,offer_id,accepted_by,terms_version,terms_document,terms_sha256) VALUES($1,$2,$3,$4,'fixed-renewal-v1','{}',$5)").bind(original).bind(other).bind(quoted).bind(buyer).bind(&sha).execute(pool).await.is_err(),"cross-tenant consent must fail at storage boundary");
    need(db::query("INSERT INTO commercial_renewal_consents(checkout_id,organization_id,offer_id,accepted_by,terms_version,terms_document,terms_sha256,accepted_at) VALUES($1,$2,$3,$4,'fixed-renewal-v1','{}',$5,now()-interval '1 month 1 minute')").bind(original).bind(org).bind(quoted).bind(buyer).bind(&sha).execute(pool).await);
    need(super::paystack::apply_verified(state, &reference, payment.clone(), &sha).await);
    let first_until:String=need(db::query_scalar("SELECT valid_until::text FROM commercial_access_grants g JOIN commercial_payment_receipts r ON r.id=g.receipt_id WHERE r.checkout_id=$1").bind(original).fetch_one(pool).await);
    need(super::paystack::apply_verified(state, &reference, payment, &sha).await);
    let replay_until:String=need(db::query_scalar("SELECT valid_until::text FROM commercial_access_grants g JOIN commercial_payment_receipts r ON r.id=g.receipt_id WHERE r.checkout_id=$1").bind(original).fetch_one(pool).await);
    assert_eq!(
        first_until, replay_until,
        "replay cannot start a fresh paid month"
    );
    let mut conn = need(pool.acquire().await);
    assert!(
        super::paystack::wallet_plan_limit(&mut conn, &state.config, org)
            .await
            .is_err()
    );
    assert_eq!(
        need(super::paystack::wallet_plan_limit(&mut conn, &state.config, other).await),
        None
    );
    drop(conn);
    need(db::query("INSERT INTO commercial_subscription_dispatches(checkout_id,organization_id,customer_code,authorization_sha256,provider_plan_code,provider_integration,start_at,state,provider_subscription_code) VALUES($1,$2,'CUS_isolated',$3,'PLN_isolated',123,now(),'connected','SUB_isolated')").bind(original).bind(org).bind(crypto::hash("AUTH_isolated")).execute(pool).await);
    need(db::query("INSERT INTO commercial_subscriptions(id,organization_id,checkout_id,provider_subscription_code,customer_code,authorization_sha256,provider_plan_code,provider_integration,cancellation_token_cipher) VALUES($1,$2,$3,'SUB_isolated','CUS_isolated',$4,'PLN_isolated',123,$5)").bind(sub).bind(org).bind(original).bind(crypto::hash("AUTH_isolated")).bind(vec![0u8]).execute(pool).await);
    let row = need(
        db::query("SELECT * FROM commercial_subscriptions WHERE id=$1")
            .bind(sub)
            .fetch_one(pool)
            .await,
    );
    let (start,end):(String,String)=need(db::query_as("SELECT to_char(g.valid_until,'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),to_char(g.valid_until+interval '1 month','YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') FROM commercial_access_grants g JOIN commercial_payment_receipts r ON r.id=g.receipt_id WHERE r.checkout_id=$1").bind(original).fetch_one(pool).await);
    let invoice = model::Invoice {
        code: "INV_isolated".into(),
        id: "90001".into(),
        period_start: start.clone(),
        period_end: end,
        transaction_id: None,
        paid: false,
        failed: true,
    };
    need(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123,
            },
            &invoice,
            "failed",
            None,
            &sha,
        )
        .await,
    );
    need(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123,
            },
            &invoice,
            "failed",
            None,
            &sha,
        )
        .await,
    );
    let notices: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM commercial_billing_notifications WHERE organization_id=$1",
        )
        .bind(org)
        .fetch_one(pool)
        .await,
    );
    assert_eq!(
        notices, 1,
        "failure replay must not send duplicate mail or extend grace"
    );
    let mut conn = need(pool.acquire().await);
    need(super::paystack::feature(&mut conn, &state.config, org, "api_keys").await);
    assert_eq!(
        need(super::paystack::wallet_plan_limit(&mut conn, &state.config, org).await),
        Some(7)
    );
    drop(conn);
    need(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123,
            },
            &invoice,
            "pending",
            None,
            &sha,
        )
        .await,
    );
    let failed:String=need(db::query_scalar("SELECT outcome FROM commercial_subscription_invoices WHERE provider_invoice_code='INV_isolated'").fetch_one(pool).await);
    assert_eq!(failed, "failed", "stale pending cannot erase dunning");
    let renewal = json!({"status":true,"data":{"id":80002,"reference":"azums-staging-isolated-renewal","amount":1000,"currency":"NGN","domain":"test","status":"success","paid_at":start,"customer":{"email":"isolated@example.test","customer_code":"CUS_isolated"},"authorization":{"authorization_code":"AUTH_isolated","reusable":true},"metadata":{},"fees":5}});
    let payment = need(super::paystack_model::verified_payment_for(
        &renewal, "test",
    ));
    let (a, b) = tokio::join!(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123
            },
            &invoice,
            "paid",
            Some((payment.clone(), sha.clone())),
            &sha
        ),
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123
            },
            &invoice,
            "paid",
            Some((payment.clone(), sha.clone())),
            &sha
        )
    );
    need(a);
    need(b);
    let receipts: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM commercial_payment_receipts WHERE organization_id=$1",
        )
        .bind(org)
        .fetch_one(pool)
        .await,
    );
    assert_eq!(receipts, 2, "one original plus exactly one renewal receipt");
    let mut conn = need(pool.acquire().await);
    assert_eq!(
        need(super::paystack::wallet_plan_limit(&mut conn, &state.config, org).await),
        Some(7)
    );
    drop(conn);
    let mut reversal = payment.clone();
    reversal.status = "reversed".into();
    need(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123,
            },
            &invoice,
            "reversed",
            Some((reversal.clone(), sha.clone())),
            &sha,
        )
        .await,
    );
    need(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123,
            },
            &invoice,
            "reversed",
            Some((reversal, sha.clone())),
            &sha,
        )
        .await,
    );
    need(
        persist_invoice(
            state,
            InvoiceBinding {
                org,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123,
            },
            &invoice,
            "paid",
            Some((payment, sha.clone())),
            &sha,
        )
        .await,
    );
    let outcome:String=need(db::query_scalar("SELECT outcome FROM commercial_subscription_invoices WHERE provider_invoice_code='INV_isolated'").fetch_one(pool).await);
    assert_eq!(outcome, "reversed");
    let mut conn = need(pool.acquire().await);
    assert!(
        super::paystack::wallet_plan_limit(&mut conn, &state.config, org)
            .await
            .is_err()
    );
    drop(conn);
    for query in [
        "UPDATE commercial_subscriptions SET customer_code='CUS_other'",
        "UPDATE commercial_renewal_consents SET terms_document='changed'",
        "UPDATE commercial_subscription_offers SET document='changed'",
        "UPDATE commercial_subscription_dispatches SET state='dispatching'",
        "UPDATE commercial_subscription_invoices SET period_start=period_start+interval '1 day'",
    ] {
        assert!(
            db::query(query).execute(pool).await.is_err(),
            "recurring identity retention must reject mutation"
        );
    }
    let journals: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM commercial_payment_journals WHERE organization_id=$1",
        )
        .bind(org)
        .fetch_one(pool)
        .await,
    );
    assert_eq!(
        journals, 3,
        "original, renewal and one reversal remain balanced"
    );
    let alien = model::Invoice {
        code: "INV_foreign".into(),
        id: "90002".into(),
        period_start: "2026-01-01T00:00:00Z".into(),
        period_end: "2026-02-01T00:00:00Z".into(),
        transaction_id: None,
        paid: false,
        failed: true,
    };
    assert!(
        persist_invoice(
            state,
            InvoiceBinding {
                org: other,
                subscription: sub,
                row: &row,
                plan: &plan,
                integration: 123
            },
            &alien,
            "failed",
            None,
            &sha
        )
        .await
        .is_err(),
        "cross-tenant invoice binding fails before notification"
    );
    let mut conn = need(pool.acquire().await);
    assert!(
        super::paystack::feature(&mut conn, &state.config, org, "api_keys")
            .await
            .is_err(),
        "a reversed renewal cannot retain grace"
    );
    super::subscription_closure::assert_storage_boundaries(pool, original, quoted, other).await;
}
