//! Local authenticated PSP protocol fixture. No card processing or real collection.
use super::{billing as b, *};
use db::postgres::PgRow;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
const SCENARIOS: [&str; 7] = [
    "success",
    "declined",
    "commit_then_timeout",
    "absent",
    "callback_lost",
    "pending",
    "crash_after_dispatch",
];
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    expected_revision: i64,
    scenario: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    protocol: String,
    environment: String,
    organization_id: Uuid,
    invoice_id: Uuid,
    attempt_id: Uuid,
    invoice_sha256: String,
    amount_minor: String,
    currency: String,
    scenario: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    protocol: String,
    environment: String,
    organization_id: Uuid,
    invoice_id: Uuid,
    attempt_id: Uuid,
    event_id: Uuid,
    request_sha256: String,
    amount_minor: String,
    currency: String,
    result: String,
    occurred_at_epoch: u64,
    actual_provider_connected: bool,
}
fn key() -> Result<Vec<u8>> {
    let file = std::env::var("AZUMS_BILLING_PSP_KEY_FILE")
        .map_err(|_| denied("fixture PSP verifier not configured"))?;
    let raw = std::fs::read_to_string(file).map_err(|_| internal())?;
    let key = data_encoding::HEXLOWER
        .decode(raw.trim().as_bytes())
        .map_err(|_| internal())?;
    if key.len() != 32 {
        return Err(internal());
    }
    Ok(key)
}
fn mac(at: u64, raw: &[u8]) -> Result<Hmac<Sha256>> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(&key()?).map_err(|_| internal())?;
    m.update(b"azums-fixture-psp-callback-v1\n");
    m.update(at.to_string().as_bytes());
    m.update(b"\n");
    m.update(raw);
    Ok(m)
}
fn signature(at: u64, raw: &[u8]) -> Result<String> {
    Ok(data_encoding::HEXLOWER.encode(&mac(at, raw)?.finalize().into_bytes()))
}
pub(super) async fn collect(
    c: &mut PgConnection,
    _config: &Config,
    a: &signers::Actor<'_>,
    invoice: &PgRow,
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    b::manage(a)?;
    let v: Collection = parse(body)?;
    if !SCENARIOS.contains(&v.scenario.as_str()) {
        return Err(bad("known local PSP scenario required"));
    }
    let id: Uuid = invoice.try_get("id")?;
    let hash = b::key(headers)?;
    let input = crypto::hash(&b::encoded(&json!({"invoice_id":id,"request":v}))?);
    if let Some(r)=db::query("SELECT id,input_sha256 FROM billing_collection_attempts WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&hash).fetch_optional(&mut *c).await?{if r.try_get::<String,_>("input_sha256")?!=input{return Err(conflict("collection key binds a different request"));}return Ok(ok(json!({"attempt_id":r.try_get::<Uuid,_>("id")?,"replayed":true,"actual_provider_payment_verified":false})));}
    if invoice.try_get::<i64, _>("revision")? != v.expected_revision {
        return Err(conflict("invoice changed"));
    }
    let due = b::balance(c, a.org, id).await?;
    if due <= 0 {
        return Err(conflict("invoice has no positive outstanding amount"));
    }
    let active:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM billing_collection_attempts WHERE organization_id=$1 AND invoice_id=$2 AND state IN ('QUEUED','DISPATCHING','UNKNOWN','CONFIRMED_FIXTURE'))").bind(a.org).bind(id).fetch_one(&mut *c).await?;
    if active {
        return Err(conflict(
            "original collection attempt retained; lookup uncertainty instead of collecting again",
        ));
    }
    let attempt = Uuid::new_v4();
    let r = Request {
        protocol: "azums-fixture-billing-collection-v1".into(),
        environment: a.environment.into(),
        organization_id: a.org,
        invoice_id: id,
        attempt_id: attempt,
        invoice_sha256: invoice.try_get("document_sha256")?,
        amount_minor: due.to_string(),
        currency: "USD".into(),
        scenario: v.scenario.clone(),
    };
    let raw = b::encoded(&r)?;
    db::query("INSERT INTO billing_collection_attempts(id,organization_id,invoice_id,idempotency_hash,input_sha256,request_document,request_sha256,scenario,state,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'QUEUED',$9)").bind(attempt).bind(a.org).bind(id).bind(hash).bind(input).bind(&raw).bind(crypto::hash(&raw)).bind(v.scenario).bind(a.user).execute(&mut *c).await?;
    b::event(c,a.org,id,"billing.collection_queued",json!({"attempt_id":attempt,"actor_id":a.user,"request_sha256":crypto::hash(&raw),"actual_collection":false})).await?;
    Ok(created(
        json!({"attempt_id":attempt,"replayed":false,"actual_provider_payment_verified":false}),
    ))
}
pub(super) async fn lookup(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    id: Uuid,
) -> Result<Reply> {
    let row=db::query("SELECT state,invoice_id FROM billing_collection_attempts WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
    let s: String = row.try_get("state")?;
    if s != "UNKNOWN" {
        return Err(conflict(
            "only an uncertain original collection needs lookup",
        ));
    }
    db::query("UPDATE billing_collection_attempts SET lookup_requested=true WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *c).await?;
    b::event(
        c,
        a.org,
        row.try_get("invoice_id")?,
        "billing.collection_lookup",
        json!({"attempt_id":id,"actor_id":a.user,"new_collection_authorized":false}),
    )
    .await?;
    Ok(ok(
        json!({"attempt_id":id,"lookup_requested":true,"new_collection_authorized":false}),
    ))
}
pub(super) async fn callback(
    pool: &PgPool,
    config: &Config,
    headers: &HeaderMap,
    raw: &[u8],
) -> Result<Value> {
    if raw.len() > 16384 {
        return Err(bad("bounded callback required"));
    }
    let at = headers
        .get("x-azums-psp-timestamp")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or_else(unauthorized)?;
    if at.abs_diff(now()) > 300 {
        return Err(unauthorized());
    }
    let sig = headers
        .get("x-azums-psp-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(unauthorized)?;
    let bytes = data_encoding::HEXLOWER
        .decode(sig.as_bytes())
        .map_err(|_| unauthorized())?;
    mac(at, raw)?
        .verify_slice(&bytes)
        .map_err(|_| unauthorized())?;
    let v: Receipt =
        serde_json::from_slice(raw).map_err(|_| bad("strict provider receipt required"))?;
    if v.protocol != "azums-fixture-psp-event-v1"
        || v.environment != config.environment
        || v.actual_provider_connected
        || v.currency != "USD"
        || !matches!(
            v.result.as_str(),
            "succeeded_fixture" | "declined_fixture" | "pending_fixture"
        )
    {
        return Err(bad("exact fixture provider context required"));
    }
    b::money(&v.amount_minor)?;
    let text = std::str::from_utf8(raw).map_err(|_| bad("UTF-8 callback required"))?;
    let digest = crypto::hash(text);
    let _gate = treasury::evaluation_gate(v.organization_id).await;
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(v.organization_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(missing)?;
    if let Some(prior) =
        db::query("SELECT organization_id,document_sha256 FROM billing_provider_events WHERE id=$1")
            .bind(v.event_id)
            .fetch_optional(&mut *tx)
            .await?
    {
        if prior.try_get::<Uuid, _>("organization_id")? != v.organization_id
            || prior.try_get::<String, _>("document_sha256")? != digest
        {
            return Err(conflict("provider event identity conflict"));
        }
        tx.commit().await?;
        return Ok(
            json!({"accepted":true,"replayed":true,"actual_provider_payment_verified":false}),
        );
    }
    let attempt=db::query("SELECT invoice_id,request_document,request_sha256,state,dispatches FROM billing_collection_attempts WHERE organization_id=$1 AND id=$2").bind(v.organization_id).bind(v.attempt_id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let request: Request = serde_json::from_str(&attempt.try_get::<String, _>("request_document")?)
        .map_err(|_| internal())?;
    if attempt.try_get::<Uuid, _>("invoice_id")? != v.invoice_id
        || attempt.try_get::<String, _>("request_sha256")? != v.request_sha256
        || request.amount_minor != v.amount_minor
        || attempt.try_get::<i32, _>("dispatches")? != 1
    {
        return Err(conflict(
            "provider evidence differs from the original invoice collection",
        ));
    }
    let invoice = b::invoice_row(&mut tx, v.organization_id, v.invoice_id).await?;
    if request.invoice_sha256 != invoice.try_get::<String, _>("document_sha256")? {
        return Err(conflict("invoice snapshot conflict"));
    }
    db::query("INSERT INTO billing_provider_events(id,organization_id,attempt_id,invoice_id,document,document_sha256,signature) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(v.event_id).bind(v.organization_id).bind(v.attempt_id).bind(v.invoice_id).bind(text).bind(&digest).bind(sig).execute(&mut *tx).await?;
    let terminal = matches!(
        attempt.try_get::<String, _>("state")?.as_str(),
        "CONFIRMED_FIXTURE" | "DECLINED_FIXTURE"
    );
    if terminal {
        b::event(
            &mut tx,
            v.organization_id,
            v.invoice_id,
            "billing.provider_event_after_terminal",
            json!({"event_id":v.event_id,"result":v.result,"financial_history_rewritten":false}),
        )
        .await?;
    } else if v.result == "succeeded_fixture" {
        let amount = b::money(&v.amount_minor)?;
        if b::balance(&mut tx, v.organization_id, v.invoice_id).await?
            != i128::try_from(amount).map_err(|_| internal())?
        {
            return Err(conflict(
                "invoice outstanding amount changed; retain receipt for review",
            ));
        }
        b::journal(
            &mut tx,
            v.organization_id,
            v.invoice_id,
            "provider_payment",
            v.attempt_id,
            &[
                ("fixture_cash", "DEBIT", amount),
                ("accounts_receivable", "CREDIT", amount),
            ],
        )
        .await?;
        db::query("UPDATE billing_invoices SET state='PAID_FIXTURE',revision=revision+1 WHERE organization_id=$1 AND id=$2").bind(v.organization_id).bind(v.invoice_id).execute(&mut *tx).await?;
        db::query("UPDATE billing_collection_attempts SET state='CONFIRMED_FIXTURE',lookup_requested=false,lease_owner=NULL,lease_until=NULL WHERE organization_id=$1 AND id=$2").bind(v.organization_id).bind(v.attempt_id).execute(&mut *tx).await?;
    } else {
        db::query("UPDATE billing_collection_attempts SET state=$1,lookup_requested=false,lease_owner=NULL,lease_until=NULL WHERE organization_id=$2 AND id=$3").bind(if v.result=="declined_fixture"{"DECLINED_FIXTURE"}else{"UNKNOWN"}).bind(v.organization_id).bind(v.attempt_id).execute(&mut *tx).await?;
    }
    b::event(&mut tx,v.organization_id,v.invoice_id,"billing.authenticated_provider_event",json!({"event_id":v.event_id,"attempt_id":v.attempt_id,"result":v.result,"transport_timestamp":at,"event_sha256":digest,"signature":sig,"actual_provider_payment_verified":false})).await?;
    b::dunning(&mut tx, v.organization_id).await?;
    tx.commit().await?;
    Ok(
        json!({"accepted":true,"replayed":false,"terminal_history_retained":terminal,"actual_provider_payment_verified":false}),
    )
}
async fn deliver(config: &Config, doc: &str) -> Result<bool> {
    let at = now();
    let url = std::env::var("AZUMS_BILLING_CALLBACK_URL")
        .unwrap_or_else(|_| "http://api:8080/v1/billing/provider-callback".into());
    let parsed = reqwest::Url::parse(&url).map_err(|_| internal())?;
    if parsed.scheme() != "http"
        || !matches!(parsed.host_str(), Some("api" | "127.0.0.1" | "localhost"))
        || parsed.path() != "/v1/billing/provider-callback"
        || parsed.query().is_some()
        || parsed.username() != ""
        || parsed.password().is_some()
    {
        return Err(denied("local fixture callback target required"));
    }
    if !matches!(config.environment.as_str(), "local" | "sandbox") {
        return Err(denied("fixture environment required"));
    }
    let response = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(3))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| internal())?
        .post(parsed)
        .header("content-type", "application/json")
        .header("x-azums-psp-timestamp", at.to_string())
        .header("x-azums-psp-signature", signature(at, doc.as_bytes())?)
        .body(doc.to_owned())
        .send()
        .await;
    Ok(response.is_ok_and(|r| r.status().is_success()))
}
pub async fn fixture(
    pool: &PgPool,
    config: &Config,
    raw: Option<&[u8]>,
    lookup: Option<Uuid>,
) -> std::result::Result<Value, &'static str> {
    fixture_inner(pool, config, raw, lookup)
        .await
        .map_err(|_| "fixture PSP operation unavailable")
}
async fn fixture_inner(
    pool: &PgPool,
    config: &Config,
    raw: Option<&[u8]>,
    lookup: Option<Uuid>,
) -> Result<Value> {
    let mut tx = pool.begin().await?;
    let (id, new_request) = if let Some(raw) = raw {
        let v: Request =
            serde_json::from_slice(raw).map_err(|_| bad("strict fixture collection required"))?;
        if v.protocol != "azums-fixture-billing-collection-v1"
            || v.environment != config.environment
            || v.currency != "USD"
            || !SCENARIOS.contains(&v.scenario.as_str())
            || b::money(&v.amount_minor)? == 0
        {
            return Err(bad("fixture collection context mismatch"));
        }
        (v.attempt_id, Some(v))
    } else {
        (lookup.ok_or_else(missing)?, None)
    };
    let row=db::query("SELECT organization_id,request_document,request_sha256,dispatches FROM billing_collection_attempts WHERE id=$1").bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let org: Uuid = row.try_get("organization_id")?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(missing)?;
    let request: Request = serde_json::from_str(&row.try_get::<String, _>("request_document")?)
        .map_err(|_| internal())?;
    if row.try_get::<i32, _>("dispatches")? != 1 {
        return Err(conflict("durable collection dispatch required"));
    }
    if let Some(v) = &new_request
        && b::encoded(v)? != row.try_get::<String, _>("request_document")?
    {
        return Err(conflict("fixture attempt identity/economics immutable"));
    }
    let existing: Option<String> =
        db::query_scalar("SELECT document FROM billing_fixture_receipts WHERE attempt_id=$1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let doc = if let Some(s) = existing {
        s
    } else {
        if new_request.is_none() || request.scenario == "absent" {
            tx.commit().await?;
            return Ok(json!({"known":false,"effect_count":0,"actual_collection":false}));
        }
        let result = match request.scenario.as_str() {
            "declined" => "declined_fixture",
            "pending" => "pending_fixture",
            _ => "succeeded_fixture",
        };
        let receipt = Receipt {
            protocol: "azums-fixture-psp-event-v1".into(),
            environment: config.environment.clone(),
            organization_id: org,
            invoice_id: request.invoice_id,
            attempt_id: id,
            event_id: Uuid::new_v4(),
            request_sha256: row.try_get("request_sha256")?,
            amount_minor: request.amount_minor,
            currency: "USD".into(),
            result: result.into(),
            occurred_at_epoch: now(),
            actual_provider_connected: false,
        };
        let doc = b::encoded(&receipt)?;
        db::query("INSERT INTO billing_fixture_receipts(attempt_id,organization_id,document,document_sha256,signature,effect_count) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(org).bind(&doc).bind(crypto::hash(&doc)).bind(signature(now(),doc.as_bytes())?).bind(i32::from(result=="succeeded_fixture")).execute(&mut *tx).await?;
        doc
    };
    tx.commit().await?;
    if new_request.is_some()
        && matches!(
            request.scenario.as_str(),
            "commit_then_timeout" | "callback_lost"
        )
    {
        if request.scenario == "commit_then_timeout" {
            return Err(Error(
                StatusCode::GATEWAY_TIMEOUT,
                "modeled lost collection acknowledgement",
            ));
        }
        return Ok(json!({"known":true,"callback_delivered":false,"actual_collection":false}));
    }
    let sent = deliver(config, &doc).await?;
    Ok(json!({"known":true,"callback_delivered":sent,"actual_collection":false}))
}
pub async fn tick(
    pool: &PgPool,
    config: &Config,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    tick_inner(pool, config, owner)
        .await
        .map_err(|_| "fixture billing collection unavailable")
}
async fn tick_inner(pool: &PgPool, config: &Config, owner: Uuid) -> Result<()> {
    let next:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM billing_collection_attempts WHERE state='QUEUED' OR (state='UNKNOWN' AND lookup_requested) OR (state='DISPATCHING' AND lease_until<clock_timestamp()) ORDER BY created_at LIMIT 1").fetch_optional(pool).await?;
    let Some((org, id)) = next else {
        return Ok(());
    };
    let _gate = treasury::evaluation_gate(org).await;
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let r=db::query("SELECT *,lease_until<clock_timestamp() AS expired FROM billing_collection_attempts WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    let state: String = r.try_get("state")?;
    if state == "DISPATCHING" && r.try_get::<bool, _>("expired")? {
        db::query("UPDATE billing_collection_attempts SET state='UNKNOWN',lease_owner=NULL,lease_until=NULL WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        b::event(
            &mut tx,
            org,
            r.try_get("invoice_id")?,
            "billing.collection_lease_unknown",
            json!({"attempt_id":id,"new_collection_authorized":false}),
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    let lookup = state == "UNKNOWN" && r.try_get::<bool, _>("lookup_requested")?;
    if state != "QUEUED" && !lookup {
        tx.commit().await?;
        return Ok(());
    }
    if !lookup {
        let authorized:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id JOIN organizations o ON o.id=m.organization_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND m.role IN ('owner','admin','finance') AND u.email_verified AND u.mfa_cipher IS NOT NULL AND o.status='active')").bind(org).bind(r.try_get::<Uuid,_>("created_by")?).fetch_one(&mut *tx).await?;
        if !authorized {
            db::query("UPDATE billing_collection_attempts SET state='BLOCKED_AUTHORITY' WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
            tx.commit().await?;
            return Ok(());
        }
    }
    db::query("UPDATE billing_collection_attempts SET state='DISPATCHING',dispatches=CASE WHEN $1 THEN dispatches ELSE 1 END,lookup_requested=false,lease_owner=$2,lease_until=clock_timestamp()+interval '10 seconds' WHERE organization_id=$3 AND id=$4").bind(lookup).bind(owner).bind(org).bind(id).execute(&mut *tx).await?;
    let raw: String = r.try_get("request_document")?;
    let scenario: String = r.try_get("scenario")?;
    tx.commit().await?;
    drop(_gate);
    if !lookup && scenario == "crash_after_dispatch" && config.faults_enabled {
        std::process::exit(78);
    }
    let url = azums_fixtures::source_url(&std::env::var("AZUMS_LAB_URL").map_err(|_| internal())?)
        .map_err(bad)?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(3))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| internal())?;
    let path = if lookup {
        format!("v1/fixture/billing/{id}")
    } else {
        "v1/fixture/billing".into()
    };
    let endpoint = url.join(&path).map_err(|_| internal())?;
    let req = if lookup {
        client.get(endpoint)
    } else {
        client
            .post(endpoint)
            .header("content-type", "application/json")
            .body(raw)
    };
    let _response = req
        .bearer_auth(azums_fixtures::token().map_err(|_| internal())?)
        .send()
        .await;
    let _gate = treasury::evaluation_gate(org).await;
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    db::query("UPDATE billing_collection_attempts SET state='UNKNOWN',lease_owner=NULL,lease_until=NULL WHERE organization_id=$1 AND id=$2 AND state='DISPATCHING' AND lease_owner=$3").bind(org).bind(id).bind(owner).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
