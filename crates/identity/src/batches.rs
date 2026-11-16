//! Bounded development batches. M18 remains the only child submission path.
use super::batch_model::{self as model, Bucket, Counts};
use super::*;
use db::postgres::PgRow;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Item {
    item_reference: String,
    wallet_id: Uuid,
    asset_id: String,
    asset_version: String,
    recipient_reference: String,
    amount_raw: String,
    max_fee_raw: String,
    scenario: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Create {
    merchant_reference: String,
    items: Vec<Item>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Retry {
    expected_revision: i64,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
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
        .ok_or_else(|| bad("safe Idempotency-Key required"))
}
async fn batch(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT * FROM payout_batches WHERE organization_id=$1 AND id=$2 FOR UPDATE")
        .bind(org)
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(missing)
}
async fn payments(
    conn: &mut PgConnection,
    org: Uuid,
    ids: &[Uuid],
) -> Result<BTreeMap<Uuid, Value>> {
    let rows = db::query(&format!(
        "{} WHERE p.organization_id=$1 AND p.id=ANY($2)",
        payouts::SELECT
    ))
    .bind(org)
    .bind(ids)
    .fetch_all(conn)
    .await?;
    let mut result = BTreeMap::new();
    for r in rows {
        result.insert(r.try_get("id")?, payouts::view(&r)?);
    }
    Ok(result)
}
fn safe(v: Option<&Value>) -> bool {
    match v {
        None => true,
        Some(p) => {
            let Some(state) = p["state"].as_str() else {
                return false;
            };
            let Some(dispatches) = p["dispatch_attempts"]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
            else {
                return false;
            };
            model::safe_reprepare(
                Some(state),
                dispatches,
                !p.get("signed_envelope").is_some_and(Value::is_null),
                p["reservation_held"].as_bool().unwrap_or(true),
            )
        }
    }
}
fn add(v: &mut String, amount: &str) -> Result<()> {
    *v = checkout_model::add(v, amount).map_err(bad)?;
    Ok(())
}
/// A fresh canonical read; projected event snapshots are never used as money truth.
async fn view(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Value> {
    let b = batch(conn, org, id).await?;
    let rows=db::query("SELECT * FROM payout_batch_items WHERE organization_id=$1 AND batch_id=$2 ORDER BY position").bind(org).bind(id).fetch_all(&mut *conn).await?;
    if i32::try_from(rows.len()).map_err(|_| internal())? != b.try_get::<i32, _>("item_count")? {
        return Err(internal());
    }
    let attempts=db::query("SELECT a.* FROM payout_batch_attempts a JOIN payout_batch_items i ON i.organization_id=a.organization_id AND i.id=a.item_id WHERE i.organization_id=$1 AND i.batch_id=$2 ORDER BY i.position,a.attempt_no").bind(org).bind(id).fetch_all(&mut *conn).await?;
    let ids = attempts
        .iter()
        .map(|a| a.try_get::<Uuid, _>("payout_id"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let payments = payments(conn, org, &ids).await?;
    let mut counts = Counts::default();
    let mut items = vec![];
    let mut totals: BTreeMap<(String, String, String), (String, String, String)> = BTreeMap::new();
    let mut fees: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut dispatched = BTreeSet::new();
    let mut logical_units = 0u64;
    let mut dispatch_units = 0u64;
    let mut unknown_fee_attempts = 0u64;
    let dispatch_ids: Vec<Uuid> = db::query_scalar(
        "SELECT payout_id FROM payout_dispatches WHERE organization_id=$1 AND payout_id=ANY($2)",
    )
    .bind(org)
    .bind(&ids)
    .fetch_all(&mut *conn)
    .await?;
    let dispatch_ids: BTreeSet<Uuid> = dispatch_ids.into_iter().collect();
    for a in &attempts {
        let p = payments
            .get(&a.try_get::<Uuid, _>("payout_id")?)
            .ok_or_else(internal)?;
        let has_dispatch = dispatch_ids.contains(&a.try_get::<Uuid, _>("payout_id")?);
        if has_dispatch != (p["dispatch_attempts"] == 1) {
            return Err(internal());
        }
        if has_dispatch {
            dispatch_units += 1;
            dispatched.insert(a.try_get::<Uuid, _>("item_id")?);
            if matches!(
                p["state"].as_str(),
                Some("chain_finalized_fixture" | "failed_confirmed_fixture")
            ) {
                let unit = if p["network_id"] == "solana-mainnet" {
                    "lamports"
                } else {
                    "wei"
                };
                let k = (
                    p["network_id"].as_str().ok_or_else(internal)?.to_owned(),
                    unit.to_owned(),
                );
                let amount = p["evidence"]["fee_raw"].as_str().ok_or_else(internal)?;
                add(fees.entry(k).or_insert_with(|| "0".into()), amount)?;
            } else {
                unknown_fee_attempts += 1;
            }
        }
    }
    for r in rows {
        let item: Uuid = r.try_get("id")?;
        let current: Option<Uuid> = r.try_get("current_payout_id")?;
        let p = current
            .map(|id| payments.get(&id).ok_or_else(internal))
            .transpose()?;
        let bucket = model::bucket(p.and_then(|v| v["state"].as_str())).map_err(bad)?;
        counts.include(bucket);
        let mut history = vec![];
        for a in &attempts {
            if a.try_get::<Uuid, _>("item_id")? == item {
                let pid: Uuid = a.try_get("payout_id")?;
                let value = payments.get(&pid).ok_or_else(internal)?;
                history.push(json!({"payout_id":pid,"attempt_no":a.try_get::<i32,_>("attempt_no")?,"state":value["state"],"revision":value["revision"],"dispatch_attempts":value["dispatch_attempts"]}));
            }
        }
        let tries: i32 = r.try_get("admission_tries")?;
        let mut detail = json!({"id":item,"item_reference":r.try_get::<String,_>("item_reference")?,"position":r.try_get::<i32,_>("position")?,"instruction":serde_json::from_str::<Value>(&r.try_get::<String,_>("instruction")?).map_err(|_|internal())?,"current_payout_id":current,"attempt_no":r.try_get::<i32,_>("attempt_no")?,"admission_tries":tries,"revision":r.try_get::<i64,_>("revision")?,"admission_code":r.try_get::<String,_>("admission_code")?,"outcome":match bucket{Bucket::Successful=>"successful",Bucket::Failed=>"failed",Bucket::Denied=>"denied",Bucket::Unknown=>"unknown",Bucket::Pending=>"pending"},"safe_reprepare":tries<8 && safe(p),"attempts":history,"payout":null});
        if let Some(p) = p {
            logical_units += 1;
            let k = (
                p["network_id"].as_str().ok_or_else(internal)?.to_owned(),
                p["asset_id"].as_str().ok_or_else(internal)?.to_owned(),
                p["asset_version"].as_str().ok_or_else(internal)?.to_owned(),
            );
            let t = totals
                .entry(k)
                .or_insert_with(|| ("0".into(), "0".into(), "0".into()));
            let amount = p["amount_raw"].as_str().ok_or_else(internal)?;
            add(&mut t.0, amount)?;
            if bucket == Bucket::Successful {
                add(&mut t.1, amount)?;
            }
            if bucket == Bucket::Unknown {
                add(&mut t.2, amount)?;
            }
            detail["payout"] = json!({"id":p["id"],"state":p["state"],"revision":p["revision"],"asset_id":p["asset_id"],"asset_version":p["asset_version"],"network_id":p["network_id"],"amount_raw":p["amount_raw"],"amount_decimal":p["amount_decimal"],"symbol":p["symbol"],"dispatch_attempts":p["dispatch_attempts"],"reservation_held":p["reservation_held"],"native_transaction_signed":false,"actual_payout_verified":false});
        }
        items.push(detail);
    }
    let principal:Vec<Value>=totals.into_iter().map(|((network,asset,version),(total,success,unknown))|json!({"network_id":network,"asset_id":asset,"asset_version":version,"admitted_raw":total,"successful_fixture_raw":success,"unknown_fixture_raw":unknown})).collect();
    let fee_groups:Vec<Value>=fees.into_iter().map(|((network,unit),raw)|json!({"network_id":network,"unit":unit,"modeled_terminal_fee_raw":raw})).collect();
    let summary = json!({"state":counts.state(),"counts":counts,"accounting":{"contract_version":"batch-fixture-accounting-v1","logical_instruction_units":logical_units,"submitted_logical_units":dispatched.len(),"dispatch_attempt_units":dispatch_units,"unsettled_fee_attempts":unknown_fee_attempts,"modeled_terminal_fees":fee_groups,"principal_by_asset":principal,"billable_units":0,"actual_network_fees_verified":false,"actual_principal_settled":false,"billing_enabled":false}});
    let fingerprint = crypto::hash(&encode(&json!({"summary":summary,"items":items}))?);
    Ok(
        json!({"id":id,"organization_id":org,"merchant_reference":b.try_get::<String,_>("merchant_reference")?,"environment":b.try_get::<String,_>("environment")?,"revision":b.try_get::<i64,_>("revision")?,"item_count":b.try_get::<i32,_>("item_count")?,"summary":summary,"items":items,"fingerprint":fingerprint,"snapshot_stale":b.try_get::<Option<String>,_>("last_fingerprint")?.as_deref()!=Some(&fingerprint),"summary_source":"canonical_child_payouts_and_retained_attempts","actual_payouts_verified":0,"financial_credits":0,"native_transactions_signed":0,"live_broadcast":false,"fixture_only":true}),
    )
}
async fn snapshot(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Value> {
    let mut value = view(conn, org, id).await?;
    if value["snapshot_stale"] == true {
        let revision = value["revision"].as_i64().ok_or_else(internal)? + 1;
        let fingerprint = value["fingerprint"]
            .as_str()
            .ok_or_else(internal)?
            .to_owned();
        value["revision"] = json!(revision);
        value["snapshot_stale"] = json!(false);
        let raw = encode(&value)?;
        db::query("UPDATE payout_batches SET revision=$1,last_fingerprint=$2 WHERE organization_id=$3 AND id=$4").bind(revision).bind(fingerprint).bind(org).bind(id).execute(&mut *conn).await?;
        db::query("INSERT INTO payout_batch_events(id,organization_id,batch_id,revision,snapshot,snapshot_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(id).bind(revision).bind(&raw).bind(crypto::hash(&raw)).execute(conn).await?;
    }
    Ok(value)
}
async fn original_authority(conn: &mut PgConnection, b: &PgRow) -> Result<bool> {
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_memberships m WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND m.role IN ('owner','admin','developer','operator')) AND ($3::uuid IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.organization_id=$1 AND k.id=$3 AND k.created_by=$2 AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','payouts:read','payouts:write']))").bind(b.try_get::<Uuid,_>("organization_id")?).bind(b.try_get::<Uuid,_>("created_by")?).bind(b.try_get::<Option<Uuid>,_>("actor_key_id")?).fetch_one(conn).await?)
}
async fn admit(
    conn: &mut PgConnection,
    config: &Config,
    a: &signers::Actor<'_>,
    b: &PgRow,
    item: &PgRow,
) -> Result<Value> {
    let batch: Uuid = b.try_get("id")?;
    let id: Uuid = item.try_get("id")?;
    let current: Option<Uuid> = item.try_get("current_payout_id")?;
    if !original_authority(conn, b).await? {
        return Ok(
            json!({"item_id":id,"disposition":"original_authority_denied","payout_id":current}),
        );
    }
    let tries: i32 = item.try_get("admission_tries")?;
    if tries >= 8 {
        return Ok(json!({"item_id":id,"disposition":"retry_limit_reached","payout_id":current}));
    }
    if let Some(pid) = current {
        let p = payments(conn, a.org, &[pid]).await?;
        let p = p.get(&pid).ok_or_else(internal)?;
        if !safe(Some(p)) {
            return Ok(
                json!({"item_id":id,"disposition":if p["state"]=="chain_finalized_fixture"{"successful_not_resubmitted"}else{"retained_outcome_not_replaced"},"payout_id":pid}),
            );
        }
    }
    let input: Item =
        serde_json::from_str(&item.try_get::<String, _>("instruction")?).map_err(|_| internal())?;
    let attempt: i32 = item.try_get::<i32, _>("attempt_no")? + 1;
    let reference = format!(
        "batch_{}_{}_a{attempt}",
        batch.simple(),
        item.try_get::<i32, _>("position")?
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        "idempotency-key",
        HeaderValue::from_str(&reference).map_err(|_| internal())?,
    );
    let request = json!({"merchant_reference":reference,"wallet_id":input.wallet_id,"asset_id":input.asset_id,"asset_version":input.asset_version,"recipient_reference":input.recipient_reference,"amount_raw":input.amount_raw,"max_fee_raw":input.max_fee_raw,"scenario":input.scenario});
    let original = signers::Actor {
        org: a.org,
        user: b.try_get("created_by")?,
        key: b.try_get("actor_key_id")?,
        role: a.role,
        request: b.try_get("request_id")?,
        environment: a.environment,
    };
    db::query("SAVEPOINT batch_child_admit")
        .execute(&mut *conn)
        .await?;
    let result = payouts::route(
        conn,
        config,
        original,
        &Method::POST,
        &["payouts"],
        &headers,
        request,
    )
    .await;
    let (pid, code, disposition) = match result {
        Ok(reply) => {
            let pid = reply.body["payout"]["id"]
                .as_str()
                .ok_or_else(internal)
                .and_then(uid)?;
            (
                Some(pid),
                "admitted",
                if current.is_some() {
                    "reprepared_unsigned_expiry"
                } else {
                    "admitted"
                },
            )
        }
        Err(e) => {
            db::query("ROLLBACK TO SAVEPOINT batch_child_admit")
                .execute(&mut *conn)
                .await?;
            if !e.0.is_client_error() {
                return Err(e);
            }
            (current, e.1, "admission_denied")
        }
    };
    db::query("RELEASE SAVEPOINT batch_child_admit")
        .execute(&mut *conn)
        .await?;
    let new_attempt = if pid != current {
        attempt
    } else {
        item.try_get("attempt_no")?
    };
    db::query("UPDATE payout_batch_items SET current_payout_id=$1,attempt_no=$2,admission_tries=admission_tries+1,revision=revision+1,admission_code=$3 WHERE organization_id=$4 AND id=$5").bind(pid).bind(new_attempt).bind(code).bind(a.org).bind(id).execute(&mut *conn).await?;
    if pid != current {
        db::query("INSERT INTO payout_batch_attempts(organization_id,item_id,payout_id,attempt_no) VALUES($1,$2,$3,$4)").bind(a.org).bind(id).bind(pid).bind(attempt).execute(conn).await?;
    }
    Ok(json!({"item_id":id,"disposition":disposition,"payout_id":pid,"prior_payout_id":current}))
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
        return Err(denied("development batches only"));
    }
    if rest == ["payout-batches", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"fixture_only","maximum_items":50,"maximum_admission_tries":8,"assets":["USDC_SOL","USDT_SOL","USDC_BASE"],"accounting_contract":"batch-fixture-accounting-v1","approval":"Each child requires M18 operator and external customer protocol approval","retry":"Unadmitted items or expired unsigned undispatched attempts only","combined_transaction":false,"billable_units":0,"actual_payouts_verified":0,"live_broadcast":false}),
        ));
    }
    if rest == ["payout-batches"] && method == Method::POST {
        let input: Create = parse(body)?;
        if !azums_signer::wallet::customer_reference(&input.merchant_reference)
            || input.items.is_empty()
            || input.items.len() > 50
        {
            return Err(bad("bounded batch reference and 1-50 items required"));
        }
        let mut references = BTreeSet::new();
        for i in &input.items {
            if !azums_signer::wallet::customer_reference(&i.item_reference)
                || i.item_reference.len() > 40
                || !references.insert(&i.item_reference)
                || !azums_signer::fixture_reference(&i.recipient_reference, "fixture_wallet_")
                || [&i.asset_id, &i.asset_version].iter().any(|v| {
                    v.is_empty()
                        || v.len() > 40
                        || !v
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
                })
                || i.amount_raw.is_empty()
                || i.amount_raw.len() > 90
                || !i.amount_raw.bytes().all(|b| b.is_ascii_digit())
                || i.max_fee_raw.is_empty()
                || i.max_fee_raw.len() > 30
                || !i.max_fee_raw.bytes().all(|b| b.is_ascii_digit())
                || !azums_signer::payout::SCENARIOS.contains(&i.scenario.as_str())
            {
                return Err(bad(
                    "unique bounded item references, fixture recipients and strict public fields required",
                ));
            }
        }
        let idem = key(headers)?;
        let digest = crypto::hash(&encode(&input)?);
        if let Some(prior)=db::query("SELECT id,input_digest FROM payout_batches WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&idem).fetch_optional(&mut *conn).await?{
   if prior.try_get::<String,_>("input_digest")?!=digest{return Err(conflict("batch key binds different immutable items"));}return Ok(ok(json!({"batch":view(conn,a.org,prior.try_get("id")?).await?,"replayed":true})));
  }
        if db::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM payout_batches WHERE organization_id=$1 AND merchant_reference=$2)").bind(a.org).bind(&input.merchant_reference).fetch_one(&mut *conn).await?{return Err(conflict("batch merchant reference retained"));}
        let id = Uuid::new_v4();
        billing_meter::new_parent(conn, a.org, a.environment).await?;
        db::query("INSERT INTO payout_batches(id,organization_id,environment,merchant_reference,idempotency_hash,input_digest,item_count,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)").bind(id).bind(a.org).bind(a.environment).bind(input.merchant_reference).bind(idem).bind(digest).bind(i32::try_from(input.items.len()).map_err(|_|internal())?).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
        let b = batch(conn, a.org, id).await?;
        for (position, input) in input.items.into_iter().enumerate() {
            let item = Uuid::new_v4();
            db::query("INSERT INTO payout_batch_items(id,organization_id,batch_id,position,item_reference,instruction) VALUES($1,$2,$3,$4,$5,$6)").bind(item).bind(a.org).bind(id).bind(i32::try_from(position).map_err(|_|internal())?).bind(&input.item_reference).bind(encode(&input)?).execute(&mut *conn).await?;
            let item = db::query("SELECT * FROM payout_batch_items WHERE id=$1")
                .bind(item)
                .fetch_one(&mut *conn)
                .await?;
            admit(conn, config, &a, &b, &item).await?;
        }
        let value = snapshot(conn, a.org, id).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "batch.fixture_created",
            id,
            a.request,
            json!({"items":value["item_count"],"combined_transaction":false}),
        )
        .await?;
        return Ok(created(json!({"batch":value})));
    }
    if method == Method::GET && rest.len() <= 2 {
        let id = rest.get(1).map(|v| uid(v)).transpose()?;
        let ids:Vec<Uuid>=db::query_scalar("SELECT id FROM payout_batches WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id LIMIT 50").bind(a.org).bind(id).fetch_all(&mut *conn).await?;
        if id.is_some() && ids.is_empty() {
            return Err(missing());
        }
        let mut batches = vec![];
        for id in ids {
            let mut value = view(conn, a.org, id).await?;
            if rest.len() == 1 {
                value.as_object_mut().ok_or_else(internal)?.remove("items");
            }
            batches.push(value);
        }
        return Ok(ok(json!({"batches":batches,"limit":50})));
    }
    if rest.len() < 3 {
        return Err(missing());
    }
    let id = uid(rest[1])?;
    let b = batch(conn, a.org, id).await?;
    if rest[2] == "events" && method == Method::GET {
        let event = rest.get(3).map(|v| uid(v)).transpose()?;
        let rows=db::query("SELECT id,revision,snapshot,snapshot_sha256 FROM payout_batch_events WHERE organization_id=$1 AND batch_id=$2 AND ($3::uuid IS NULL OR id=$3) ORDER BY revision DESC LIMIT 100").bind(a.org).bind(id).bind(event).fetch_all(conn).await?;
        if event.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut events = vec![];
        for r in rows {
            events.push(json!({"id":r.try_get::<Uuid,_>("id")?,"revision":r.try_get::<i64,_>("revision")?,"snapshot":r.try_get::<String,_>("snapshot")?,"snapshot_sha256":r.try_get::<String,_>("snapshot_sha256")?}));
        }
        return Ok(ok(json!({"events":events,"limit":100})));
    }
    if rest[2] == "retry-safe" && method == Method::POST {
        let v: Retry = parse(body)?;
        let idem = key(headers)?;
        let digest = crypto::hash(&encode(&v)?);
        if let Some(r)=db::query("SELECT result,input_digest FROM payout_batch_actions WHERE organization_id=$1 AND batch_id=$2 AND idempotency_hash=$3").bind(a.org).bind(id).bind(&idem).fetch_optional(&mut *conn).await?{
   if r.try_get::<String,_>("input_digest")?!=digest{return Err(conflict("retry key binds different action revision"));}return Ok(ok(json!({"batch":view(conn,a.org,id).await?,"retry_receipt":serde_json::from_str::<Value>(&r.try_get::<String,_>("result")?).map_err(|_|internal())?,"replayed":true})));
  }
        if v.expected_revision != b.try_get::<i64, _>("revision")? {
            return Err(conflict("batch snapshot revision changed"));
        }
        let rows=db::query("SELECT * FROM payout_batch_items WHERE organization_id=$1 AND batch_id=$2 ORDER BY position FOR UPDATE").bind(a.org).bind(id).fetch_all(&mut *conn).await?;
        let mut results = vec![];
        for item in rows {
            results.push(admit(conn, config, &a, &b, &item).await?);
        }
        let receipt = json!({"id":Uuid::new_v4(),"batch_id":id,"items":results,"additional_billable_units":0,"combined_transaction":false});
        db::query("INSERT INTO payout_batch_actions(id,organization_id,batch_id,idempotency_hash,input_digest,result,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8)").bind(receipt["id"].as_str().ok_or_else(internal).and_then(uid)?).bind(a.org).bind(id).bind(idem).bind(digest).bind(encode(&receipt)?).bind(a.user).bind(a.request).execute(&mut *conn).await?;
        let value = snapshot(conn, a.org, id).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "batch.fixture_safe_retry",
            id,
            a.request,
            json!({"action_id":receipt["id"],"additional_billable_units":0}),
        )
        .await?;
        return Ok(ok(
            json!({"batch":value,"retry_receipt":receipt,"replayed":false}),
        ));
    }
    Err(missing())
}
pub async fn tick(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    tick_inner(pool, config)
        .await
        .map_err(|_| "batch_fixture_tick_failed")
}
async fn tick_inner(pool: &PgPool, config: &Config) -> Result<()> {
    let next:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM payout_batches WHERE environment=$1 AND next_due_at<=clock_timestamp() ORDER BY next_due_at LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some((org, id)) = next else { return Ok(()) };
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let due:bool=db::query_scalar("SELECT next_due_at<=clock_timestamp() FROM payout_batches WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if due {
        snapshot(&mut tx, org, id).await?;
        db::query("UPDATE payout_batches SET next_due_at=clock_timestamp()+interval '2 seconds' WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
