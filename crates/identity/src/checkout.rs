//! Local fixture orders: exact attribution, immutable snapshots, no funds effects.
use super::checkout_model::{self as model, Facts};
use super::*;
use db::postgres::PgRow;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    merchant_reference: String,
    collection_id: Uuid,
    amount: String,
    title: String,
    #[serde(default = "ttl")]
    expires_in_seconds: u64,
}
fn ttl() -> u64 {
    3600
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Branding {
    expected_revision: i64,
    display_name: String,
    accent: String,
}
fn text(v: &str, max: usize) -> Result<String> {
    let v = v.trim();
    if v.is_empty() || v.chars().count() > max || v.chars().any(char::is_control) {
        return Err(bad("bounded plain text required"));
    }
    Ok(v.into())
}
fn key(h: &HeaderMap) -> Result<String> {
    h.get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (8..=80).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .map(crypto::hash)
        .ok_or_else(|| bad("safe Idempotency-Key required"))
}
fn version(mut v: Value) -> Value {
    v["api_version"] = json!("v1");
    v
}
async fn brand(conn: &mut PgConnection, org: Uuid) -> Result<Value> {
    let row=db::query("SELECT display_name,accent,revision FROM merchant_checkout_settings WHERE organization_id=$1").bind(org).fetch_optional(&mut *conn).await?;
    Ok(match row {
        Some(r) => {
            json!({"display_name":r.try_get::<String,_>("display_name")?,"accent":r.try_get::<String,_>("accent")?,"revision":r.try_get::<i64,_>("revision")?,"business_identity_verified":false})
        }
        None => {
            json!({"display_name":db::query_scalar::<_,String>("SELECT name FROM organizations WHERE id=$1").bind(org).fetch_one(conn).await?,"accent":"green","revision":0,"business_identity_verified":false})
        }
    })
}
const SELECT: &str = "SELECT p.*,p.summary::text AS summary_json,p.asset_snapshot::text AS asset_json,p.brand_snapshot::text AS brand_json,floor(extract(epoch FROM p.expires_at))::bigint AS expiry_epoch,floor(extract(epoch FROM p.created_at))::bigint AS creation_epoch FROM payment_orders p";
fn view(row: &PgRow, config: &Config, owned: bool) -> Result<Value> {
    let id: Uuid = row.try_get("id")?;
    let org: Uuid = row.try_get("organization_id")?;
    let asset: azums_registry::Asset =
        serde_json::from_str(&row.try_get::<String, _>("asset_json")?).map_err(|_| internal())?;
    let amount: String = row.try_get("amount_raw")?;
    let mut summary: Value =
        serde_json::from_str(&row.try_get::<String, _>("summary_json")?).map_err(|_| internal())?;
    let error: Option<String> = row.try_get("last_error")?;
    if error.is_some() {
        summary["state"] = json!("review_fixture");
        summary["review_required"] = json!(true);
    }
    let mut result = json!({"id":id,"title":row.try_get::<String,_>("title")?,"merchant":serde_json::from_str::<Value>(&row.try_get::<String,_>("brand_json")?).map_err(|_|internal())?,"asset_id":asset.asset_id,"asset_version":asset.asset_version,"symbol":asset.symbol,"network_id":asset.network_id,"token_identifier":asset.token_identifier,"decimals":asset.decimals,"amount_raw":amount,"amount_decimal":azums_registry::to_decimal(&amount,&asset).map_err(bad)?,"expires_at_epoch":row.try_get::<i64,_>("expiry_epoch")?,"server_now_epoch":now(),"state":summary["state"],"summary":summary,"revision":row.try_get::<i64,_>("revision")?,"source_mode":"rpc_shaped_fixture","timing_policy":"first_retained_fixture_movement","receiving_address":null,"payment_qr":null,"wallet_connection_enabled":false,"financial_credit_created":false,"actual_deposit_verified":false,"merchant_invoice_settled":false,"live_payments_enabled":false,"projection_stale":error.is_some()});
    if owned {
        let secret = crypto::unseal(
            &config.identity_key,
            &format!("checkout:{org}:{id}"),
            &row.try_get::<Vec<u8>, _>("public_token_cipher")?,
        )
        .map_err(bad)?;
        let token = std::str::from_utf8(&secret).map_err(|_| internal())?;
        result["organization_id"] = json!(org);
        result["collection_id"] = json!(row.try_get::<Uuid, _>("collection_id")?);
        result["merchant_reference"] = json!(row.try_get::<String, _>("merchant_reference")?);
        result["checkout_path"] = json!(format!("/checkout/{token}"));
        result["last_error"] = json!(error);
    }
    Ok(result)
}
pub(super) async fn public(conn: &mut PgConnection, config: &Config, token: &str) -> Result<Value> {
    if !matches!(config.environment.as_str(), "local" | "sandbox")
        || token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(missing());
    }
    let sql = format!(
        "{SELECT} JOIN organizations o ON o.id=p.organization_id WHERE p.public_token_hash=$1 AND p.environment=$2 AND o.status='active'"
    );
    let row = db::query(&sql)
        .bind(crypto::hash(token))
        .bind(&config.environment)
        .fetch_optional(conn)
        .await?
        .ok_or_else(missing)?;
    Ok(version(json!({"checkout":view(&row,config,false)?})))
}
pub(super) async fn route(
    conn: &mut PgConnection,
    config: &Config,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("checkout fixtures restricted to development"));
    }
    if rest == ["checkout", "capabilities"] && method == Method::GET {
        return Ok(ok(version(
            json!({"mode":"fixture_only","assets":["USDC_SOL","USDT_SOL","USDC_BASE"],"single_exact_asset_per_order":true,"implicit_fiat_conversion":false,"timing_policy":"first_retained_fixture_movement","real_receiving_addresses":false,"wallet_connection_enabled":false,"financial_credits":0,"live_payments_enabled":false,"webhook_event_type":"checkout.updated_fixture","minimum_expiry_seconds":2,"maximum_expiry_seconds":86400,"per_order_movement_limit":1000}),
        )));
    }
    if rest == ["checkout", "settings"] && method == Method::GET {
        return Ok(ok(version(json!({"merchant":brand(conn,a.org).await?}))));
    }
    if rest == ["checkout", "settings"] && method == Method::PATCH {
        let v: Branding = parse(body)?;
        let label = name(&v.display_name)?;
        if !["green", "blue", "purple"].contains(&v.accent.as_str()) {
            return Err(bad("supported accessible accent required"));
        }
        let current = brand(conn, a.org).await?;
        if current["revision"].as_i64() != Some(v.expected_revision) {
            return Err(conflict("merchant profile revision changed"));
        }
        db::query("INSERT INTO merchant_checkout_settings(organization_id,environment,display_name,accent,created_by,updated_by,request_id) VALUES($1,$2,$3,$4,$5,$5,$6) ON CONFLICT(organization_id) DO UPDATE SET display_name=excluded.display_name,accent=excluded.accent,revision=merchant_checkout_settings.revision+1,updated_by=excluded.updated_by,request_id=excluded.request_id,updated_at=now()").bind(a.org).bind(a.environment).bind(label).bind(v.accent).bind(a.user).bind(a.request).execute(&mut *conn).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "checkout.fixture_brand_updated",
            a.org,
            a.request,
            json!({"revision":v.expected_revision+1}),
        )
        .await?;
        return Ok(ok(version(json!({"merchant":brand(conn,a.org).await?}))));
    }
    if rest == ["payment-orders"] && method == Method::POST {
        let input: Create = parse(body)?;
        let reference = text(&input.merchant_reference, 80)?;
        let title = text(&input.title, 120)?;
        if !(2..=86400).contains(&input.expires_in_seconds) {
            return Err(bad("fixture expiry must be 2-86400 seconds"));
        }
        let idem = key(headers)?;
        let registration=db::query("SELECT r.*,d.token_identifier FROM collection_registrations r JOIN fixture_deposit_destinations d ON d.organization_id=r.organization_id AND d.id=r.destination_id WHERE r.organization_id=$1 AND r.id=$2 AND r.environment=$3").bind(a.org).bind(input.collection_id).bind(a.environment).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        let asset = azums_registry::asset(
            &registration.try_get::<String, _>("asset_id")?,
            &registration.try_get::<String, _>("asset_version")?,
        )
        .map_err(bad)?;
        let amount = azums_registry::to_raw(&input.amount, &asset).map_err(bad)?;
        if amount == "0" {
            return Err(bad("positive checkout amount required"));
        }
        let digest=crypto::hash(&json!({"collection_id":input.collection_id,"merchant_reference":reference,"title":title,"amount_raw":amount,"expires_in_seconds":input.expires_in_seconds}).to_string());
        if let Some(prior)=db::query("SELECT id,input_digest FROM payment_orders WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&idem).fetch_optional(&mut *conn).await?{
   if prior.try_get::<String,_>("input_digest")?!=digest{return Err(conflict("checkout key binds different economics"))}let id:Uuid=prior.try_get("id")?;let sql=format!("{SELECT} WHERE p.organization_id=$1 AND p.id=$2");let row=db::query(&sql).bind(a.org).bind(id).fetch_one(conn).await?;return Ok(ok(version(json!({"order":view(&row,config,true)?,"replayed":true}))))
  }
        let account: String = registration.try_get("observed_account")?;
        let network: String = registration.try_get("network_id")?;
        let used:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM payment_orders WHERE organization_id=$1 AND (merchant_reference=$2 OR collection_id=$3 OR network_id=$4 AND observed_account=$5))").bind(a.org).bind(&reference).bind(input.collection_id).bind(&network).bind(&account).fetch_one(&mut *conn).await?;
        if used {
            return Err(conflict(
                "order reference or dedicated collection account already reserved",
            ));
        }
        let history: bool = if network == "solana-mainnet" {
            db::query_scalar("SELECT EXISTS(SELECT 1 FROM solana_fixture_inclusions WHERE organization_id=$1 AND event->>'destination_token_account'=$2)").bind(a.org).bind(&account).fetch_one(&mut *conn).await?
        } else {
            db::query_scalar("SELECT EXISTS(SELECT 1 FROM base_fixture_inclusions WHERE organization_id=$1 AND event->>'recipient'=$2)").bind(a.org).bind(&account).fetch_one(&mut *conn).await?
        };
        if history {
            return Err(conflict(
                "checkout requires a fresh collection account without retained incoming history",
            ));
        }
        let asset_snapshot = serde_json::to_string(&asset).map_err(|_| internal())?;
        let id = Uuid::new_v4();
        let token = crypto::random_token();
        let cipher = crypto::seal(
            &config.identity_key,
            &format!("checkout:{}:{id}", a.org),
            token.as_bytes(),
        )
        .map_err(bad)?;
        let branding = brand(conn, a.org).await?;
        let summary = serde_json::to_string(
            &model::classify(Facts {
                expected: &amount,
                finalized: "0",
                pending: "0",
                late: "0",
                wrong_asset: 0,
                conflicts: 0,
                source_holds: 0,
                expired: false,
            })
            .map_err(bad)?,
        )
        .map_err(|_| internal())?;
        billing_meter::admission(conn, a.org, a.environment, "checkout", id).await?;
        db::query("INSERT INTO payment_orders(id,organization_id,environment,merchant_reference,collection_id,source_kind,stream_id,observed_account,network_id,asset_id,asset_version,token_identifier,amount_raw,title,brand_snapshot,expires_at,timing_policy,public_token_hash,public_token_cipher,idempotency_hash,input_digest,created_by,actor_key_id,request_id,state,summary,asset_snapshot) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15::jsonb,to_timestamp($16::bigint),'first_retained_fixture_movement',$17,$18,$19,$20,$21,$22,$23,'awaiting_payment_fixture',$24::jsonb,$25::jsonb)").bind(id).bind(a.org).bind(a.environment).bind(reference).bind(input.collection_id).bind(registration.try_get::<String,_>("source_kind")?).bind(registration.try_get::<Uuid,_>("stream_id")?).bind(account).bind(network).bind(asset.asset_id).bind(asset.asset_version).bind(asset.token_identifier).bind(amount).bind(title).bind(branding.to_string()).bind(i64::try_from(now()+input.expires_in_seconds).map_err(|_|internal())?).bind(crypto::hash(&token)).bind(cipher).bind(idem).bind(digest).bind(a.user).bind(a.key).bind(a.request).bind(summary).bind(asset_snapshot).execute(&mut *conn).await?;
        audit(conn,Some(a.org),a.user,"checkout.fixture_order_created",id,a.request,json!({"collection_id":input.collection_id,"receiving_address":null,"financial_credit_created":false})).await?;
        let sql = format!("{SELECT} WHERE p.organization_id=$1 AND p.id=$2");
        let row = db::query(&sql).bind(a.org).bind(id).fetch_one(conn).await?;
        return Ok(created(version(json!({"order":view(&row,config,true)?}))));
    }
    if rest[0] == "payment-orders" && method == Method::GET {
        if rest.len() <= 2 {
            let id = rest.get(1).map(|v| uid(v)).transpose()?;
            let sql = format!(
                "{SELECT} WHERE p.organization_id=$1 AND ($2::uuid IS NULL OR p.id=$2) ORDER BY p.created_at DESC,p.id LIMIT 200"
            );
            let rows = db::query(&sql).bind(a.org).bind(id).fetch_all(conn).await?;
            if id.is_some() && rows.is_empty() {
                return Err(missing());
            }
            let mut values = vec![];
            for row in rows {
                values.push(view(&row, config, true)?)
            }
            return Ok(ok(version(json!({"orders":values,"limit":200}))));
        }
        let id = uid(rest[1])?;
        let exists: bool = db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM payment_orders WHERE organization_id=$1 AND id=$2)",
        )
        .bind(a.org)
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
        if !exists {
            return Err(missing());
        }
        if rest == ["payment-orders", rest[1], "allocations"] {
            let rows=db::query("SELECT snapshot::text FROM order_allocations WHERE organization_id=$1 AND order_id=$2 ORDER BY movement_id LIMIT 200").bind(a.org).bind(id).fetch_all(&mut *conn).await?;
            let mut values = vec![];
            for row in rows {
                values.push(
                    serde_json::from_str::<Value>(&row.try_get::<String, _>("snapshot")?)
                        .map_err(|_| internal())?,
                )
            }
            let total: i64 = db::query_scalar(
                "SELECT count(*) FROM order_allocations WHERE organization_id=$1 AND order_id=$2",
            )
            .bind(a.org)
            .bind(id)
            .fetch_one(conn)
            .await?;
            return Ok(ok(version(
                json!({"allocations":values,"limit":200,"total":total,"financial_credit_created":false}),
            )));
        }
        if rest.get(2) == Some(&"events") {
            let event = rest.get(3).map(|v| uid(v)).transpose()?;
            let rows=db::query("SELECT id,revision,state,allocation_snapshot,allocation_snapshot_sha256,payload,payload_sha256 FROM payment_order_events WHERE organization_id=$1 AND order_id=$2 AND ($3::uuid IS NULL OR id=$3) ORDER BY revision DESC LIMIT 200").bind(a.org).bind(id).bind(event).fetch_all(conn).await?;
            if event.is_some() && rows.is_empty() {
                return Err(missing());
            }
            let mut values = vec![];
            for row in rows {
                let mut value = json!({"id":row.try_get::<Uuid,_>("id")?,"revision":row.try_get::<i64,_>("revision")?,"state":row.try_get::<String,_>("state")?,"allocation_snapshot_sha256":row.try_get::<String,_>("allocation_snapshot_sha256")?,"payload":row.try_get::<String,_>("payload")?,"payload_sha256":row.try_get::<String,_>("payload_sha256")?});
                if event.is_some() {
                    value["allocation_snapshot"] =
                        json!(row.try_get::<String, _>("allocation_snapshot")?)
                }
                values.push(value)
            }
            return Ok(ok(version(json!({"events":values,"limit":200}))));
        }
    }
    if rest.len() == 3
        && rest[0] == "payment-orders"
        && rest[2] == "reconcile"
        && method == Method::POST
    {
        if body != json!({}) {
            return Err(bad("empty reconcile request required"));
        }
        let id = uid(rest[1])?;
        let changed = db::query(
            "UPDATE payment_orders SET next_due_at=now() WHERE organization_id=$1 AND id=$2",
        )
        .bind(a.org)
        .bind(id)
        .execute(&mut *conn)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(missing());
        }
        audit(
            conn,
            Some(a.org),
            a.user,
            "checkout.fixture_reconcile_requested",
            id,
            a.request,
            json!({"source":"retained_collection_movements"}),
        )
        .await?;
        return Ok(Reply {
            status: StatusCode::ACCEPTED,
            body: version(json!({"order_id":id,"state":"queued"})),
            cookie: None,
        });
    }
    Err(missing())
}

