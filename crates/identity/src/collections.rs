use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    destination_id: Uuid,
    source_kind: String,
    stream_id: Uuid,
    observed_account: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    name: String,
    receiver: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    expected_revision: i64,
    paused: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EndpointControl {
    expected_revision: i64,
    enabled: bool,
    scenario: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replay {
    expected_revision: i64,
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
        .ok_or_else(|| bad("safe Idempotency-Key of 8-80 characters required"))
}
async fn activate(conn: &mut PgConnection, org: Uuid, environment: &str) -> Result<()> {
    db::query("INSERT INTO collection_controls(organization_id,environment) VALUES($1,$2) ON CONFLICT(organization_id) DO UPDATE SET last_fingerprint=NULL,next_due_at=now(),updated_at=now()").bind(org).bind(environment).execute(conn).await?;
    Ok(())
}
fn table(kind: &str) -> Result<(&'static str, &'static str)> {
    match kind {
        "solana_fixture" => Ok(("solana_fixture_streams", "solana-mainnet")),
        "base_fixture" => Ok(("base_fixture_streams", "base-mainnet")),
        _ => Err(bad("supported fixture source kind required")),
    }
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
        return Err(denied("collection fixtures restricted to development"));
    }
    if rest == ["collections", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"source_mode":"rpc_shaped_fixture","assets":["USDC_SOL","USDT_SOL","USDC_BASE"],"event_type":"deposit.finalized_fixture","webhook_signature":"HMAC-SHA256 over id.timestamp.raw_body; v1 base64","receiver":"local_fixture","deposit_verified_events":false,"customer_address_ownership_verified":false,"financial_credits":0,"live_webhook_urls":false,"live_deposits_enabled":false,"source_inclusion_limit":1000}),
        ));
    }
    if rest == ["collections"] && method == Method::POST {
        let mut input: Register = parse(body)?;
        let idem = key(headers)?;
        if input.source_kind == "base_fixture" {
            input.observed_account = input.observed_account.to_ascii_lowercase();
            azums_base::address(&input.observed_account).map_err(bad)?
        } else {
            azums_solana::address(&input.observed_account).map_err(bad)?
        }
        let digest = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
        if let Some(row)=db::query("SELECT id,input_digest FROM collection_registrations WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&idem).fetch_optional(&mut *conn).await?{if row.try_get::<String,_>("input_digest")?!=digest{return Err(conflict("collection key binds different configuration"))}return Ok(ok(json!({"collection_id":row.try_get::<Uuid,_>("id")?,"replayed":true,"customer_address_ownership_verified":false,"live_deposits_enabled":false}))) }
        let (source, network) = table(&input.source_kind)?;
        let sql = format!(
            "SELECT watch_accounts::text FROM {source} WHERE organization_id=$1 AND id=$2 AND environment=$3"
        );
        let watch: Option<String> = db::query_scalar(&sql)
            .bind(a.org)
            .bind(input.stream_id)
            .bind(a.environment)
            .fetch_optional(&mut *conn)
            .await?;
        let watch: Vec<String> =
            serde_json::from_str(&watch.ok_or_else(missing)?).map_err(|_| internal())?;
        if !watch.contains(&input.observed_account) {
            return Err(bad(
                "collection account must be an existing stream watch filter",
            ));
        }
        let d=db::query("SELECT d.customer_reference,d.network_id,d.asset_id,d.asset_version FROM fixture_deposit_destinations d JOIN customer_wallets w ON w.organization_id=d.organization_id AND w.id=d.wallet_id JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE d.organization_id=$1 AND d.id=$2 AND d.environment=$3 AND w.state='provisioned_fixture' AND b.status='connected' AND b.revision=w.binding_revision").bind(a.org).bind(input.destination_id).bind(a.environment).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        if d.try_get::<String, _>("network_id")? != network {
            return Err(bad("destination asset network and source must match"));
        }
        let collision:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM collection_registrations WHERE organization_id=$1 AND (destination_id=$2 OR (network_id=$3 AND asset_id=$4 AND observed_account=$5)))").bind(a.org).bind(input.destination_id).bind(network).bind(d.try_get::<String,_>("asset_id")?).bind(&input.observed_account).fetch_one(&mut *conn).await?;
        if collision {
            return Err(conflict(
                "fixture destination/account already assigned; customer mapping cannot be reused",
            ));
        }
        let id = Uuid::new_v4();
        db::query("INSERT INTO collection_registrations(id,organization_id,environment,destination_id,source_kind,stream_id,observed_account,network_id,asset_id,asset_version,customer_reference,idempotency_hash,input_digest,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)").bind(id).bind(a.org).bind(a.environment).bind(input.destination_id).bind(input.source_kind).bind(input.stream_id).bind(input.observed_account).bind(network).bind(d.try_get::<String,_>("asset_id")?).bind(d.try_get::<String,_>("asset_version")?).bind(d.try_get::<String,_>("customer_reference")?).bind(idem).bind(digest).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
        activate(conn, a.org, a.environment).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "collection.fixture_registered",
            id,
            a.request,
            json!({"ownership_verified":false}),
        )
        .await?;
        return Ok(created(
            json!({"collection_id":id,"customer_address_ownership_verified":false,"live_deposits_enabled":false}),
        ));
    }
    if rest == ["collections"] && method == Method::GET {
        let rows=db::query("SELECT id,destination_id,source_kind,stream_id,observed_account,network_id,asset_id,asset_version,customer_reference FROM collection_registrations WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 200").bind(a.org).fetch_all(conn).await?;
        let mut values = vec![];
        for r in rows {
            values.push(json!({"id":r.try_get::<Uuid,_>("id")?,"destination_id":r.try_get::<Uuid,_>("destination_id")?,"source_kind":r.try_get::<String,_>("source_kind")?,"stream_id":r.try_get::<Uuid,_>("stream_id")?,"observed_account":r.try_get::<String,_>("observed_account")?,"network_id":r.try_get::<String,_>("network_id")?,"asset_id":r.try_get::<String,_>("asset_id")?,"asset_version":r.try_get::<String,_>("asset_version")?,"customer_reference":r.try_get::<String,_>("customer_reference")?,"ownership_verified":false,"financial_credit_created":false}));
        }
        return Ok(ok(
            json!({"collections":values,"limit":200,"source_mode":"rpc_shaped_fixture"}),
        ));
    }
    if rest == ["collections", "control"] && method == Method::GET {
        let row=db::query("SELECT paused,revision,last_error,last_fingerprint FROM collection_controls WHERE organization_id=$1").bind(a.org).fetch_optional(conn).await?;
        return Ok(ok(match row {
            Some(r) => {
                json!({"active":true,"paused":r.try_get::<bool,_>("paused")?,"revision":r.try_get::<i64,_>("revision")?,"last_error":r.try_get::<Option<String>,_>("last_error")?,"fingerprint":r.try_get::<Option<String>,_>("last_fingerprint")?})
            }
            None => {
                json!({"active":false,"paused":false,"revision":0,"last_error":null,"fingerprint":null})
            }
        }));
    }
    if rest == ["collections", "control"] && method == Method::POST {
        let v: Control = parse(body)?;
        activate(conn, a.org, a.environment).await?;
        let changed=db::query("UPDATE collection_controls SET paused=$1,revision=revision+1,next_due_at=now(),updated_at=now() WHERE organization_id=$2 AND revision=$3").bind(v.paused).bind(a.org).bind(v.expected_revision).execute(&mut *conn).await?;
        if changed.rows_affected() != 1 {
            return Err(conflict("collection control revision changed"));
        }
        audit(
            conn,
            Some(a.org),
            a.user,
            "collection.fixture_control",
            a.org,
            a.request,
            json!({"paused":v.paused}),
        )
        .await?;
        return Ok(ok(
            json!({"paused":v.paused,"revision":v.expected_revision+1}),
        ));
    }
    if rest == ["collections", "reconcile"] && method == Method::POST {
        if body != json!({}) {
            return Err(bad("empty reconcile request required"));
        }
        activate(conn, a.org, a.environment).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "collection.fixture_reconcile_requested",
            a.org,
            a.request,
            json!({"source":"retained_indexer_history"}),
        )
        .await?;
        return Ok(Reply {
            status: StatusCode::ACCEPTED,
            body: json!({"state":"queued","source_mode":"rpc_shaped_fixture"}),
            cookie: None,
        });
    }
    if (rest == ["collections", "movements"] || rest == ["collections", "unmatched"])
        && method == Method::GET
    {
        let rows=db::query("SELECT id,network_id,event_key,state,reason,data::text,source_evidence::text,registration_id,event_id FROM collection_movements WHERE organization_id=$1 AND (NOT $2 OR state<>'attributed_fixture') ORDER BY updated_at DESC,id LIMIT 200").bind(a.org).bind(rest[1]=="unmatched").fetch_all(conn).await?;
        let mut values = vec![];
        for r in rows {
            values.push(json!({"id":r.try_get::<Uuid,_>("id")?,"network_id":r.try_get::<String,_>("network_id")?,"event_key":r.try_get::<String,_>("event_key")?,"state":r.try_get::<String,_>("state")?,"reason":r.try_get::<String,_>("reason")?,"data":serde_json::from_str::<Value>(&r.try_get::<String,_>("data")?).map_err(|_|internal())?,"source_evidence":serde_json::from_str::<Value>(&r.try_get::<String,_>("source_evidence")?).map_err(|_|internal())?,"collection_id":r.try_get::<Option<Uuid>,_>("registration_id")?,"event_id":r.try_get::<Option<Uuid>,_>("event_id")?,"financial_credit_created":false,"chain_signature_verified":false}));
        }
        return Ok(ok(
            json!({"movements":values,"limit":200,"live_deposits_enabled":false}),
        ));
    }
    if rest.len() >= 2 && rest[..2] == ["collections", "events"] && method == Method::GET {
        let target = rest.get(2).map(|s| uid(s)).transpose()?;
        let rows=db::query("SELECT id,payload,payload_sha256 FROM collection_events WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id LIMIT 200").bind(a.org).bind(target).fetch_all(conn).await?;
        if target.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut values = vec![];
        for r in rows {
            values.push(json!({"id":r.try_get::<Uuid,_>("id")?,"payload":r.try_get::<String,_>("payload")?,"payload_sha256":r.try_get::<String,_>("payload_sha256")?}));
        }
        return Ok(ok(json!({"events":values,"limit":200})));
    }
    if rest == ["webhooks"] && method == Method::POST {
        let v: Endpoint = parse(body)?;
        let label = name(&v.name)?;
        if v.receiver != "local_fixture" {
            return Err(bad(
                "only the fixed local fixture receiver is supported; arbitrary URLs are not accepted",
            ));
        }
        let idem = key(headers)?;
        let digest = crypto::hash(&serde_json::to_string(&v).map_err(|_| internal())?);
        if let Some(r)=db::query("SELECT id,input_digest FROM webhook_endpoints WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&idem).fetch_optional(&mut *conn).await?{if r.try_get::<String,_>("input_digest")?!=digest{return Err(conflict("webhook key binds a different endpoint"))}return Ok(ok(json!({"endpoint_id":r.try_get::<Uuid,_>("id")?,"replayed":true,"secret_available":false})))}
        let id = Uuid::new_v4();
        let secret = webhooks::generate_secret().map_err(bad)?;
        let cipher = crypto::seal(
            &config.identity_key,
            &format!("webhook:{}:{id}", a.org),
            secret.as_bytes(),
        )
        .map_err(bad)?;
        db::query("INSERT INTO webhook_endpoints(id,organization_id,environment,name,receiver,secret_cipher,idempotency_hash,input_digest,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(id).bind(a.org).bind(a.environment).bind(label).bind(v.receiver).bind(cipher).bind(idem).bind(digest).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
        activate(conn, a.org, a.environment).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "webhook.fixture_endpoint_created",
            id,
            a.request,
            json!({"receiver":"local_fixture"}),
        )
        .await?;
        return Ok(created(
            json!({"endpoint_id":id,"secret":secret,"shown_once":true,"receiver":"local_fixture","live_delivery":false}),
        ));
    }
    if rest == ["webhooks"] && method == Method::GET {
        let rows=db::query("SELECT id,name,receiver,enabled,scenario,revision FROM webhook_endpoints WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 100").bind(a.org).fetch_all(conn).await?;
        let mut values = vec![];
        for r in rows {
            values.push(json!({"id":r.try_get::<Uuid,_>("id")?,"name":r.try_get::<String,_>("name")?,"receiver":r.try_get::<String,_>("receiver")?,"enabled":r.try_get::<bool,_>("enabled")?,"scenario":r.try_get::<String,_>("scenario")?,"revision":r.try_get::<i64,_>("revision")?,"secret_available":false}));
        }
        return Ok(ok(json!({"endpoints":values,"limit":100})));
    }
    if rest.len() == 3 && rest[0] == "webhooks" && rest[2] == "control" && method == Method::POST {
        let id = uid(rest[1])?;
        let v: EndpointControl = parse(body)?;
        if ![
            "accept",
            "outage",
            "ack_lost_once",
            "permanent_error",
            "crash_after_dispatch",
        ]
        .contains(&v.scenario.as_str())
        {
            return Err(bad("supported receiver fixture scenario required"));
        }
        let revision: Option<i64> = db::query_scalar(
            "SELECT revision FROM webhook_endpoints WHERE organization_id=$1 AND id=$2 FOR UPDATE",
        )
        .bind(a.org)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
        if revision.ok_or_else(missing)? != v.expected_revision {
            return Err(conflict("endpoint revision changed"));
        }
        db::query("UPDATE webhook_endpoints SET enabled=$1,scenario=$2,revision=revision+1 WHERE organization_id=$3 AND id=$4").bind(v.enabled).bind(&v.scenario).bind(a.org).bind(id).execute(&mut *conn).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "webhook.fixture_endpoint_control",
            id,
            a.request,
            json!({"enabled":v.enabled,"scenario":v.scenario}),
        )
        .await?;
        return Ok(ok(
            json!({"revision":v.expected_revision+1,"enabled":v.enabled,"scenario":v.scenario}),
        ));
    }
    if rest.len() >= 2 && rest[..2] == ["webhooks", "deliveries"] && method == Method::GET {
        let target = rest.get(2).map(|s| uid(s)).transpose()?;
        let rows=db::query("SELECT id,endpoint_id,event_id,state,attempts,cycle_attempts,revision,last_error FROM webhook_deliveries WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id LIMIT 200").bind(a.org).bind(target).fetch_all(&mut *conn).await?;
        if target.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut values = vec![];
        for r in rows {
            let id: Uuid = r.try_get("id")?;
            let attempts=db::query("SELECT ordinal,state,result_code,payload_sha256 FROM webhook_delivery_attempts WHERE organization_id=$1 AND delivery_id=$2 ORDER BY ordinal DESC LIMIT 100").bind(a.org).bind(id).fetch_all(&mut *conn).await?;
            let mut history = vec![];
            for attempt in attempts {
                history.push(json!({"ordinal":attempt.try_get::<i32,_>("ordinal")?,"state":attempt.try_get::<String,_>("state")?,"result_code":attempt.try_get::<Option<String>,_>("result_code")?,"payload_sha256":attempt.try_get::<String,_>("payload_sha256")?}));
            }
            values.push(json!({"id":id,"endpoint_id":r.try_get::<Uuid,_>("endpoint_id")?,"event_id":r.try_get::<Uuid,_>("event_id")?,"state":r.try_get::<String,_>("state")?,"attempts":r.try_get::<i32,_>("attempts")?,"cycle_attempts":r.try_get::<i32,_>("cycle_attempts")?,"revision":r.try_get::<i64,_>("revision")?,"last_error":r.try_get::<Option<String>,_>("last_error")?,"attempt_history":history,"financial_credit_created":false}));
        }
        return Ok(ok(json!({"deliveries":values,"limit":200})));
    }
    if rest.len() == 4
        && rest[..2] == ["webhooks", "deliveries"]
        && rest[3] == "replay"
        && method == Method::POST
    {
        let id = uid(rest[2])?;
        let v: Replay = parse(body)?;
        let r=db::query("SELECT d.revision,d.state,e.enabled FROM webhook_deliveries d JOIN webhook_endpoints e ON e.organization_id=d.organization_id AND e.id=d.endpoint_id WHERE d.organization_id=$1 AND d.id=$2 FOR UPDATE OF d,e").bind(a.org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        if r.try_get::<i64, _>("revision")? != v.expected_revision
            || r.try_get::<String, _>("state")? == "dispatching"
            || !r.try_get::<bool, _>("enabled")?
        {
            return Err(conflict(
                "delivery changed, dispatch active or endpoint disabled",
            ));
        }
        db::query("UPDATE webhook_deliveries SET state='queued',cycle_attempts=0,revision=revision+1,lease_owner=NULL,lease_until=NULL,next_due_at=now(),last_error=NULL,updated_at=now() WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *conn).await?;
        audit(
            conn,
            Some(a.org),
            a.user,
            "webhook.fixture_replay_queued",
            id,
            a.request,
            json!({"same_event_and_body":true}),
        )
        .await?;
        return Ok(Reply {
            status: StatusCode::ACCEPTED,
            body: json!({"delivery_id":id,"state":"queued","same_logical_event":true}),
            cookie: None,
        });
    }
    if rest == ["webhooks", "receipts"] && method == Method::GET {
        let rows=db::query("SELECT endpoint_id,event_id,payload,payload_sha256,request_count,effect_count,last_timestamp,last_signature FROM webhook_fixture_receipts WHERE organization_id=$1 ORDER BY last_received_at DESC LIMIT 200").bind(a.org).fetch_all(conn).await?;
        let mut values = vec![];
        for r in rows {
            values.push(json!({"endpoint_id":r.try_get::<Uuid,_>("endpoint_id")?,"event_id":r.try_get::<Uuid,_>("event_id")?,"payload":r.try_get::<String,_>("payload")?,"payload_sha256":r.try_get::<String,_>("payload_sha256")?,"request_count":r.try_get::<i32,_>("request_count")?,"fixture_effect_count":r.try_get::<i32,_>("effect_count")?,"webhook_timestamp":r.try_get::<String,_>("last_timestamp")?,"webhook_signature":r.try_get::<String,_>("last_signature")?,"financial_credit_created":false}));
        }
        return Ok(ok(
            json!({"receipts":values,"limit":200,"consumer_trust":"same_host_fixture"}),
        ));
    }
    Err(missing())
}

#[derive(Clone)]
struct Source {
    kind: String,
    stream: Uuid,
    hash: String,
    event_key: String,
    network: String,
    active: bool,
    finality: String,
    data: Value,
}
async fn scan(conn: &mut PgConnection, org: Uuid) -> Result<Vec<Source>> {
    let mut values = vec![];
    for (kind, prefix, network, from, to, token, tx, path) in [
        (
            "solana_fixture",
            "solana",
            "solana-mainnet",
            "sender_owner",
            "recipient_owner",
            "mint",
            "signature",
            "instruction_path",
        ),
        (
            "base_fixture",
            "base",
            "base-mainnet",
            "sender",
            "recipient",
            "contract",
            "transaction_hash",
            "receipt_log_index",
        ),
    ] {
        let recipient = if prefix == "solana" {
            "destination_token_account"
        } else {
            "recipient"
        };
        let sql = format!(
            "SELECT i.stream_id,i.blockhash,i.event_key,i.event::text,b.active,b.finality FROM {prefix}_fixture_inclusions i JOIN {prefix}_fixture_blocks b USING(organization_id,stream_id,blockhash) JOIN {prefix}_fixture_streams s ON s.organization_id=i.organization_id AND s.id=i.stream_id WHERE i.organization_id=$1 AND s.watch_accounts ? (i.event->>'{recipient}') ORDER BY i.stream_id,i.blockhash,i.event_key LIMIT 1001"
        );
        for r in db::query(&sql).bind(org).fetch_all(&mut *conn).await? {
            let v: Value =
                serde_json::from_str(&r.try_get::<String, _>("event")?).map_err(|_| internal())?;
            let data = json!({"asset_id":v["asset_id"],"asset_version":v["asset_version"],"token_identifier":v[token],"amount_raw":v["amount_raw"],"sender":v[from],"recipient":v[to],"observed_account":v[recipient],"transaction_id":v[tx],"event_position":v[path]});
            values.push(Source {
                kind: kind.into(),
                stream: r.try_get("stream_id")?,
                hash: r.try_get("blockhash")?,
                event_key: r.try_get("event_key")?,
                network: network.into(),
                active: r.try_get("active")?,
                finality: r.try_get("finality")?,
                data,
            });
        }
    }
    if values.len() > 1000 {
        return Err(bad("fixture_source_inclusion_limit_exceeded"));
    }
    Ok(values)
}
// Call only while holding the canonical organization transaction lock. Every
// indexer inclusion/finality change increments its stream revision atomically;
// registration identity and collection control revision are also in this key.
// Reuse only the same successfully materialized evidence as the M16 matcher.
pub(super) async fn ensure_current(
    conn: &mut PgConnection,
    org: Uuid,
    environment: &str,
) -> Result<()> {
    let row=db::query("SELECT revision,last_fingerprint,last_error FROM collection_controls WHERE organization_id=$1").bind(org).fetch_one(&mut *conn).await?;
    let versions:Vec<String>=db::query_scalar("SELECT 's:'||id::text||':'||revision::text FROM solana_fixture_streams WHERE organization_id=$1 UNION ALL SELECT 'b:'||id::text||':'||revision::text FROM base_fixture_streams WHERE organization_id=$1 UNION ALL SELECT 'r:'||id::text FROM collection_registrations WHERE organization_id=$1 ORDER BY 1").bind(org).fetch_all(&mut *conn).await?;
    let fingerprint = crypto::hash(&format!(
        "{}:{}",
        row.try_get::<i64, _>("revision")?,
        versions.join("|")
    ));
    if row
        .try_get::<Option<String>, _>("last_fingerprint")?
        .as_deref()
        == Some(&fingerprint)
        && row.try_get::<Option<String>, _>("last_error")?.is_none()
    {
        return Ok(());
    }
    reconcile(conn, org, environment).await?;
    db::query("UPDATE collection_controls SET last_fingerprint=$1,last_error=NULL,updated_at=now() WHERE organization_id=$2").bind(fingerprint).bind(org).execute(conn).await?;
    Ok(())
}
async fn reconcile(conn: &mut PgConnection, org: Uuid, environment: &str) -> Result<()> {
    let observations = scan(conn, org).await?;
    let mut groups: BTreeMap<(String, String), Vec<Source>> = BTreeMap::new();
    for o in observations {
        groups
            .entry((o.network.clone(), o.event_key.clone()))
            .or_default()
            .push(o)
    }
    for ((network, event_key), mut sources) in groups {
        sources.sort_by_key(|s| {
            (
                !s.active,
                s.finality != "finalized_fixture",
                s.stream,
                s.hash.clone(),
            )
        });
        let canonical: Vec<_> = sources.iter().filter(|s| s.active).collect();
        let digests: BTreeSet<_> = canonical
            .iter()
            .map(|s| crypto::hash(&s.data.to_string()))
            .collect();
        let primary = &sources[0];
        let mut state = "unmatched";
        let mut reason = "no_collection_registration";
        let mut registration = None;
        let mut customer = None;
        let mut destination = None;
        if canonical.is_empty() {
            state = "orphaned_fixture";
            reason = "no_current_canonical_inclusion"
        } else if digests.len() > 1 {
            state = "evidence_conflict";
            reason = "canonical_sources_disagree"
        } else {
            for source in &canonical {
                let row=db::query("SELECT r.id,r.customer_reference,r.destination_id,EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=r.organization_id AND m.user_id=r.created_by AND m.active AND m.role IN ('owner','admin','developer','operator') AND u.email_verified AND u.mfa_cipher IS NOT NULL) AND (r.actor_key_id IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.id=r.actor_key_id AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','collections:read','collections:write'])) AS authorized FROM collection_registrations r WHERE r.organization_id=$1 AND r.source_kind=$2 AND r.stream_id=$3 AND r.observed_account=$4 AND r.asset_id=$5 AND r.asset_version=$6").bind(org).bind(&source.kind).bind(source.stream).bind(source.data["observed_account"].as_str().ok_or_else(internal)?).bind(source.data["asset_id"].as_str().ok_or_else(internal)?).bind(source.data["asset_version"].as_str().ok_or_else(internal)?).fetch_optional(&mut *conn).await?;
                if let Some(r) = row {
                    registration = Some(r.try_get::<Uuid, _>("id")?);
                    customer = Some(r.try_get::<String, _>("customer_reference")?);
                    destination = Some(r.try_get::<Uuid, _>("destination_id")?);
                    if !r.try_get::<bool, _>("authorized")? {
                        state = "unmatched";
                        reason = "collection_authority_unavailable"
                    } else if source.finality == "finalized_fixture" {
                        state = "attributed_fixture";
                        reason = "matching_finalized_fixture_registration"
                    } else {
                        state = "pending_finality_fixture";
                        reason = "registered_source_not_finalized"
                    }
                    break;
                }
            }
        }
        let evidence:Vec<_>=sources.iter().map(|s|json!({"source_kind":s.kind,"stream_id":s.stream,"blockhash":s.hash,"event_key":s.event_key,"canonical":s.active,"finality":s.finality})).collect();
        let prior=db::query("SELECT id,event_id,registration_id,data::text FROM collection_movements WHERE organization_id=$1 AND network_id=$2 AND event_key=$3 FOR UPDATE").bind(org).bind(&network).bind(&event_key).fetch_optional(&mut *conn).await?;
        let id = prior
            .as_ref()
            .map(|r| r.try_get::<Uuid, _>("id"))
            .transpose()?
            .unwrap_or_else(Uuid::new_v4);
        let mut event_id = prior
            .as_ref()
            .map(|r| r.try_get::<Option<Uuid>, _>("event_id"))
            .transpose()?
            .flatten();
        let mut data = primary.data.clone();
        if let Some(old) = prior.as_ref().filter(|_| event_id.is_some()) {
            let old_data: Value =
                serde_json::from_str(&old.try_get::<String, _>("data")?).map_err(|_| internal())?;
            if old_data != data
                || state != "attributed_fixture"
                || old.try_get::<Option<Uuid>, _>("registration_id")? != registration
            {
                state = "evidence_conflict";
                reason = "historical_fixture_event_preserved_new_evidence_held"
            }
            data = old_data;
            registration = old.try_get("registration_id")?;
        }
        let create_event = event_id.is_none() && state == "attributed_fixture";
        if create_event {
            event_id = Some(Uuid::new_v4())
        }
        db::query("INSERT INTO collection_movements(id,organization_id,network_id,event_key,state,reason,data,source_evidence,registration_id,event_id) VALUES($1,$2,$3,$4,$5,$6,$7::jsonb,$8::jsonb,$9,$10) ON CONFLICT(organization_id,network_id,event_key) DO UPDATE SET state=excluded.state,reason=excluded.reason,data=excluded.data,source_evidence=excluded.source_evidence,registration_id=excluded.registration_id,event_id=excluded.event_id,updated_at=now()").bind(id).bind(org).bind(&network).bind(event_key).bind(state).bind(reason).bind(data.to_string()).bind(serde_json::to_string(&evidence).map_err(|_|internal())?).bind(registration).bind(event_id).execute(&mut *conn).await?;
        if create_event {
            let event_id = event_id.ok_or_else(internal)?;
            let payload=json!({"id":event_id,"organization_id":org,"environment":environment,"type":"deposit.finalized_fixture","created_at":now(),"data":{"movement_id":id,"collection_id":registration,"destination_id":destination,"customer_reference":customer,"network_id":network,"transfer":data,"source_evidence":evidence},"source_mode":"rpc_shaped_fixture","financial_credit_created":false,"chain_signature_verified":false}).to_string();
            if payload.len() > 16384 {
                return Err(bad("fixture_payload_limit_exceeded"));
            }
            db::query("INSERT INTO collection_events(id,organization_id,movement_id,event_type,payload,payload_sha256) VALUES($1,$2,$3,'deposit.finalized_fixture',$4,$5)").bind(event_id).bind(org).bind(id).bind(&payload).bind(crypto::hash(&payload)).execute(&mut *conn).await?;
        }
    }
    Ok(())
}
async fn sync(pool: &PgPool, config: &Config) -> Result<()> {
    let candidate:Option<Uuid>=db::query_scalar("SELECT organization_id FROM collection_controls WHERE environment=$1 AND NOT paused AND next_due_at<=now() ORDER BY next_due_at LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some(org) = candidate else { return Ok(()) };
    let mut tx = pool.begin().await?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    let row=db::query("SELECT revision,last_fingerprint,paused FROM collection_controls WHERE organization_id=$1 FOR UPDATE").bind(org).fetch_one(&mut *tx).await?;
    if row.try_get::<bool, _>("paused")? {
        tx.commit().await?;
        return Ok(());
    }
    let versions:Vec<String>=db::query_scalar("SELECT 's:'||id::text||':'||revision::text FROM solana_fixture_streams WHERE organization_id=$1 UNION ALL SELECT 'b:'||id::text||':'||revision::text FROM base_fixture_streams WHERE organization_id=$1 UNION ALL SELECT 'r:'||id::text FROM collection_registrations WHERE organization_id=$1 ORDER BY 1").bind(org).fetch_all(&mut *tx).await?;
    let fingerprint = crypto::hash(&format!(
        "{}:{}",
        row.try_get::<i64, _>("revision")?,
        versions.join("|")
    ));
    let changed = row
        .try_get::<Option<String>, _>("last_fingerprint")?
        .as_deref()
        != Some(&fingerprint);
    let mut error = None;
    if active && changed {
        db::query("SAVEPOINT collection_sync")
            .execute(&mut *tx)
            .await?;
        if let Err(e) = reconcile(&mut tx, org, &config.environment).await {
            db::query("ROLLBACK TO SAVEPOINT collection_sync")
                .execute(&mut *tx)
                .await?;
            error = Some(e.1)
        }
    }
    if !active {
        error = Some("organization_suspended")
    }
    db::query("UPDATE collection_controls SET last_fingerprint=CASE WHEN $2::text IS NULL THEN $3 ELSE last_fingerprint END,last_error=$2,next_due_at=now()+interval '1 second',updated_at=now() WHERE organization_id=$1").bind(org).bind(error).bind(fingerprint).execute(&mut *tx).await?;
    if active {
        fanout(&mut tx, org, &config.environment).await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn tick(
    pool: &PgPool,
    config: &Config,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    sync(pool, config)
        .await
        .map_err(|_| "collection_sync_failed")?;
    dispatch(pool, config, owner)
        .await
        .map_err(|_| "webhook_dispatch_failed")
}

async fn dispatch(pool: &PgPool, config: &Config, owner: Uuid) -> Result<()> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT d.organization_id,d.id FROM webhook_deliveries d JOIN webhook_endpoints e ON e.organization_id=d.organization_id AND e.id=d.endpoint_id WHERE e.environment=$1 AND (d.state IN ('queued','retry_scheduled') AND d.next_due_at<=now() OR d.state='dispatching' AND d.lease_until<now()) ORDER BY d.next_due_at LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some((org, id)) = candidate else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    let row=db::query("SELECT d.state,d.attempts,d.cycle_attempts,d.lease_until<now() AS expired,e.id AS endpoint_id,e.enabled,e.secret_cipher,e.created_by,ce.id AS event_id,ce.payload,ce.payload_sha256,EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=e.organization_id AND m.user_id=e.created_by AND m.active AND m.role IN ('owner','admin','developer','operator') AND u.email_verified AND u.mfa_cipher IS NOT NULL) AND (e.actor_key_id IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.id=e.actor_key_id AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','webhooks:read','webhooks:write'])) AS authorized FROM webhook_deliveries d JOIN webhook_endpoints e ON e.organization_id=d.organization_id AND e.id=d.endpoint_id JOIN fixture_webhook_events ce ON ce.organization_id=d.organization_id AND ce.id=d.event_id WHERE d.organization_id=$1 AND d.id=$2 FOR UPDATE OF d,e").bind(org).bind(id).fetch_one(&mut *tx).await?;
    let state: String = row.try_get("state")?;
    if state == "dispatching" && !row.try_get::<Option<bool>, _>("expired")?.unwrap_or(false)
        || !["queued", "retry_scheduled", "dispatching"].contains(&state.as_str())
    {
        tx.commit().await?;
        return Ok(());
    }
    if state == "dispatching" {
        db::query("UPDATE webhook_delivery_attempts SET state='unknown',result_code='dispatch_lease_expired',completed_at=now() WHERE organization_id=$1 AND delivery_id=$2 AND state='started'").bind(org).bind(id).execute(&mut *tx).await?;
    }
    if !active || !row.try_get::<bool, _>("enabled")? || !row.try_get::<bool, _>("authorized")? {
        db::query("UPDATE webhook_deliveries SET state='blocked_authority',revision=revision+1,lease_owner=NULL,lease_until=NULL,last_error='endpoint_or_actor_unavailable',updated_at=now() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        return Ok(());
    }
    if row.try_get::<i32, _>("cycle_attempts")? >= 5 {
        db::query("UPDATE webhook_deliveries SET state='dead_letter',revision=revision+1,lease_owner=NULL,lease_until=NULL,last_error='retry_cycle_exhausted',updated_at=now() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        return Ok(());
    }
    let endpoint: Uuid = row.try_get("endpoint_id")?;
    let event: Uuid = row.try_get("event_id")?;
    let payload: String = row.try_get("payload")?;
    let digest: String = row.try_get("payload_sha256")?;
    let secret = crypto::unseal(
        &config.identity_key,
        &format!("webhook:{org}:{endpoint}"),
        &row.try_get::<Vec<u8>, _>("secret_cipher")?,
    )
    .map_err(bad)?;
    let secret = std::str::from_utf8(&secret).map_err(|_| internal())?;
    let timestamp = now();
    let signature =
        webhooks::sign(secret, &event.to_string(), timestamp, payload.as_bytes()).map_err(bad)?;
    let ordinal = row.try_get::<i32, _>("attempts")? + 1;
    let cycle = row.try_get::<i32, _>("cycle_attempts")? + 1;
    let attempt = Uuid::new_v4();
    db::query("UPDATE webhook_deliveries SET state='dispatching',attempts=attempts+1,cycle_attempts=cycle_attempts+1,revision=revision+1,lease_owner=$3,lease_until=now()+interval '5 seconds',updated_at=now() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(owner).execute(&mut *tx).await?;
    db::query("INSERT INTO webhook_delivery_attempts(id,organization_id,delivery_id,ordinal,lease_owner,payload_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(attempt).bind(org).bind(id).bind(ordinal).bind(owner).bind(&digest).execute(&mut *tx).await?;
    let crash: bool = db::query_scalar(
        "SELECT scenario='crash_after_dispatch' AND NOT EXISTS(SELECT 1 FROM webhook_delivery_attempts a JOIN webhook_deliveries d ON d.organization_id=a.organization_id AND d.id=a.delivery_id WHERE d.endpoint_id=$1 AND a.id<>$2) FROM webhook_endpoints WHERE id=$1",
    )
    .bind(endpoint)
    .bind(attempt)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if crash && ordinal == 1 && config.faults_enabled {
        tracing::error!(event="webhook_fixture_crash_after_dispatch",delivery_id=%id,alert=true);
        std::process::exit(75);
    }
    let target = azums_fixtures::source_url(
        &std::env::var("AZUMS_LAB_URL").unwrap_or_else(|_| "http://127.0.0.1:18081/".into()),
    )
    .map_err(bad)?
    .join(&format!("v1/fixture/webhooks/{endpoint}"))
    .map_err(|_| internal())?;
    let token = azums_fixtures::token().map_err(bad)?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_millis(600))
        .build()
        .map_err(|_| internal())?;
    let response = client
        .post(target)
        .bearer_auth(token)
        .header("content-type", "application/json")
        .header("webhook-id", event.to_string())
        .header("webhook-timestamp", timestamp.to_string())
        .header("webhook-signature", signature)
        .body(payload)
        .send()
        .await;
    let (status, reason) = match response {
        Ok(response) => {
            let code = response.status();
            if code.is_success() {
                let ack = response.json::<Value>().await;
                match ack {
                    Ok(v)
                        if v["event_id"] == event.to_string()
                            && v["endpoint_id"] == endpoint.to_string()
                            && v["payload_sha256"] == digest
                            && v["fixture_effect_count"] == 1 =>
                    {
                        ("acknowledged", "fixture_acknowledged")
                    }
                    _ => ("unknown", "invalid_fixture_acknowledgement"),
                }
            } else if code.is_client_error() {
                ("failed", "fixture_receiver_permanent_rejection")
            } else {
                ("failed", "fixture_receiver_unavailable")
            }
        }
        Err(_) => ("unknown", "fixture_acknowledgement_unknown"),
    };
    let mut tx = pool.begin().await?;
    let current:Option<Uuid>=db::query_scalar("SELECT lease_owner FROM webhook_deliveries WHERE organization_id=$1 AND id=$2 AND state='dispatching' FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.flatten();
    if current != Some(owner) {
        tx.commit().await?;
        return Ok(());
    }
    db::query("UPDATE webhook_delivery_attempts SET state=$1,result_code=$2,completed_at=now() WHERE id=$3 AND state='started'").bind(status).bind(reason).bind(attempt).execute(&mut *tx).await?;
    let next = if status == "acknowledged" {
        "delivered"
    } else if cycle >= 5 || reason == "fixture_receiver_permanent_rejection" {
        "dead_letter"
    } else {
        "retry_scheduled"
    };
    db::query("UPDATE webhook_deliveries SET state=$1,revision=revision+1,lease_owner=NULL,lease_until=NULL,next_due_at=now()+interval '1 second'*$2,last_error=$3,updated_at=now() WHERE organization_id=$4 AND id=$5").bind(next).bind(cycle.min(5)).bind(if status=="acknowledged"{None}else{Some(reason)}).bind(org).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn receive(
    pool: &PgPool,
    config: &Config,
    endpoint: Uuid,
    headers: &HeaderMap,
    body: &[u8],
) -> std::result::Result<Value, &'static str> {
    receive_inner(pool, config, endpoint, headers, body)
        .await
        .map_err(|e| e.1)
}
async fn receive_inner(
    pool: &PgPool,
    config: &Config,
    endpoint: Uuid,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Value> {
    if body.len() > 16384 {
        return Err(bad("fixture_payload_limit_exceeded"));
    }
    let h = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| bad("required webhook headers missing"))
    };
    let event = uid(h("webhook-id")?)?;
    if h("webhook-id")? != event.to_string() {
        return Err(bad("canonical webhook event ID required"));
    }
    let timestamp = h("webhook-timestamp")?;
    let signature = h("webhook-signature")?;
    let endpoint_row=db::query("SELECT organization_id,secret_cipher FROM webhook_endpoints WHERE id=$1 AND environment=$2").bind(endpoint).bind(&config.environment).fetch_optional(pool).await?.ok_or_else(missing)?;
    let org: Uuid = endpoint_row.try_get("organization_id")?;
    let secret = crypto::unseal(
        &config.identity_key,
        &format!("webhook:{org}:{endpoint}"),
        &endpoint_row.try_get::<Vec<u8>, _>("secret_cipher")?,
    )
    .map_err(bad)?;
    webhooks::verify(
        std::str::from_utf8(&secret).map_err(|_| internal())?,
        &event.to_string(),
        timestamp,
        body,
        signature,
        now(),
    )
    .map_err(bad)?;
    let payload = std::str::from_utf8(body).map_err(|_| bad("UTF-8 webhook body required"))?;
    let value: Value = serde_json::from_slice(body).map_err(|_| bad("webhook JSON required"))?;
    if value["id"] != event.to_string()
        || value["organization_id"] != org.to_string()
        || value["environment"] != config.environment
        || !["deposit.finalized_fixture", "checkout.updated_fixture"]
            .iter()
            .any(|kind| value["type"] == *kind)
        || value["source_mode"] != "rpc_shaped_fixture"
        || value["financial_credit_created"] != false
        || value["chain_signature_verified"] != false
    {
        return Err(bad("fixture webhook context mismatch"));
    }
    let mut tx = pool.begin().await?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    let r=db::query("SELECT enabled,scenario FROM webhook_endpoints WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(endpoint).fetch_one(&mut *tx).await?;
    if !active || !r.try_get::<bool, _>("enabled")? {
        return Err(denied("fixture_endpoint_disabled"));
    }
    let scenario: String = r.try_get("scenario")?;
    if scenario == "outage" {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "fixture_receiver_unavailable",
        ));
    }
    if scenario == "permanent_error" {
        return Err(bad("fixture_receiver_permanent_rejection"));
    }
    let digest = crypto::hash(payload);
    let existing:Option<String>=db::query_scalar("SELECT payload_sha256 FROM webhook_fixture_receipts WHERE organization_id=$1 AND endpoint_id=$2 AND event_id=$3").bind(org).bind(endpoint).bind(event).fetch_optional(&mut *tx).await?;
    if existing.as_ref().is_some_and(|h| h != &digest) {
        return Err(conflict("same_webhook_id_changed_payload"));
    }
    let duplicate = existing.is_some();
    db::query("INSERT INTO webhook_fixture_receipts(organization_id,endpoint_id,event_id,payload,payload_sha256,last_timestamp,last_signature) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT(organization_id,endpoint_id,event_id) DO UPDATE SET request_count=webhook_fixture_receipts.request_count+1,last_timestamp=excluded.last_timestamp,last_signature=excluded.last_signature,last_received_at=now()").bind(org).bind(endpoint).bind(event).bind(payload).bind(&digest).bind(timestamp).bind(signature).execute(&mut *tx).await?;
    tx.commit().await?;
    if scenario == "ack_lost_once" && !duplicate {
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    }
    Ok(
        json!({"endpoint_id":endpoint,"event_id":event,"payload_sha256":digest,"duplicate":duplicate,"fixture_effect_count":1,"financial_credit_created":false}),
    )
}

pub(super) async fn fanout(conn: &mut PgConnection, org: Uuid, environment: &str) -> Result<()> {
    db::query("INSERT INTO fixture_webhook_events(id,organization_id,environment,source_kind,source_id,event_type,payload,payload_sha256,created_at) SELECT id,organization_id,$2,'collection',id,event_type,payload,payload_sha256,created_at FROM collection_events WHERE organization_id=$1 ON CONFLICT(id) DO NOTHING").bind(org).bind(environment).execute(&mut *conn).await?;
    db::query("INSERT INTO webhook_deliveries(id,organization_id,endpoint_id,event_id) SELECT gen_random_uuid(),e.organization_id,w.id,e.id FROM fixture_webhook_events e JOIN webhook_endpoints w ON w.organization_id=e.organization_id AND w.environment=$2 AND w.enabled WHERE e.organization_id=$1 ON CONFLICT(organization_id,endpoint_id,event_id) DO NOTHING").bind(org).bind(environment).execute(conn).await?;
    Ok(())
}
