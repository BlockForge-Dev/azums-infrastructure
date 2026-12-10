//! Endpoint-scoped HMAC delivery; never an economic retry or signed settlement receipt.
use super::*;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::{assert_backlog, assert_storage};
pub(super) fn hosts() -> Vec<String> {
    std::env::var("AZUMS_WEBHOOK_HOSTS")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    url: String,
}
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let endpoints:Vec<String>=db::query_scalar("SELECT json_build_object('id',e.id,'url',e.url,'active',e.active,'created_at',e.starts_at,'pending',(SELECT count(*) FROM native_webhook_deliveries d WHERE d.endpoint_id=e.id AND d.state IN ('pending','in_flight')),'delivered',(SELECT count(*) FROM native_webhook_deliveries d WHERE d.endpoint_id=e.id AND d.state='delivered'),'needs_review',(SELECT count(*) FROM native_webhook_deliveries d WHERE d.endpoint_id=e.id AND d.state='needs_review'))::text FROM native_webhook_endpoints e WHERE e.organization_id=$1 ORDER BY e.starts_at DESC,e.id DESC LIMIT 50").bind(org).fetch_all(&state.pool).await?;
    let deliveries:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'endpoint_id',endpoint_id,'event_id',event_id,'state',state,'attempts',attempts,'result',last_result,'next_at',next_at,'delivered_at',delivered_at,'history',(SELECT COALESCE(json_agg(json_build_object('ordinal',a.ordinal,'phase',a.phase,'result',a.result,'http_status',a.http_status,'recorded_at',a.recorded_at) ORDER BY a.ordinal,a.phase),'[]'::json) FROM native_webhook_attempts a WHERE a.delivery_id=native_webhook_deliveries.id))::text FROM native_webhook_deliveries WHERE organization_id=$1 ORDER BY next_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":"staging","endpoints":endpoints.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"deliveries":deliveries.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"approved_hosts":hosts(),"delivery_semantics":"at_least_once","real_money_enabled":false}),
    )
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Create = parse(body)?;
    let target = azums_providers::webhook::destination(&input.url, &hosts()).map_err(bad)?;
    let url = target.to_string();
    let id = Uuid::new_v4();
    let secret = super::super::webhooks::generate_secret().map_err(|_| internal())?;
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-webhook:{org}:{id}"),
        secret.as_bytes(),
    )
    .map_err(|_| internal())?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let count: i64 = db::query_scalar(
        "SELECT count(*) FROM native_webhook_endpoints WHERE organization_id=$1 AND active",
    )
    .bind(org)
    .fetch_one(&mut *tx)
    .await?;
    if count >= 5 {
        return Err(bad("endpoint bound reached"));
    }
    db::query("INSERT INTO native_webhook_endpoints(id,organization_id,url,secret_cipher,created_by) VALUES($1,$2,$3,$4,$5)").bind(id).bind(org).bind(&url).bind(cipher).bind(user).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.webhook_registered",
        id,
        request,
        json!({"secret_returned_once":true}),
    )
    .await?;
    tx.commit().await?;
    Ok(json!({"id":id,"url":url,"secret":secret,"secret_returned_once":true}))
}
pub(super) async fn disable(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    user: Uuid,
    request: Uuid,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let changed = db::query(
        "UPDATE native_webhook_endpoints SET active=false WHERE organization_id=$1 AND id=$2",
    )
    .bind(org)
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(missing());
    }
    db::query("UPDATE native_webhook_deliveries SET state='disabled',lease_id=NULL,lease_until=NULL,last_result='endpoint_disabled' WHERE organization_id=$1 AND endpoint_id=$2 AND state IN ('pending','in_flight')").bind(org).bind(id).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.webhook_disabled",
        id,
        request,
        json!({"in_flight_request_cannot_be_recalled":true}),
    )
    .await?;
    tx.commit().await?;
    list(state, org).await
}
struct Claim {
    org: Uuid,
    delivery: Uuid,
    event: Uuid,
    lease: Uuid,
    endpoint: Uuid,
    url: String,
    cipher: Vec<u8>,
    body: String,
    sha: String,
    attempt: i32,
}
pub(super) async fn replay(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    h: &HeaderMap,
    user: Uuid,
    request: Uuid,
) -> Result<Value> {
    let k = key(h)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some(original)=db::query_scalar::<_,Uuid>("SELECT replay_of FROM native_webhook_deliveries WHERE organization_id=$1 AND replay_key=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await?{if original!=id{return Err(conflict("original replay intent differs"))}tx.commit().await?;return list(state,org).await}
    let source=db::query("SELECT d.*,e.active FROM native_webhook_deliveries d JOIN native_webhook_endpoints e ON e.id=d.endpoint_id AND e.organization_id=d.organization_id WHERE d.organization_id=$1 AND d.id=$2 FOR UPDATE OF d").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if !source.try_get::<bool, _>("active")?
        || !matches!(
            source.try_get::<String, _>("state")?.as_str(),
            "needs_review" | "delivered"
        )
    {
        return Err(conflict("review a closed original delivery first"));
    }
    let endpoint: Uuid = source.try_get("endpoint_id")?;
    let event: Uuid = source.try_get("event_id")?;
    let sequence:i32=db::query_scalar("SELECT max(sequence)+1 FROM native_webhook_deliveries WHERE endpoint_id=$1 AND event_id=$2").bind(endpoint).bind(event).fetch_one(&mut *tx).await?;
    if sequence > 5 {
        return Err(conflict("replay bound reached"));
    }
    db::query("INSERT INTO native_webhook_deliveries(id,organization_id,endpoint_id,event_id,body,body_sha256,sequence,replay_of,replay_key) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(Uuid::new_v4()).bind(org).bind(endpoint).bind(event).bind(source.try_get::<String,_>("body")?).bind(source.try_get::<String,_>("body_sha256")?).bind(sequence).bind(id).bind(k).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.webhook_replay_requested",
        id,
        request,
        json!({"original_event_id":event,"sequence":sequence,"financial_operation_repeated":false}),
    )
    .await?;
    tx.commit().await?;
    list(state, org).await
}
async fn claim(state: &IdentityState) -> Result<Option<Claim>> {
    db::query("UPDATE native_webhook_deliveries SET state='needs_review',lease_id=NULL,lease_until=NULL,last_result='attempts_exhausted' WHERE state='in_flight' AND attempts=8 AND lease_until<clock_timestamp()").execute(&state.pool).await?;
    let lease = Uuid::new_v4();
    let r=db::query("WITH due AS(SELECT d.id FROM native_webhook_deliveries d JOIN native_webhook_endpoints e ON e.id=d.endpoint_id AND e.organization_id=d.organization_id WHERE e.active AND d.attempts<8 AND (d.state='pending' OR d.state='in_flight' AND d.lease_until<clock_timestamp()) AND d.next_at<=clock_timestamp() ORDER BY d.next_at,d.id FOR UPDATE OF d SKIP LOCKED LIMIT 1),held AS(UPDATE native_webhook_deliveries d SET state='in_flight',attempts=attempts+1,lease_id=$1,lease_until=clock_timestamp()+interval '90 seconds' FROM due WHERE d.id=due.id RETURNING d.*),logged AS(INSERT INTO native_webhook_attempts(id,organization_id,delivery_id,ordinal,phase,result) SELECT gen_random_uuid(),organization_id,id,attempts,'started','dispatch_reserved' FROM held) SELECT h.*,e.url,e.secret_cipher FROM held h JOIN native_webhook_endpoints e ON e.id=h.endpoint_id AND e.organization_id=h.organization_id").bind(lease).fetch_optional(&state.pool).await?;
    r.map(|r| {
        Ok(Claim {
            org: r.try_get("organization_id")?,
            delivery: r.try_get("id")?,
            event: r.try_get("event_id")?,
            lease,
            endpoint: r.try_get("endpoint_id")?,
            url: r.try_get("url")?,
            cipher: r.try_get("secret_cipher")?,
            body: r.try_get("body")?,
            sha: r.try_get("body_sha256")?,
            attempt: r.try_get("attempts")?,
        })
    })
    .transpose()
}
fn outcome(code: Option<u16>) -> (&'static str, bool, bool) {
    match code {
        Some(200..=299) => ("acknowledged", true, false),
        Some(410) => ("receiver_gone", false, true),
        Some(300..=399) => ("redirect_refused", false, true),
        Some(400..=499) if !matches!(code, Some(408 | 425 | 429)) => {
            ("receiver_rejected", false, true)
        }
        _ => ("not_acknowledged", false, false),
    }
}
async fn finish(state: &IdentityState, c: &Claim, code: Option<u16>) -> Result<()> {
    let (result, success, terminal) = outcome(code);
    let mut tx = state.pool.begin().await?;
    let held:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_webhook_deliveries WHERE id=$1 AND lease_id=$2 AND lease_until>clock_timestamp() AND state='in_flight' FOR UPDATE)").bind(c.delivery).bind(c.lease).fetch_one(&mut *tx).await?;
    if !held {
        return Err(conflict("delivery lease expired"));
    }
    db::query("INSERT INTO native_webhook_attempts(id,organization_id,delivery_id,ordinal,phase,result,http_status) VALUES($1,$2,$3,$4,'completed',$5,$6)").bind(Uuid::new_v4()).bind(c.org).bind(c.delivery).bind(c.attempt).bind(result).bind(code.map(i32::from)).execute(&mut *tx).await?;
    let next = if success {
        "delivered"
    } else if terminal || c.attempt == 8 {
        "needs_review"
    } else {
        "pending"
    };
    db::query("UPDATE native_webhook_deliveries SET state=$3,lease_id=NULL,lease_until=NULL,last_result=$4,delivered_at=CASE WHEN $5 THEN clock_timestamp() ELSE NULL END,next_at=clock_timestamp()+($6*interval '1 second') WHERE id=$1 AND lease_id=$2").bind(c.delivery).bind(c.lease).bind(next).bind(result).bind(success).bind(retry_delay(c.delivery,c.attempt)).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
fn retry_delay(delivery: Uuid, attempt: i32) -> i64 {
    let base = 5i64 * 2i64.pow(attempt.clamp(1, 8) as u32);
    let digest = crypto::hash(&format!("native-webhook-retry:{delivery}:{attempt}"));
    let seed = u32::from_str_radix(&digest[..8], 16).unwrap_or(0);
    base + i64::from(seed) % (base / 4 + 1)
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    if !enabled(&state.config) {
        return Ok(0);
    }
    let Some(c) = claim(state).await? else {
        return Ok(0);
    };
    let active: bool = db::query_scalar(
        "SELECT active FROM native_webhook_endpoints WHERE id=$1 AND organization_id=$2",
    )
    .bind(c.endpoint)
    .bind(c.org)
    .fetch_one(&state.pool)
    .await?;
    if !active {
        return Ok(0);
    }
    if crypto::hash(&c.body) != c.sha {
        return Err(internal());
    }
    let raw = crypto::unseal(
        &state.config.identity_key,
        &format!("native-webhook:{}:{}", c.org, c.endpoint),
        &c.cipher,
    )
    .map_err(|_| internal())?;
    let secret = String::from_utf8(raw).map_err(|_| internal())?;
    let timestamp = now();
    let signature =
        super::super::webhooks::sign(&secret, &c.event.to_string(), timestamp, c.body.as_bytes())
            .map_err(|_| internal())?;
    let code = tokio::time::timeout(
        std::time::Duration::from_secs(12),
        azums_providers::webhook::send(
            &state.config.environment,
            &c.url,
            &hosts(),
            &c.body,
            &c.event.to_string(),
            timestamp,
            &signature,
        ),
    )
    .await
    .ok()
    .and_then(|v| v.ok());
    finish(state, &c, code).await?;
    if code.is_some_and(|v| (200..300).contains(&v)) {
        Ok(1)
    } else {
        Err(Error(StatusCode::SERVICE_UNAVAILABLE, "delivery deferred"))
    }
}
