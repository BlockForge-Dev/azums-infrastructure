//! Immutable business declarations over current retained fixture evidence.
use super::checkout_model as units;
use super::outcome_model as model;
use super::*;
use db::postgres::PgRow;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Create {
    merchant_reference: String,
    kind: String,
    direction: String,
    asset_id: String,
    asset_version: String,
    destination_reference: String,
    amount_raw: String,
    deadline_epoch: i64,
    partial_policy: String,
    overpayment_policy: String,
    late_policy: String,
    require_ledger_ack: bool,
    checkout_order_id: Option<Uuid>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Allocation {
    source_kind: String,
    source_id: Uuid,
    amount_raw: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Allocate {
    allocations: Vec<Allocation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ack {
    expected_assertion_revision: i64,
    assessment_revision: i64,
    assessment_sha256: String,
    status: String,
    ledger_reference: String,
    statement: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dispute {
    expected_revision: i64,
    reason: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resolve {
    expected_revision: i64,
    resolution: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn text(v: &str, max: usize) -> Result<()> {
    if v.trim() != v
        || v.is_empty()
        || v.len() > max
        || !v.chars().all(|c| c.is_ascii() && !c.is_control())
    {
        return Err(bad("bounded printable text required"));
    }
    Ok(())
}
fn finance(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin" | "finance") {
        return Err(denied(
            "owner/admin/finance MFA session required; customer assertion is not independent proof",
        ));
    }
    Ok(())
}
async fn clock(c: &mut PgConnection) -> Result<i64> {
    db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
        .fetch_one(c)
        .await
        .map_err(Into::into)
}
async fn row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT * FROM outcome_obligations WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}

#[derive(Serialize)]
struct Source {
    kind: String,
    id: Uuid,
    network_id: String,
    asset_id: String,
    asset_version: String,
    destination_reference: String,
    amount_raw: String,
    state: String,
    first_retained_epoch: i64,
    source_revision: String,
    reference: Value,
    provenance: &'static str,
    native_chain_verified: bool,
    independent_chain_proof: bool,
}
async fn source(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    kind: &str,
    id: Uuid,
) -> Result<Source> {
    if kind == "payout" {
        let r=db::query("SELECT p.*,floor(extract(epoch FROM COALESCE((SELECT created_at FROM fixture_payout_chain f WHERE f.organization_id=p.organization_id AND f.payout_id=p.id),p.created_at)))::bigint AS first_epoch,EXISTS(SELECT 1 FROM fixture_cctp_transfers t WHERE t.organization_id=p.organization_id AND t.source_payout_id=p.id) AS cctp_burn FROM payouts p WHERE p.organization_id=$1 AND p.id=$2 AND p.environment=$3").bind(a.org).bind(id).bind(a.environment).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
        if r.try_get::<bool, _>("cctp_burn")? {
            return Err(bad(
                "a CCTP source burn is not an outbound recipient payment; native destination integration remains open",
            ));
        }
        let state: String = r.try_get("state")?;
        let evidence: Option<String> = r.try_get("evidence")?;
        let fact: Option<Value> = evidence
            .as_ref()
            .map(|v| serde_json::from_str(v).map_err(|_| internal()))
            .transpose()?;
        let revision: i64 = r.try_get("revision")?;
        let finalized = state == "chain_finalized_fixture"
            && r.try_get::<i32, _>("dispatch_attempts")? == 1
            && fact.as_ref().is_some_and(|f| {
                f["state"] == "chain_finalized_fixture"
                    && f["signed_sha256"].as_str()
                        == r.try_get::<Option<String>, _>("signed_sha256")
                            .ok()
                            .flatten()
                            .as_deref()
            });
        Ok(Source {
            kind: kind.into(),
            id,
            network_id: r.try_get("network_id")?,
            asset_id: r.try_get("asset_id")?,
            asset_version: r.try_get("asset_version")?,
            destination_reference: r.try_get("recipient_reference")?,
            amount_raw: r.try_get("amount_raw")?,
            state: if finalized {
                "finalized"
            } else if state == "unknown_outcome"
                || state == "action_required_fixture"
                || state == "chain_finalized_fixture"
            {
                "hold"
            } else if state == "failed_confirmed_fixture" || state == "expired_fixture" {
                "failed"
            } else {
                "pending"
            }
            .into(),
            first_retained_epoch: r.try_get("first_epoch")?,
            source_revision: revision.to_string(),
            reference: json!({"payout_state":state,"fixture_tx_id":r.try_get::<Option<String>,_>("fixture_tx_id")?,"signed_sha256":r.try_get::<Option<String>,_>("signed_sha256")?,"evidence_sha256":evidence.as_ref().map(|v|crypto::hash(v)),"retained_evidence":fact}),
            provenance: "azums_elapsed_clock_payout_fixture",
            native_chain_verified: false,
            independent_chain_proof: false,
        })
    } else if kind == "collection_movement" {
        let r=db::query("SELECT m.*,m.data::text AS data_json,m.source_evidence::text AS sources,floor(extract(epoch FROM m.created_at))::bigint AS first_epoch,m.updated_at::text AS source_revision,r.environment,r.destination_id,r.stream_id,r.observed_account,EXISTS(SELECT 1 FROM collection_events e WHERE e.organization_id=m.organization_id AND e.id=m.event_id AND e.movement_id=m.id) AS event_matches,EXISTS(SELECT 1 FROM collection_controls cc WHERE cc.organization_id=m.organization_id AND NOT cc.paused AND cc.last_error IS NULL) AS source_available FROM collection_movements m JOIN collection_registrations r ON r.organization_id=m.organization_id AND r.id=m.registration_id WHERE m.organization_id=$1 AND m.id=$2 AND r.environment=$3").bind(a.org).bind(id).bind(a.environment).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
        let data: Value =
            serde_json::from_str(&r.try_get::<String, _>("data_json")?).map_err(|_| internal())?;
        let evidence: Value =
            serde_json::from_str(&r.try_get::<String, _>("sources")?).map_err(|_| internal())?;
        let stream: Uuid = r.try_get("stream_id")?;
        let canonical = evidence.as_array().is_some_and(|v| {
            v.iter()
                .any(|s| s["stream_id"] == stream.to_string() && s["canonical"] == true)
        });
        let state: String = r.try_get("state")?;
        let network: String = r.try_get("network_id")?;
        let asset_id = data["asset_id"].as_str().ok_or_else(internal)?.to_owned();
        let asset_version = data["asset_version"]
            .as_str()
            .ok_or_else(internal)?
            .to_owned();
        let asset = azums_registry::asset(&asset_id, &asset_version).map_err(bad)?;
        let token = units::same_token(
            &network,
            data["token_identifier"].as_str().unwrap_or_default(),
            &asset.token_identifier,
        );
        let healthy = canonical
            && token
            && r.try_get::<bool, _>("source_available")?
            && data["observed_account"].as_str()
                == Some(r.try_get::<String, _>("observed_account")?.as_str());
        Ok(Source {
            kind: kind.into(),
            id,
            network_id: network,
            asset_id,
            asset_version,
            destination_reference: format!(
                "fixture_destination_{}",
                r.try_get::<Uuid, _>("destination_id")?.simple()
            ),
            amount_raw: data["amount_raw"].as_str().ok_or_else(internal)?.into(),
            state: if !healthy || state == "orphaned_fixture" || state == "evidence_conflict" {
                "hold"
            } else if state == "attributed_fixture" && r.try_get::<bool, _>("event_matches")? {
                "finalized"
            } else {
                "pending"
            }
            .into(),
            first_retained_epoch: r.try_get("first_epoch")?,
            source_revision: r.try_get("source_revision")?,
            reference: json!({"movement_state":state,"registration_id":r.try_get::<Option<Uuid>,_>("registration_id")?,"source_event_id":r.try_get::<Option<Uuid>,_>("event_id")?,"transfer":data,"sources":evidence,"canonical":canonical,"source_available":r.try_get::<bool,_>("source_available")?}),
            provenance: "azums_rpc_shaped_collection_fixture",
            native_chain_verified: false,
            independent_chain_proof: false,
        })
    } else {
        Err(bad(
            "retained collection_movement or payout source required",
        ))
    }
}
async fn event(c: &mut PgConnection, org: Uuid, id: Uuid, kind: &str) -> Result<()> {
    let r = row(c, org, id).await?;
    let payload = encode(
        &json!({"obligation_id":id,"revision":r.try_get::<i64,_>("revision")?,"assessment_revision":r.try_get::<i64,_>("assessment_revision")?,"assessment_sha256":r.try_get::<Option<String>,_>("assessment_sha256")?,"assessment":r.try_get::<Option<String>,_>("assessment")?,"summary":r.try_get::<Option<String>,_>("summary")?,"provenance":"local_outcome_projection","independent_chain_proof":false,"actual_invoice_settled":false}),
    )?;
    db::query("INSERT INTO outcome_events(id,organization_id,obligation_id,revision,event_type,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(Uuid::new_v4()).bind(org).bind(id).bind(r.try_get::<i64,_>("revision")?).bind(kind).bind(&payload).bind(crypto::hash(&payload)).execute(c).await?;
    Ok(())
}
async fn assess(c: &mut PgConnection, a: &signers::Actor<'_>, id: Uuid) -> Result<()> {
    let r = row(c, a.org, id).await?;
    let allocations=db::query("SELECT * FROM outcome_allocations WHERE organization_id=$1 AND obligation_id=$2 ORDER BY source_kind,source_id LIMIT 201").bind(a.org).bind(id).fetch_all(&mut *c).await?;
    if allocations.len() > 200 {
        return Err(bad("outcome allocation limit exceeded"));
    }
    if allocations.iter().any(|r| {
        r.try_get::<String, _>("source_kind")
            .is_ok_and(|v| v == "collection_movement")
    }) {
        collections::ensure_current(c, a.org, a.environment).await?;
    }
    let (mut finalized, mut pending, mut late) = ("0".to_owned(), "0".to_owned(), "0".to_owned());
    let (mut mismatches, mut holds, mut failed) = (0, 0, 0);
    let (mut observed_finalized, mut observed_pending, mut observed_holds) = (0, 0, 0);
    let mut facts = vec![];
    let deadline: i64 = r.try_get("deadline_epoch")?;
    for item in allocations {
        let kind: String = item.try_get("source_kind")?;
        let sid: Uuid = item.try_get("source_id")?;
        let mut s = source(c, a, &kind, sid).await?;
        let reserved:String=db::query_scalar("SELECT COALESCE(sum(amount_raw::numeric),0)::text FROM outcome_allocations WHERE organization_id=$1 AND source_kind=$2 AND source_id=$3").bind(a.org).bind(&kind).bind(sid).fetch_one(&mut *c).await?;
        let capacity_conflict = model::compare(&reserved, &s.amount_raw).is_gt();
        if capacity_conflict {
            s.reference["allocation_capacity_conflict"] =
                json!({"reserved_raw":reserved,"current_source_raw":s.amount_raw.clone()});
        }
        let amount: String = item.try_get("amount_raw")?;
        match s.state.as_str() {
            "finalized" => observed_finalized += 1,
            "hold" => observed_holds += 1,
            "pending" => observed_pending += 1,
            _ => {}
        }
        let incoming = r.try_get::<String, _>("direction")? == "incoming";
        let mut mismatch = if incoming != (kind == "collection_movement") {
            Some("wrong_direction")
        } else if s.network_id != r.try_get::<String, _>("network_id")?
            || s.asset_id != r.try_get::<String, _>("asset_id")?
            || s.asset_version != r.try_get::<String, _>("asset_version")?
        {
            Some("wrong_asset_or_network")
        } else if s.destination_reference != r.try_get::<String, _>("destination_reference")? {
            Some("wrong_recipient")
        } else {
            None
        };
        if capacity_conflict {
            mismatch = Some("source_capacity_conflict");
        }
        if let Some(checkout) = r.try_get::<Option<Uuid>, _>("checkout_order_id")? {
            let collection: Uuid = db::query_scalar(
                "SELECT collection_id FROM payment_orders WHERE organization_id=$1 AND id=$2",
            )
            .bind(a.org)
            .bind(checkout)
            .fetch_one(&mut *c)
            .await?;
            if s.reference["registration_id"] != collection.to_string() {
                mismatch = Some("wrong_checkout_collection");
            }
        }
        let class = if let Some(reason) = mismatch {
            mismatches += 1;
            reason
        } else if model::compare(&amount, &s.amount_raw).is_gt() || s.state == "hold" {
            holds += 1;
            "source_hold"
        } else if s.state == "failed" {
            failed += 1;
            "failed"
        } else if s.state != "finalized" {
            pending = units::add(&pending, &amount).map_err(bad)?;
            "pending"
        } else if s.first_retained_epoch > deadline {
            late = units::add(&late, &amount).map_err(bad)?;
            "late"
        } else {
            finalized = units::add(&finalized, &amount).map_err(bad)?;
            "finalized"
        };
        facts.push(json!({"allocation_id":item.try_get::<Uuid,_>("id")?,"amount_raw":amount,"classification":class,"source":s}));
    }
    let expired = clock(c).await? > deadline;
    let assessment = encode(
        &json!({"facts":facts,"deadline_epoch":deadline,"provenance":"retained_internal_fixtures","native_chain_verified":false,"independent_chain_proof":false}),
    )?;
    let hash = crypto::hash(&assessment);
    let changed = r
        .try_get::<Option<String>, _>("assessment_sha256")?
        .as_deref()
        != Some(&hash);
    let assessment_revision = r.try_get::<i64, _>("assessment_revision")? + i64::from(changed);
    let ack=db::query("SELECT id,assertion_revision,assessment_revision,assessment_sha256,status FROM outcome_acknowledgements WHERE organization_id=$1 AND obligation_id=$2 ORDER BY assertion_revision DESC LIMIT 1").bind(a.org).bind(id).fetch_optional(&mut *c).await?;
    let assertion_id = ack
        .as_ref()
        .map(|r| r.try_get::<Uuid, _>("id"))
        .transpose()?;
    let assertion_revision = ack
        .as_ref()
        .map(|r| r.try_get::<i64, _>("assertion_revision"))
        .transpose()?
        .unwrap_or(0);
    let ledger = if let Some(ack) = ack {
        if ack.try_get::<i64, _>("assessment_revision")? != assessment_revision
            || ack.try_get::<String, _>("assessment_sha256")? != hash
        {
            "STALE_CUSTOMER_ASSERTION"
        } else if ack.try_get::<String, _>("status")? == "accepted" {
            "ACKNOWLEDGED_CUSTOMER_ASSERTION"
        } else {
            "REJECTED_CUSTOMER_ASSERTION"
        }
    } else {
        "MISSING"
    };
    let disputed:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM outcome_disputes WHERE organization_id=$1 AND obligation_id=$2 AND status='open')").bind(a.org).bind(id).fetch_one(&mut *c).await?;
    let expected: String = r.try_get("amount_raw")?;
    let mut summary_value = serde_json::to_value(
        model::classify(model::Facts {
            expected: &expected,
            finalized: &finalized,
            pending: &pending,
            late: &late,
            observed_finalized,
            observed_pending,
            observed_holds,
            mismatches,
            holds,
            failed,
            expired,
            accept_partial: r.try_get::<String, _>("partial_policy")? == "accept_partial",
            accept_overpay: r.try_get::<String, _>("overpayment_policy")? == "accept",
            accept_late: r.try_get::<String, _>("late_policy")? == "accept",
            require_ack: r.try_get("require_ledger_ack")?,
            ledger,
            disputed,
        })
        .map_err(bad)?,
    )
    .map_err(|_| internal())?;
    summary_value["customer_assertion_id"] = json!(assertion_id);
    summary_value["assertion_revision"] = json!(assertion_revision);
    let summary = encode(&summary_value)?;
    if changed || r.try_get::<Option<String>, _>("summary")?.as_deref() != Some(&summary) {
        db::query("UPDATE outcome_obligations SET assessment=$1,assessment_sha256=$2,assessment_revision=$3,summary=$4,revision=revision+1,next_due_at=clock_timestamp()+interval '5 seconds' WHERE organization_id=$5 AND id=$6").bind(assessment).bind(hash).bind(assessment_revision).bind(summary).bind(a.org).bind(id).execute(&mut *c).await?;
        event(c, a.org, id, "outcome.assessed_fixture").await?;
    } else {
        db::query("UPDATE outcome_obligations SET next_due_at=clock_timestamp()+interval '5 seconds' WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(c).await?;
    }
    Ok(())
}
pub(super) async fn view(c: &mut PgConnection, a: &signers::Actor<'_>, id: Uuid) -> Result<Value> {
    assess(c, a, id).await?;
    let r = row(c, a.org, id).await?;
    let raw:String=db::query_scalar("SELECT (to_jsonb(o)-ARRAY['idempotency_hash','input_digest','next_due_at'])::text FROM outcome_obligations o WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).fetch_one(c).await?;
    let mut v: Value = serde_json::from_str(&raw).map_err(|_| internal())?;
    for k in ["assessment", "summary"] {
        v[k] = serde_json::from_str(&r.try_get::<String, _>(k)?).map_err(|_| internal())?;
    }
    v["fixture_only"] = json!(true);
    v["production_enabled"] = json!(false);
    Ok(v)
}
pub(super) async fn route(
    c: &mut PgConnection,
    config: &Config,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("outcome fixtures require development"));
    }
    if rest == ["obligations", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"retained_fixture_outcomes","source_kinds":["collection_movement","payout"],"allocation_limit":200,"allocation_batch_limit":20,"customer_assertions_are_chain_proof":false,"native_chain_verified":false,"actual_invoice_settled":false,"receipt_signing_enabled":true,"billing_enabled":false,"production_enabled":false}),
        ));
    }
    if rest == ["obligations"] && method == Method::POST {
        let input: Create = parse(body)?;
        text(&input.merchant_reference, 80)?;
        text(&input.destination_reference, 100)?;
        if !["order", "invoice", "payout_obligation"].contains(&input.kind.as_str())
            || !["incoming", "outgoing"].contains(&input.direction.as_str())
            || input.kind == "payout_obligation" && input.direction != "outgoing"
            || !["require_full", "accept_partial"].contains(&input.partial_policy.as_str())
            || !["review", "accept"].contains(&input.overpayment_policy.as_str())
            || !["review", "accept"].contains(&input.late_policy.as_str())
            || !input.destination_reference.starts_with("fixture_")
        {
            return Err(bad(
                "explicit fixture direction, destination and matching policies required",
            ));
        }
        let asset = azums_registry::asset(&input.asset_id, &input.asset_version).map_err(bad)?;
        azums_registry::to_decimal(&input.amount_raw, &asset).map_err(bad)?;
        model::positive(&input.amount_raw).map_err(bad)?;
        if input.deadline_epoch < 1 || input.deadline_epoch > clock(c).await? + 31_536_000 {
            return Err(bad("deadline must be a positive epoch within one year"));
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
        let digest = crypto::hash(&encode(&input)?);
        if let Some(r)=db::query("SELECT id,input_digest FROM outcome_obligations WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&key).fetch_optional(&mut *c).await? {if r.try_get::<String,_>("input_digest")?!=digest{return Err(conflict("key binds a different obligation"));}return Ok(ok(json!({"obligation":view(c,&a,r.try_get("id")?).await?,"replayed":true})));}
        let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM outcome_obligations WHERE organization_id=$1 AND merchant_reference=$2)").bind(a.org).bind(&input.merchant_reference).fetch_one(&mut *c).await?;
        if exists {
            return Err(conflict("merchant obligation reference already used"));
        }
        if let Some(checkout) = input.checkout_order_id {
            let p=db::query("SELECT p.amount_raw,p.asset_id,p.asset_version,p.environment,r.destination_id FROM payment_orders p JOIN collection_registrations r ON r.organization_id=p.organization_id AND r.id=p.collection_id WHERE p.organization_id=$1 AND p.id=$2").bind(a.org).bind(checkout).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
            if input.direction != "incoming"
                || p.try_get::<String, _>("environment")? != a.environment
                || p.try_get::<String, _>("amount_raw")? != input.amount_raw
                || p.try_get::<String, _>("asset_id")? != input.asset_id
                || p.try_get::<String, _>("asset_version")? != input.asset_version
                || input.destination_reference
                    != format!(
                        "fixture_destination_{}",
                        p.try_get::<Uuid, _>("destination_id")?.simple()
                    )
            {
                return Err(bad(
                    "checkout link must preserve its exact asset, destination and amount",
                ));
            }
            let used:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM outcome_obligations WHERE organization_id=$1 AND checkout_order_id=$2)").bind(a.org).bind(checkout).fetch_one(&mut *c).await?;
            if used {
                return Err(conflict("checkout already linked"));
            }
        }
        let id = Uuid::new_v4();
        db::query("INSERT INTO outcome_obligations(id,organization_id,environment,merchant_reference,kind,direction,asset_id,asset_version,network_id,destination_reference,amount_raw,deadline_epoch,partial_policy,overpayment_policy,late_policy,require_ledger_ack,checkout_order_id,idempotency_hash,input_digest,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22)").bind(id).bind(a.org).bind(a.environment).bind(input.merchant_reference).bind(input.kind).bind(input.direction).bind(input.asset_id).bind(input.asset_version).bind(asset.network_id).bind(input.destination_reference).bind(input.amount_raw).bind(input.deadline_epoch).bind(input.partial_policy).bind(input.overpayment_policy).bind(input.late_policy).bind(input.require_ledger_ack).bind(input.checkout_order_id).bind(key).bind(digest).bind(a.user).bind(a.key).bind(a.request).execute(&mut *c).await?;
        audit(
            c,
            Some(a.org),
            a.user,
            "outcome.created_fixture",
            id,
            a.request,
            json!({"actor_key_id":a.key,"actual_invoice_settled":false}),
        )
        .await?;
        return Ok(created(
            json!({"obligation":view(c,&a,id).await?,"replayed":false}),
        ));
    }
    if rest == ["obligations"] && method == Method::GET {
        let ids:Vec<Uuid>=db::query_scalar("SELECT id FROM outcome_obligations WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 100").bind(a.org).fetch_all(&mut *c).await?;
        let mut obligations = vec![];
        for id in ids {
            let r = row(c, a.org, id).await?;
            obligations.push(json!({"id":id,"merchant_reference":r.try_get::<String,_>("merchant_reference")?,"kind":r.try_get::<String,_>("kind")?,"asset_id":r.try_get::<String,_>("asset_id")?,"amount_raw":r.try_get::<String,_>("amount_raw")?,"requires_current_evaluation":true}));
        }
        return Ok(ok(json!({"obligations":obligations,"limit":100})));
    }
    let id = uid(rest.get(1).ok_or_else(missing)?)?;
    let current = row(c, a.org, id).await?;
    if rest.len() == 2 && method == Method::GET {
        return Ok(ok(json!({"obligation":view(c,&a,id).await?})));
    }
    match rest.get(2).copied() {
        Some("evaluate") if rest.len() == 3 && method == Method::POST => {
            let _: Empty = parse(body)?;
            Ok(ok(json!({"obligation":view(c,&a,id).await?})))
        }
        Some("allocations") if rest.len() == 3 && method == Method::POST => {
            let mut input: Allocate = parse(body)?;
            if input.allocations.is_empty() || input.allocations.len() > 20 {
                return Err(bad("one to twenty exact source allocations required"));
            }
            input
                .allocations
                .sort_by(|a, b| (&a.source_kind, a.source_id).cmp(&(&b.source_kind, b.source_id)));
            if input
                .allocations
                .windows(2)
                .any(|v| v[0].source_kind == v[1].source_kind && v[0].source_id == v[1].source_id)
            {
                return Err(bad("duplicate source in allocation request"));
            }
            for allocation in input.allocations {
                model::positive(&allocation.amount_raw).map_err(bad)?;
                let s = source(c, &a, &allocation.source_kind, allocation.source_id).await?;
                if let Some(old)=db::query_scalar::<_,String>("SELECT amount_raw FROM outcome_allocations WHERE organization_id=$1 AND obligation_id=$2 AND source_kind=$3 AND source_id=$4").bind(a.org).bind(id).bind(&allocation.source_kind).bind(allocation.source_id).fetch_optional(&mut *c).await?{if old!=allocation.amount_raw{return Err(conflict("allocation economics immutable"));}continue;}
                let used:String=db::query_scalar("SELECT COALESCE(sum(amount_raw::numeric),0)::text FROM outcome_allocations WHERE organization_id=$1 AND source_kind=$2 AND source_id=$3").bind(a.org).bind(&allocation.source_kind).bind(allocation.source_id).fetch_one(&mut *c).await?;
                if model::compare(
                    &units::add(&used, &allocation.amount_raw).map_err(bad)?,
                    &s.amount_raw,
                )
                .is_gt()
                {
                    return Err(conflict(
                        "source raw units already allocated; no double counting",
                    ));
                }
                let count:i64=db::query_scalar("SELECT count(*) FROM outcome_allocations WHERE organization_id=$1 AND obligation_id=$2").bind(a.org).bind(id).fetch_one(&mut *c).await?;
                if count >= 200 {
                    return Err(bad("allocation limit reached"));
                }
                let snapshot = encode(&s)?;
                db::query("INSERT INTO outcome_allocations(id,organization_id,obligation_id,source_kind,source_id,amount_raw,source_snapshot,source_snapshot_sha256,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(Uuid::new_v4()).bind(a.org).bind(id).bind(allocation.source_kind).bind(allocation.source_id).bind(allocation.amount_raw).bind(&snapshot).bind(crypto::hash(&snapshot)).bind(a.user).bind(a.key).bind(a.request).execute(&mut *c).await?;
            }
            audit(
                c,
                Some(a.org),
                a.user,
                "outcome.allocated_fixture",
                id,
                a.request,
                json!({"actor_key_id":a.key}),
            )
            .await?;
            Ok(ok(json!({"obligation":view(c,&a,id).await?})))
        }
        Some("acknowledgements") if rest.len() == 3 && method == Method::POST => {
            finance(&a)?;
            let input: Ack = parse(body)?;
            text(&input.ledger_reference, 80)?;
            text(&input.statement, 240)?;
            if !["accepted", "rejected"].contains(&input.status.as_str()) {
                return Err(bad("customer accepted/rejected assertion required"));
            }
            assess(c, &a, id).await?;
            let r = row(c, a.org, id).await?;
            if r.try_get::<i64, _>("assessment_revision")? != input.assessment_revision
                || r.try_get::<String, _>("assessment_sha256")? != input.assessment_sha256
            {
                return Err(conflict(
                    "assessment changed; inspect fresh source evidence",
                ));
            }
            let latest=db::query("SELECT assertion_revision,assessment_revision,assessment_sha256,status,ledger_reference,statement FROM outcome_acknowledgements WHERE organization_id=$1 AND obligation_id=$2 ORDER BY assertion_revision DESC LIMIT 1").bind(a.org).bind(id).fetch_optional(&mut *c).await?;
            let previous = latest
                .as_ref()
                .map(|r| r.try_get::<i64, _>("assertion_revision"))
                .transpose()?
                .unwrap_or(0);
            if let Some(old) = latest.as_ref()
                && old.try_get::<i64, _>("assessment_revision")? == input.assessment_revision
                && old.try_get::<String, _>("assessment_sha256")? == input.assessment_sha256
                && old.try_get::<String, _>("status")? == input.status
                && old.try_get::<String, _>("ledger_reference")? == input.ledger_reference
                && old.try_get::<String, _>("statement")? == input.statement
                && input.expected_assertion_revision.checked_add(1) == Some(previous)
            {
                return Ok(ok(
                    json!({"obligation":view(c,&a,id).await?,"replayed":true}),
                ));
            }
            if previous != input.expected_assertion_revision {
                return Err(conflict(
                    "customer assertion changed; inspect its current revision",
                ));
            }
            db::query("INSERT INTO outcome_acknowledgements(id,organization_id,obligation_id,assertion_revision,assessment_revision,assessment_sha256,status,ledger_reference,statement,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(Uuid::new_v4()).bind(a.org).bind(id).bind(previous+1).bind(input.assessment_revision).bind(input.assessment_sha256).bind(input.status).bind(input.ledger_reference).bind(input.statement).bind(a.user).bind(a.request).execute(&mut *c).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "outcome.customer_asserted",
                id,
                a.request,
                json!({"independent_chain_proof":false}),
            )
            .await?;
            Ok(created(
                json!({"obligation":view(c,&a,id).await?,"replayed":false}),
            ))
        }
        Some("disputes") if rest.len() == 3 && method == Method::POST => {
            finance(&a)?;
            let input: Dispute = parse(body)?;
            text(&input.reason, 240)?;
            if current.try_get::<i64, _>("revision")? != input.expected_revision {
                return Err(conflict("obligation revision changed"));
            }
            let open:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM outcome_disputes WHERE organization_id=$1 AND obligation_id=$2 AND status='open')").bind(a.org).bind(id).fetch_one(&mut *c).await?;
            if open {
                return Err(conflict("an open dispute already exists"));
            }
            let dispute = Uuid::new_v4();
            db::query("INSERT INTO outcome_disputes(id,organization_id,obligation_id,reason,opened_by,request_id) VALUES($1,$2,$3,$4,$5,$6)").bind(dispute).bind(a.org).bind(id).bind(input.reason).bind(a.user).bind(a.request).execute(&mut *c).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "outcome.dispute_opened",
                id,
                a.request,
                json!({"dispute_id":dispute}),
            )
            .await?;
            Ok(created(
                json!({"dispute_id":dispute,"obligation":view(c,&a,id).await?}),
            ))
        }
        Some("disputes") if rest.len() == 5 && rest[4] == "resolve" && method == Method::POST => {
            finance(&a)?;
            let input: Resolve = parse(body)?;
            text(&input.resolution, 240)?;
            let dispute = uid(rest[3])?;
            let changed=db::query("UPDATE outcome_disputes SET status='resolved',resolution=$1,resolved_by=$2,resolved_at=clock_timestamp(),revision=revision+1 WHERE organization_id=$3 AND obligation_id=$4 AND id=$5 AND status='open' AND revision=$6").bind(input.resolution).bind(a.user).bind(a.org).bind(id).bind(dispute).bind(input.expected_revision).execute(&mut *c).await?.rows_affected();
            if changed != 1 {
                return Err(conflict("dispute not open at this revision"));
            }
            audit(
                c,
                Some(a.org),
                a.user,
                "outcome.dispute_resolved",
                id,
                a.request,
                json!({"dispute_id":dispute,"chain_fact_created":false}),
            )
            .await?;
            Ok(ok(json!({"obligation":view(c,&a,id).await?})))
        }
        Some(resource @ ("allocations" | "acknowledgements" | "disputes" | "events"))
            if rest.len() == 3 && method == Method::GET =>
        {
            let table = match resource {
                "allocations" => "outcome_allocations",
                "acknowledgements" => "outcome_acknowledgements",
                "disputes" => "outcome_disputes",
                _ => "outcome_events",
            };
            let order = match resource {
                "events" => "revision DESC",
                "acknowledgements" => "assertion_revision DESC",
                "disputes" => "opened_at DESC",
                _ => "created_at DESC",
            };
            let rows:Vec<String>=db::query_scalar(&format!("SELECT to_jsonb(t)::text FROM {table} t WHERE organization_id=$1 AND obligation_id=$2 ORDER BY {order},id LIMIT 1000")).bind(a.org).bind(id).fetch_all(c).await?;
            let mut rows: Vec<Value> = rows
                .iter()
                .map(|v| serde_json::from_str(v).map_err(|_| internal()))
                .collect::<Result<_>>()?;
            if resource == "acknowledgements" {
                for row in &mut rows {
                    row["provenance"] = json!("authenticated_customer_assertion");
                    row["independent_chain_proof"] = json!(false);
                    row["verified_erp_delivery"] = json!(false);
                }
            }
            Ok(ok(json!({resource:rows,"limit":1000})))
        }
        _ => {
            let _ = config;
            Err(missing())
        }
    }
}
pub async fn tick(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    async {
        let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM outcome_obligations WHERE environment=$1 AND next_due_at<=clock_timestamp() ORDER BY next_due_at,id LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
        if let Some((org,id))=candidate {
            let mut tx=pool.begin().await?;let user:Uuid=db::query_scalar("SELECT created_by FROM outcome_obligations WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
            db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE").bind(org).execute(&mut *tx).await?;
            let due:bool=db::query_scalar("SELECT next_due_at<=clock_timestamp() FROM outcome_obligations WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
            if due {assess(&mut tx,&signers::Actor{org,user,key:None,role:"worker_projection",request:Uuid::new_v4(),environment:&config.environment},id).await?;}
            tx.commit().await?;
        }Ok::<(),Error>(())
    }.await.map_err(|_|"outcome fixture projection failed")
}