async fn reconcile(conn: &mut PgConnection, config: &Config, row: &PgRow) -> Result<()> {
    let org: Uuid = row.try_get("organization_id")?;
    let id: Uuid = row.try_get("id")?;
    let collection: Uuid = row.try_get("collection_id")?;
    let stream: Uuid = row.try_get("stream_id")?;
    let account: String = row.try_get("observed_account")?;
    let network: String = row.try_get("network_id")?;
    let asset: String = row.try_get("asset_id")?;
    let asset_version: String = row.try_get("asset_version")?;
    let token: String = row.try_get("token_identifier")?;
    let expected: String = row.try_get("amount_raw")?;
    let control =
        db::query("SELECT paused,last_error FROM collection_controls WHERE organization_id=$1")
            .bind(org)
            .fetch_optional(&mut *conn)
            .await?;
    let source_unavailable = match control {
        Some(c) => {
            c.try_get::<bool, _>("paused")?
                || c.try_get::<Option<String>, _>("last_error")?.is_some()
        }
        None => true,
    };
    let rows=db::query("SELECT m.id,m.state,m.reason,m.data::text,m.source_evidence::text,m.registration_id,m.event_id,m.created_at<=p.expires_at AS on_time,floor(extract(epoch FROM m.created_at))::bigint AS first_epoch,EXISTS(SELECT 1 FROM jsonb_array_elements(m.source_evidence) e WHERE e->>'stream_id'=$3 AND e->>'canonical'='true') AS registered_canonical,EXISTS(SELECT 1 FROM collection_events e WHERE e.organization_id=m.organization_id AND e.id=m.event_id AND e.movement_id=m.id) AS event_matches FROM collection_movements m JOIN payment_orders p ON p.organization_id=m.organization_id AND p.id=$2 WHERE m.organization_id=$1 AND m.network_id=p.network_id AND (m.data->>'observed_account'=p.observed_account OR EXISTS(SELECT 1 FROM order_allocations a WHERE a.organization_id=m.organization_id AND a.order_id=p.id AND a.movement_id=m.id)) ORDER BY m.id LIMIT 1001").bind(org).bind(id).bind(stream.to_string()).fetch_all(&mut *conn).await?;
    if rows.len() > 1000 {
        return Err(bad("fixture_order_movement_limit_exceeded"));
    }
    let (mut finalized, mut pending, mut late) = ("0".to_owned(), "0".to_owned(), "0".to_owned());
    let (mut wrong, mut conflicts, mut holds) = (0, 0, u64::from(source_unavailable));
    let mut snapshots = vec![];
    for m in rows {
        let movement: Uuid = m.try_get("id")?;
        let state: String = m.try_get("state")?;
        let data: Value =
            serde_json::from_str(&m.try_get::<String, _>("data")?).map_err(|_| internal())?;
        let evidence: Value = serde_json::from_str(&m.try_get::<String, _>("source_evidence")?)
            .map_err(|_| internal())?;
        let on_time: bool = m.try_get("on_time")?;
        let registered: Option<Uuid> = m.try_get("registration_id")?;
        let source_event: Option<Uuid> = m.try_get("event_id")?;
        let units = data["amount_raw"].as_str().ok_or_else(internal)?;
        let class = if state == "evidence_conflict" || data["observed_account"] != account {
            conflicts += 1;
            "conflict"
        } else if state == "orphaned_fixture" {
            "orphaned"
        } else if !m.try_get::<bool, _>("registered_canonical")? {
            holds += 1;
            "source_hold"
        } else if data["asset_id"] != asset
            || data["asset_version"] != asset_version
            || !model::same_token(
                &network,
                data["token_identifier"].as_str().unwrap_or_default(),
                &token,
            )
        {
            wrong += 1;
            "wrong_asset"
        } else if registered != Some(collection)
            || !["attributed_fixture", "pending_finality_fixture"].contains(&state.as_str())
        {
            holds += 1;
            "source_hold"
        } else if !on_time {
            late = model::add(&late, units).map_err(bad)?;
            "late"
        } else if state == "attributed_fixture" && m.try_get::<bool, _>("event_matches")? {
            finalized = model::add(&finalized, units).map_err(bad)?;
            "finalized_on_time"
        } else if state == "pending_finality_fixture" {
            pending = model::add(&pending, units).map_err(bad)?;
            "pending_finality"
        } else {
            holds += 1;
            "source_hold"
        };
        let snapshot = json!({"movement_id":movement,"source_event_id":source_event,"classification":class,"on_time":on_time,"first_retained_at_epoch":m.try_get::<i64,_>("first_epoch")?,"source_state":state,"source_reason":m.try_get::<String,_>("reason")?,"transfer":data,"source_evidence":evidence,"financial_credit_created":false});
        db::query("INSERT INTO order_allocations(organization_id,order_id,movement_id,classification,snapshot) VALUES($1,$2,$3,$4,$5::jsonb) ON CONFLICT(organization_id,order_id,movement_id) DO UPDATE SET classification=excluded.classification,snapshot=excluded.snapshot,updated_at=now()").bind(org).bind(id).bind(movement).bind(class).bind(snapshot.to_string()).execute(&mut *conn).await?;
        snapshots.push(snapshot)
    }
    let expired: bool =
        db::query_scalar("SELECT expires_at<=clock_timestamp() FROM payment_orders WHERE id=$1")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    let summary = serde_json::to_value(
        model::classify(Facts {
            expected: &expected,
            finalized: &finalized,
            pending: &pending,
            late: &late,
            wrong_asset: wrong,
            conflicts,
            source_holds: holds,
            expired,
        })
        .map_err(bad)?,
    )
    .map_err(|_| internal())?;
    let snapshot = serde_json::to_string(&snapshots).map_err(|_| internal())?;
    let snapshot_hash = crypto::hash(&snapshot);
    let fingerprint = crypto::hash(&format!("{}:{snapshot_hash}", summary));
    if row
        .try_get::<Option<String>, _>("last_fingerprint")?
        .as_deref()
        == Some(&fingerprint)
    {
        return Ok(());
    }
    let revision = row.try_get::<i64, _>("revision")? + 1;
    let state = summary["state"].as_str().ok_or_else(internal)?;
    let event = Uuid::new_v4();
    let payload=json!({"id":event,"organization_id":org,"environment":config.environment,"type":"checkout.updated_fixture","created_at":now(),"source_mode":"rpc_shaped_fixture","financial_credit_created":false,"chain_signature_verified":false,"data":{"order_id":id,"merchant_reference":row.try_get::<String,_>("merchant_reference")?,"collection_id":collection,"network_id":network,"asset_id":asset,"asset_version":asset_version,"amount_raw":expected,"revision":revision,"summary":summary,"allocation_snapshot_sha256":snapshot_hash,"allocation_count":snapshots.len(),"receiving_address":null,"merchant_invoice_settled":false}}).to_string();
    if payload.len() > 16384 {
        return Err(bad("fixture_order_event_limit_exceeded"));
    }
    db::query("UPDATE payment_orders SET state=$1,summary=$2::jsonb,revision=$3,last_fingerprint=$4,updated_at=now() WHERE organization_id=$5 AND id=$6").bind(state).bind(summary.to_string()).bind(revision).bind(fingerprint).bind(org).bind(id).execute(&mut *conn).await?;
    let payload_hash = crypto::hash(&payload);
    db::query("INSERT INTO payment_order_events(id,organization_id,order_id,revision,state,allocation_snapshot,allocation_snapshot_sha256,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(event).bind(org).bind(id).bind(revision).bind(state).bind(snapshot).bind(snapshot_hash).bind(&payload).bind(&payload_hash).execute(&mut *conn).await?;
    db::query("INSERT INTO fixture_webhook_events(id,organization_id,environment,source_kind,source_id,event_type,payload,payload_sha256) VALUES($1,$2,$3,'payment_order',$1,'checkout.updated_fixture',$4,$5)").bind(event).bind(org).bind(&config.environment).bind(payload).bind(payload_hash).execute(&mut *conn).await?;
    collections::fanout(conn, org, &config.environment).await?;
    audit(conn,Some(org),row.try_get::<Uuid,_>("created_by")?,"checkout.fixture_state_changed",id,row.try_get::<Uuid,_>("request_id")?,json!({"revision":revision,"state":state,"event_id":event,"financial_credit_created":false})).await?;
    Ok(())
}
pub async fn tick(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    tick_inner(pool, config)
        .await
        .map_err(|_| "checkout_fixture_tick_failed")
}
async fn tick_inner(pool: &PgPool, config: &Config) -> Result<()> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM payment_orders WHERE environment=$1 AND next_due_at<=clock_timestamp() ORDER BY next_due_at LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some((org, id)) = candidate else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    let row=db::query("SELECT *,next_due_at<=clock_timestamp() AS due FROM payment_orders WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if !row.try_get::<bool, _>("due")? {
        tx.commit().await?;
        return Ok(());
    }
    let mut error = None;
    if active {
        db::query("SAVEPOINT checkout_sync")
            .execute(&mut *tx)
            .await?;
        if let Err(e) = reconcile(&mut tx, config, &row).await {
            db::query("ROLLBACK TO SAVEPOINT checkout_sync")
                .execute(&mut *tx)
                .await?;
            error = Some(e.1)
        }
    } else {
        error = Some("organization_suspended")
    }
    db::query("UPDATE payment_orders SET last_error=$1,next_due_at=clock_timestamp()+interval '1 second',updated_at=now() WHERE organization_id=$2 AND id=$3").bind(error).bind(org).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
