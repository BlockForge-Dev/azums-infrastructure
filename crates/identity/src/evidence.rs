//! Frozen, attributable evidence and issuer statements. No new asset effect.
use super::*;
use azums_signer::evidence as protocol;
use db::postgres::PgRow;
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Create {
    expected_revision: i64,
    #[serde(default = "success")]
    scenario: String,
}
fn success() -> String {
    "success".into()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn public_key() -> Result<String> {
    let path = std::env::var("AZUMS_RECEIPT_PUBLIC_KEY_FILE")
        .map_err(|_| denied("receipt issuer not configured"))?;
    let key = std::fs::read_to_string(path)
        .map_err(|_| internal())?
        .trim()
        .to_owned();
    protocol::key_id(&key).map_err(bad)?;
    Ok(key)
}
async fn epoch(c: &mut PgConnection) -> Result<i64> {
    db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
        .fetch_one(c)
        .await
        .map_err(Into::into)
}
async fn row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT * FROM proof_receipts WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
fn statement(r: &PgRow) -> Result<protocol::Statement> {
    serde_json::from_str(&r.try_get::<String, _>("statement")?).map_err(|_| internal())
}
async fn rows(c: &mut PgConnection, org: Uuid, id: Uuid, sql: &str) -> Result<Value> {
    // Check transfer size before loading retained, potentially repeated snapshots.
    let (count, bytes): (i64, i64) = db::query_as(&format!(
        "SELECT count(*)::bigint,COALESCE(sum(octet_length(doc)),0)::bigint FROM ({sql}) bounded"
    ))
    .bind(org)
    .bind(id)
    .fetch_one(&mut *c)
    .await?;
    if count > 1000 || bytes > protocol::MAX_BUNDLE as i64 {
        return Err(bad(
            "complete evidence exceeds export bound; no truncated receipt issued",
        ));
    }
    let raw: Vec<String> = db::query_scalar(sql)
        .bind(org)
        .bind(id)
        .fetch_all(c)
        .await?;
    Ok(Value::Array(
        raw.iter()
            .map(|s| serde_json::from_str(s).map_err(|_| internal()))
            .collect::<Result<_>>()?,
    ))
}
fn fact(
    facts: &mut Vec<protocol::Fact>,
    time: i64,
    source: &str,
    reference: String,
    claim: &str,
    value: Value,
) -> Result<()> {
    let document = encode(&value)?;
    let trust = match source {
        "customer_ledger" => "AUTHENTICATED_CUSTOMER_ASSERTION",
        "azums_outcome_projection" => "AZUMS_LOCAL_PROJECTION",
        _ => "INTERNAL_SIMULATION",
    };
    facts.push(protocol::Fact {
        ordinal: facts.len(),
        source: source.into(),
        source_reference: reference,
        claim_type: claim.into(),
        trust_level: trust.into(),
        verifier_version: "azums-evidence-fixture-v1".into(),
        observed_at_epoch: time,
        observed_at_kind: "azums_snapshot_capture".into(),
        document_sha256: protocol::hash(document.as_bytes()),
        document,
        independent_verification: false,
    });
    if facts.len() > 1000
        || facts.iter().map(|f| f.document.len()).sum::<usize>() > protocol::MAX_BUNDLE
    {
        return Err(bad(
            "complete evidence exceeds export bound; no truncated receipt issued",
        ));
    }
    Ok(())
}
async fn capture(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    id: Uuid,
) -> Result<(protocol::Bundle, i64)> {
    // Align the statement's second-resolution capture clock with the outcome
    // evaluation, including an unpaid deadline crossing during a slow read.
    let mut captured = None;
    for _ in 0..3 {
        let before = epoch(c).await?;
        let obligation = outcomes::view(c, a, id).await?;
        if epoch(c).await? == before {
            captured = Some((obligation, before));
            break;
        }
    }
    let (obligation, time) = captured.ok_or_else(|| {
        conflict("capture clock advanced during evaluation; inspect current outcome and retry")
    })?;
    let mut facts = vec![];
    let events=rows(c,a.org,id,"SELECT to_jsonb(e)::text AS doc FROM outcome_events e WHERE organization_id=$1 AND obligation_id=$2 ORDER BY revision LIMIT 1001").await?;
    fact(
        &mut facts,
        time,
        "azums_outcome_projection",
        id.to_string(),
        "immutable_outcome_timeline",
        events,
    )?;
    let allocations=rows(c,a.org,id,"SELECT to_jsonb(a)::text AS doc FROM outcome_allocations a WHERE organization_id=$1 AND obligation_id=$2 ORDER BY source_kind,source_id LIMIT 1001").await?;
    fact(
        &mut facts,
        time,
        "azums_outcome_projection",
        id.to_string(),
        "conserved_allocation_declarations",
        allocations.clone(),
    )?;
    let acknowledgements=rows(c,a.org,id,"SELECT to_jsonb(a)::text AS doc FROM outcome_acknowledgements a WHERE organization_id=$1 AND obligation_id=$2 ORDER BY assertion_revision LIMIT 1001").await?;
    fact(
        &mut facts,
        time,
        "customer_ledger",
        id.to_string(),
        "authenticated_customer_ledger_assertions_not_erp_proof",
        acknowledgements,
    )?;
    let disputes=rows(c,a.org,id,"SELECT to_jsonb(d)::text AS doc FROM outcome_disputes d WHERE organization_id=$1 AND obligation_id=$2 ORDER BY opened_at,id LIMIT 1001").await?;
    fact(
        &mut facts,
        time,
        "azums_outcome_projection",
        id.to_string(),
        "customer_dispute_history",
        disputes,
    )?;
    if let Some(checkout) = obligation["checkout_order_id"].as_str() {
        let checkout = uid(checkout)?;
        let order = rows(c,a.org,checkout,"SELECT ((to_jsonb(p)-ARRAY['public_token_hash','public_token_cipher','idempotency_hash','input_digest','last_fingerprint','next_due_at'])||jsonb_build_object('destination_id',r.destination_id))::text AS doc FROM payment_orders p JOIN collection_registrations r ON r.organization_id=p.organization_id AND r.id=p.collection_id WHERE p.organization_id=$1 AND p.id=$2").await?;
        let events = rows(c,a.org,checkout,"SELECT to_jsonb(e)::text AS doc FROM payment_order_events e WHERE organization_id=$1 AND order_id=$2 ORDER BY revision LIMIT 1001").await?;
        fact(
            &mut facts,
            time,
            "azums_outcome_projection",
            checkout.to_string(),
            "retained_checkout_contract_and_projection_not_erp_settlement",
            json!({"order":order[0],"events":events}),
        )?;
    }
    for allocation in allocations.as_array().ok_or_else(internal)? {
        let source = uid(allocation["source_id"].as_str().ok_or_else(internal)?)?;
        if allocation["source_kind"] == "payout" {
            let payout=rows(c,a.org,source,"SELECT (to_jsonb(p)-ARRAY['idempotency_hash','input_digest','lease_owner','lease_until','lookup_requested','next_due_at'])::text AS doc FROM payouts p WHERE organization_id=$1 AND id=$2").await?;
            let events=rows(c,a.org,source,"SELECT to_jsonb(e)::text AS doc FROM payout_events e WHERE organization_id=$1 AND payout_id=$2 ORDER BY revision LIMIT 1001").await?;
            let dispatches=rows(c,a.org,source,"SELECT to_jsonb(d)::text AS doc FROM payout_dispatches d WHERE organization_id=$1 AND payout_id=$2").await?;
            let provider = azums_signer::client::Adapter::load(a.environment)
                .map_err(bad)?
                .public_key;
            fact(
                &mut facts,
                time,
                "azums_payout_fixture",
                source.to_string(),
                "retained_payout_protocol_and_modeled_finality",
                json!({"payout":payout[0],"events":events,"dispatches":dispatches,"provider_public_key":provider,"native_chain_verified":false}),
            )?;
            let risk=rows(c,a.org,source,"SELECT to_jsonb(r)::text AS doc FROM fixture_risk_authorizations r WHERE organization_id=$1 AND payout_id=$2").await?;
            if risk.as_array().is_some_and(|v| !v.is_empty()) {
                fact(
                    &mut facts,
                    time,
                    "azums_risk_fixture",
                    source.to_string(),
                    "internal_screening_snapshot_not_vendor_attestation",
                    risk,
                )?;
            }
            let plans=rows(c,a.org,source,"SELECT jsonb_build_object('id',p.id,'rule_id',p.rule_id,'rule_revision',p.rule_revision,'wallet_id',p.wallet_id,'asset_id',p.asset_id,'asset_version',p.asset_version,'amount_raw',p.amount_raw::text,'state',p.state,'payout_id',p.payout_id,'plan',p.plan,'plan_sha256',p.plan_sha256,'treasury_id',r.treasury_id,'challenge',t.challenge,'challenge_sha256',t.challenge_sha256,'customer_signature',t.customer_signature)::text AS doc FROM fixture_sweep_proposals p JOIN fixture_sweep_rules r ON r.organization_id=p.organization_id AND r.id=p.rule_id JOIN fixture_treasuries t ON t.organization_id=r.organization_id AND t.id=r.treasury_id WHERE p.organization_id=$1 AND p.payout_id=$2").await?;
            if plans.as_array().is_some_and(|v| !v.is_empty()) {
                fact(
                    &mut facts,
                    time,
                    "azums_treasury_fixture",
                    source.to_string(),
                    "reviewed_sweep_plan_and_protocol_possession_not_native_ownership",
                    plans,
                )?;
            }
        } else {
            let movement=rows(c,a.org,source,"SELECT to_jsonb(m)::text AS doc FROM collection_movements m WHERE organization_id=$1 AND id=$2").await?;
            let events=rows(c,a.org,source,"SELECT to_jsonb(e)::text AS doc FROM collection_events e WHERE organization_id=$1 AND movement_id=$2").await?;
            let registration=rows(c,a.org,source,"SELECT (to_jsonb(r)-ARRAY['idempotency_hash','input_digest'])::text AS doc FROM collection_registrations r JOIN collection_movements m ON m.organization_id=r.organization_id AND m.registration_id=r.id WHERE m.organization_id=$1 AND m.id=$2").await?;
            let table = if movement[0]["network_id"] == "solana-mainnet" {
                "solana_fixture"
            } else {
                "base_fixture"
            };
            let inclusions=rows(c,a.org,source,&format!("SELECT jsonb_build_object('stream_id',i.stream_id,'blockhash',i.blockhash,'event_key',i.event_key,'event',i.event,'active',b.active,'finality',b.finality,'content_digest',b.content_digest)::text AS doc FROM {table}_inclusions i JOIN {table}_blocks b ON b.organization_id=i.organization_id AND b.stream_id=i.stream_id AND b.blockhash=i.blockhash JOIN collection_movements m ON m.organization_id=i.organization_id AND m.event_key=i.event_key WHERE m.organization_id=$1 AND m.id=$2 ORDER BY i.stream_id,i.blockhash LIMIT 1001")).await?;
            fact(
                &mut facts,
                time,
                "azums_rpc_fixture",
                source.to_string(),
                "rpc_shaped_collection_sources_not_native_signatures",
                json!({"movement":movement[0],"events":events,"registration":registration,"inclusions":inclusions,"native_chain_verified":false}),
            )?;
        }
    }
    let bundle = protocol::Bundle {
        protocol: "azums-evidence-bundle-v1".into(),
        environment: a.environment.into(),
        organization_id: a.org,
        obligation,
        facts,
    };
    if encode(&bundle)?.len() > protocol::MAX_BUNDLE {
        return Err(bad(
            "complete evidence exceeds export bound; no truncated receipt issued",
        ));
    }
    Ok((bundle, time))
}
async fn event(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    let r = row(c, org, id).await?;
    let payload = encode(
        &json!({"receipt_id":id,"state":r.try_get::<String,_>("state")?,"result_code":r.try_get::<String,_>("result_code")?,"revision":r.try_get::<i64,_>("revision")?,"dispatches":r.try_get::<i32,_>("dispatches")?,"bundle_sha256":r.try_get::<String,_>("bundle_sha256")?,"signed_receipt":r.try_get::<Option<String>,_>("signed_receipt")?,"as_of_only":true,"native_chain_verified":false,"actual_erp_delivery_verified":false}),
    )?;
    db::query("INSERT INTO proof_receipt_events(id,organization_id,receipt_id,revision,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(id).bind(r.try_get::<i64,_>("revision")?).bind(&payload).bind(protocol::hash(payload.as_bytes())).execute(c).await?;
    Ok(())
}
async fn phase(c: &mut PgConnection, org: Uuid, id: Uuid, state: &str, code: &str) -> Result<()> {
    let changed=db::query("UPDATE proof_receipts SET state=$1,result_code=$2,revision=revision+1,lease_owner=NULL,lease_until=NULL,lookup_requested=false,next_due_at=clock_timestamp()+interval '5 seconds' WHERE organization_id=$3 AND id=$4 AND (state<>$1 OR result_code<>$2)").bind(state).bind(code).bind(org).bind(id).execute(&mut *c).await?.rows_affected();
    if changed > 0 {
        event(c, org, id).await?;
    } else {
        db::query("UPDATE proof_receipts SET lease_owner=NULL,lease_until=NULL,lookup_requested=false,next_due_at=clock_timestamp()+interval '5 seconds' WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(c).await?;
    }
    Ok(())
}
async fn view(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    r: &PgRow,
    export: bool,
) -> Result<Value> {
    let s = statement(r)?;
    let current = outcomes::view(c, a, s.obligation_id).await?;
    let same = current["revision"] == s.outcome_revision
        && current["assessment_sha256"] == s.assessment_sha256
        && protocol::hash(encode(&current["summary"])?.as_bytes()) == s.summary_sha256;
    let mut v = json!({"id":s.receipt_id,"obligation_id":s.obligation_id,"environment":s.environment,"state":r.try_get::<String,_>("state")?,"result_code":r.try_get::<String,_>("result_code")?,"revision":r.try_get::<i64,_>("revision")?,"dispatches":r.try_get::<i32,_>("dispatches")?,"statement":s,"issuer_public_key":r.try_get::<String,_>("issuer_public_key")?,"signed_receipt":r.try_get::<Option<String>,_>("signed_receipt")?.map(|v|serde_json::from_str::<Value>(&v).map_err(|_|internal())).transpose()?,"currentness":if same{"CURRENT_OUTCOME_PROJECTION"}else{"STALE_OUTCOME_PROJECTION"},"current_outcome_revision":current["revision"],"currentness_scope":"M26 projection comparison only; not native/ERP verification","as_of_only":true,"native_chain_verified":false,"actual_invoice_settled":false});
    if export {
        v["bundle_document"] = json!(r.try_get::<String, _>("bundle_document")?);
        v["reconciliation_document"] = json!(r.try_get::<String, _>("reconciliation_document")?);
        v["csv_format"] = json!(
            "RFC4180 UTF-8 CRLF; formula markers prefixed apostrophe; raw units must be imported as text"
        );
    }
    Ok(v)
}
pub(super) async fn route(
    c: &mut PgConnection,
    _config: &Config,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("receipt fixtures restricted to development"));
    }
    if rest == ["evidence", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"protocol":protocol::PROTOCOL,"algorithm":"Ed25519","max_bundle_bytes":protocol::MAX_BUNDLE,"issuer_signature_means":"Azums issued this as-of statement","external_trust_anchor_required":true,"native_chain_verified":false,"actual_erp_delivery_verified":false,"financial_credit_created":false,"billing_enabled":false,"production_enabled":false}),
        ));
    }
    if rest == ["evidence", "issuer-key"] && method == Method::GET {
        let key = public_key()?;
        return Ok(ok(
            json!({"issuer_public_key":key,"issuer_key_id":protocol::key_id(&key).map_err(bad)?,"environment":a.environment,"purpose":protocol::PROTOCOL,"source":"configured_local_Azums_receipt_issuer","production_key_certified":false}),
        ));
    }
    if rest.len() == 3 && rest[0] == "obligations" && rest[2] == "evidence" && method == Method::GET
    {
        let (b, _) = capture(c, &a, uid(rest[1])?).await?;
        let doc = encode(&b)?;
        return Ok(ok(
            json!({"bundle_document":doc,"bundle_sha256":protocol::hash(doc.as_bytes()),"signed":false,"native_chain_verified":false}),
        ));
    }
    if rest.len() == 3 && rest[0] == "obligations" && rest[2] == "receipts" {
        let id = uid(rest[1])?;
        if method == Method::POST {
            let input: Create = parse(body)?;
            if ![
                "success",
                "issuer_unavailable",
                "commit_then_timeout",
                "crash_after_dispatch",
            ]
            .contains(&input.scenario.as_str())
            {
                return Err(bad("supported receipt fixture scenario required"));
            }
            let key = headers
                .get("idempotency-key")
                .and_then(|v| v.to_str().ok())
                .filter(|v| {
                    (8..=80).contains(&v.len())
                        && v.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                })
                .ok_or_else(|| bad("safe Idempotency-Key required"))?;
            let key = crypto::hash(key);
            let digest = crypto::hash(&format!("{id}:{}", encode(&input)?));
            if let Some(r) = db::query(
                "SELECT * FROM proof_receipts WHERE organization_id=$1 AND idempotency_hash=$2",
            )
            .bind(a.org)
            .bind(&key)
            .fetch_optional(&mut *c)
            .await?
            {
                if r.try_get::<String, _>("input_sha256")? != digest {
                    return Err(conflict("receipt key binds a different request"));
                }
                return Ok(ok(
                    json!({"receipt":view(c,&a,&r,false).await?,"replayed":true}),
                ));
            }
            let (bundle, time) = capture(c, &a, id).await?;
            if bundle.obligation["revision"] != input.expected_revision {
                return Err(conflict(
                    "outcome changed; inspect current evidence before requesting a receipt",
                ));
            }
            let receipt_id = Uuid::new_v4();
            let public = public_key()?;
            let doc = encode(&bundle)?;
            let csv = protocol::reconciliation(&bundle, receipt_id).map_err(bad)?;
            let s = protocol::Statement {
                protocol: protocol::PROTOCOL.into(),
                receipt_id,
                organization_id: a.org,
                environment: a.environment.into(),
                obligation_id: id,
                outcome_revision: input.expected_revision,
                assessment_revision: bundle.obligation["assessment_revision"]
                    .as_i64()
                    .ok_or_else(internal)?,
                assessment_sha256: bundle.obligation["assessment_sha256"]
                    .as_str()
                    .ok_or_else(internal)?
                    .into(),
                summary_sha256: protocol::hash(encode(&bundle.obligation["summary"])?.as_bytes()),
                bundle_sha256: protocol::hash(doc.as_bytes()),
                reconciliation_sha256: protocol::hash(csv.as_bytes()),
                issued_at_epoch: time,
                issuer_key_id: protocol::key_id(&public).map_err(bad)?,
                as_of_only: true,
                native_chain_verified: false,
                actual_erp_delivery_verified: false,
                actual_invoice_settled: false,
                financial_credit_created: false,
            };
            protocol::Material {
                statement: s.clone(),
                bundle_document: doc.clone(),
                reconciliation_document: csv.clone(),
            }
            .validate(a.environment)
            .map_err(bad)?;
            db::query("INSERT INTO proof_receipts(id,organization_id,environment,obligation_id,idempotency_hash,input_sha256,outcome_revision,issuer_public_key,issuer_key_id,statement,bundle_document,bundle_sha256,reconciliation_document,reconciliation_sha256,scenario,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)").bind(receipt_id).bind(a.org).bind(a.environment).bind(id).bind(key).bind(digest).bind(input.expected_revision).bind(public).bind(&s.issuer_key_id).bind(encode(&s)?).bind(doc).bind(&s.bundle_sha256).bind(csv).bind(&s.reconciliation_sha256).bind(input.scenario).bind(a.user).bind(a.key).bind(a.request).execute(&mut *c).await?;
            for f in bundle.facts {
                db::query("INSERT INTO proof_receipt_facts(organization_id,receipt_id,ordinal,source,source_reference,claim_type,trust_level,verifier_version,observed_at_epoch,observed_at_kind,document,document_sha256,independent_verification) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,false)").bind(a.org).bind(receipt_id).bind(f.ordinal as i32).bind(f.source).bind(f.source_reference).bind(f.claim_type).bind(f.trust_level).bind(f.verifier_version).bind(f.observed_at_epoch).bind(f.observed_at_kind).bind(f.document).bind(f.document_sha256).execute(&mut *c).await?;
            }
            event(c, a.org, receipt_id).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "evidence.receipt_requested",
                receipt_id,
                a.request,
                json!({"obligation_id":id,"actor_key_id":a.key,"as_of_only":true}),
            )
            .await?;
            let retained = row(c, a.org, receipt_id).await?;
            return Ok(Reply {
                status: StatusCode::ACCEPTED,
                body: json!({"receipt":view(c,&a,&retained,false).await?,"replayed":false}),
                cookie: None,
            });
        }
        if method == Method::GET {
            outcomes::view(c, &a, id).await?;
            let list=rows(c,a.org,id,"SELECT jsonb_build_object('id',id,'obligation_id',obligation_id,'state',state,'outcome_revision',outcome_revision,'issuer_key_id',issuer_key_id,'created_at',created_at)::text AS doc FROM proof_receipts WHERE organization_id=$1 AND obligation_id=$2 ORDER BY created_at DESC,id LIMIT 201").await?;
            return Ok(ok(json!({"receipts":list,"limit":201})));
        }
    }
    if rest == ["evidence", "receipts"] && method == Method::GET {
        let rows=db::query("SELECT id,obligation_id,state,outcome_revision,issuer_key_id,created_at::text AS created_at FROM proof_receipts WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 200").bind(a.org).fetch_all(c).await?;
        let mut list = vec![];
        for r in rows {
            list.push(json!({"id":r.try_get::<Uuid,_>("id")?,"obligation_id":r.try_get::<Uuid,_>("obligation_id")?,"state":r.try_get::<String,_>("state")?,"outcome_revision":r.try_get::<i64,_>("outcome_revision")?,"issuer_key_id":r.try_get::<String,_>("issuer_key_id")?,"created_at":r.try_get::<String,_>("created_at")?}));
        }
        return Ok(ok(json!({"receipts":list,"limit":200})));
    }
    if rest.len() >= 3 && rest[0] == "evidence" && rest[1] == "receipts" {
        let id = uid(rest[2])?;
        let r = row(c, a.org, id).await?;
        if method == Method::GET && (rest.len() == 3 || rest.get(3) == Some(&"export")) {
            return Ok(ok(json!({"receipt":view(c,&a,&r,rest.len()==4).await?})));
        }
        if rest.len() == 4 && rest[3] == "facts" && method == Method::GET {
            let facts=rows(c,a.org,id,"SELECT to_jsonb(f)::text AS doc FROM proof_receipt_facts f WHERE organization_id=$1 AND receipt_id=$2 ORDER BY ordinal LIMIT 1001").await?;
            let events=rows(c,a.org,id,"SELECT to_jsonb(e)::text AS doc FROM proof_receipt_events e WHERE organization_id=$1 AND receipt_id=$2 ORDER BY revision LIMIT 1001").await?;
            return Ok(ok(json!({"facts":facts,"events":events,"immutable":true})));
        }
        if rest.len() == 4 && rest[3] == "reconcile" && method == Method::POST {
            let _: Empty = parse(body)?;
            if r.try_get::<Option<String>, _>("signed_receipt")?.is_none()
                && r.try_get::<String, _>("state")? != "UNKNOWN"
            {
                return Err(conflict(
                    "lookup requires an unknown dispatched receipt; wait for issuance or inspect blocked authority",
                ));
            }
            db::query("UPDATE proof_receipts SET lookup_requested=true,next_due_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND signed_receipt IS NULL").bind(a.org).bind(id).execute(&mut *c).await?;
            return Ok(Reply {
                status: StatusCode::ACCEPTED,
                body: json!({"receipt_id":id,"lookup_only":true}),
                cookie: None,
            });
        }
    }
    Err(missing())
}
pub async fn tick(
    pool: &PgPool,
    config: &Config,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    run(pool, config, owner)
        .await
        .map_err(|_| "receipt fixture worker failed")
}
async fn run(pool: &PgPool, config: &Config, owner: Uuid) -> Result<()> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM proof_receipts WHERE environment=$1 AND (state IN ('PENDING','DISPATCHING') OR lookup_requested) AND next_due_at<=clock_timestamp() ORDER BY next_due_at,id LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some((org, id)) = candidate else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let r = row(&mut tx, org, id).await?;
    let due:bool=db::query_scalar("SELECT next_due_at<=clock_timestamp() FROM proof_receipts WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if !due {
        tx.commit().await?;
        return Ok(());
    }
    let state: String = r.try_get("state")?;
    if state == "DISPATCHING" {
        let live:bool=db::query_scalar("SELECT lease_until>clock_timestamp() FROM proof_receipts WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
        if live {
            tx.commit().await?;
            return Ok(());
        }
        phase(
            &mut tx,
            org,
            id,
            "UNKNOWN",
            "issuer_dispatch_lease_expired_lookup_only",
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    let lookup = r.try_get::<bool, _>("lookup_requested")?;
    if state != "PENDING" && !lookup {
        tx.commit().await?;
        return Ok(());
    }
    if !lookup {
        let authorized:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM organizations o JOIN iam_memberships m ON m.organization_id=o.id AND m.user_id=$2 JOIN iam_users u ON u.id=m.user_id WHERE o.id=$1 AND o.status='active' AND m.active AND m.role IN ('owner','admin','developer','operator','finance') AND u.email_verified AND u.mfa_cipher IS NOT NULL) AND ($3::uuid IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.organization_id=$1 AND k.id=$3 AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','outcomes:read','outcomes:write']))").bind(org).bind(r.try_get::<Uuid,_>("created_by")?).bind(r.try_get::<Option<Uuid>,_>("actor_key_id")?).fetch_one(&mut *tx).await?;
        if !authorized {
            phase(
                &mut tx,
                org,
                id,
                "BLOCKED_AUTHORITY",
                "creator_authority_changed_before_issuance",
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
    }
    let scenario: String = r.try_get("scenario")?;
    let s = statement(&r)?;
    let key: String = r.try_get("issuer_public_key")?;
    let material = protocol::Material {
        statement: s.clone(),
        bundle_document: r.try_get("bundle_document")?,
        reconciliation_document: r.try_get("reconciliation_document")?,
    };
    if !lookup {
        db::query("UPDATE proof_receipts SET state='DISPATCHING',result_code='issuer_dispatch_committed',dispatches=1,revision=revision+1,lease_owner=$1,lease_until=clock_timestamp()+interval '10 seconds',next_due_at=clock_timestamp()+interval '10 seconds' WHERE organization_id=$2 AND id=$3").bind(owner).bind(org).bind(id).execute(&mut *tx).await?;
        event(&mut tx, org, id).await?;
    } else {
        db::query("UPDATE proof_receipts SET lease_owner=$1,lease_until=clock_timestamp()+interval '10 seconds',lookup_requested=false,next_due_at=clock_timestamp()+interval '10 seconds' WHERE organization_id=$2 AND id=$3").bind(owner).bind(org).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if !lookup && scenario == "crash_after_dispatch" && config.faults_enabled {
        tracing::error!(event="receipt_fixture_crash_after_dispatch",receipt_id=%id,alert=true);
        std::process::exit(79);
    }
    // Issuer transport is outside SQL; it receives no customer asset key.
    let result = match azums_signer::client::Adapter::load(&config.environment) {
        Ok(adapter) => {
            if lookup {
                adapter.lookup_outcome_receipt(&s, &key).await
            } else if scenario == "issuer_unavailable" {
                Err("unknown_issuer_outcome")
            } else {
                let v = adapter.issue_outcome_receipt(&material, &key).await;
                if scenario == "commit_then_timeout" {
                    Err("simulated_receipt_ack_loss")
                } else {
                    v
                }
            }
        }
        Err(_) => Err("issuer_unavailable"),
    };
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let fenced:bool=db::query_scalar("SELECT lease_owner=$1 AND lease_until>clock_timestamp() AND signed_receipt IS NULL FROM proof_receipts WHERE organization_id=$2 AND id=$3").bind(owner).bind(org).bind(id).fetch_one(&mut *tx).await?;
    if fenced {
        match result {
            Ok(signed) => {
                signed.verify(&s, &key, &config.environment).map_err(bad)?;
                db::query("UPDATE proof_receipts SET signed_receipt=$1,state='ISSUED',result_code='issuer_signature_verified_as_of_only',revision=revision+1,lease_owner=NULL,lease_until=NULL,lookup_requested=false WHERE organization_id=$2 AND id=$3").bind(encode(&signed)?).bind(org).bind(id).execute(&mut *tx).await?;
                event(&mut tx, org, id).await?;
            }
            Err(_) => {
                phase(
                    &mut tx,
                    org,
                    id,
                    "UNKNOWN",
                    if lookup {
                        "issuer_lookup_inconclusive_no_resign"
                    } else {
                        "issuer_result_unknown_lookup_only"
                    },
                )
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}
