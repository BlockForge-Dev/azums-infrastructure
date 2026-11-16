//! Operator cases orchestrate existing lookup/replay commands. No new asset attempt.
use super::recovery_model as model;
use super::*;
use db::postgres::PgRow;
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Create {
    subject_kind: String,
    subject_id: Uuid,
    reason: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    expected_revision: i64,
    action: String,
    note: String,
    assigned_to: Option<Uuid>,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn text(v: &str, max: usize) -> Result<()> {
    if v.is_empty()
        || v.trim() != v
        || v.len() > max
        || !v.chars().all(|c| c.is_ascii() && !c.is_control())
    {
        return Err(bad("bounded printable note required"));
    }
    Ok(())
}
fn manage(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some()
        || !matches!(
            a.role,
            "owner" | "admin" | "developer" | "operator" | "finance"
        )
    {
        return Err(denied("recovery changes require an authorized MFA human"));
    }
    Ok(())
}
async fn row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT * FROM recovery_cases WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
async fn json_row(c: &mut PgConnection, org: Uuid, id: Uuid, sql: &str) -> Result<Value> {
    let s: Option<String> = db::query_scalar(sql)
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?;
    serde_json::from_str(&s.ok_or_else(missing)?).map_err(|_| internal())
}
fn payout_proven(p: &Value) -> bool {
    let state = p["state"].as_str().unwrap_or_default();
    let e = p["evidence"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok());
    if state == "expired_fixture" {
        return p["dispatch_attempts"] == 0 && p["reservation_held"] == false;
    }
    matches!(
        state,
        "chain_finalized_fixture" | "failed_confirmed_fixture"
    ) && p["dispatch_attempts"] == 1
        && p["reservation_held"] == false
        && e.as_ref().is_some_and(|e| {
            e["state"] == state
                && e["signed_sha256"] == p["signed_sha256"]
                && p["signed_sha256"].is_string()
        })
}
async fn payout(c: &mut PgConnection, a: &signers::Actor<'_>, id: Uuid) -> Result<Value> {
    let p=json_row(c,a.org,id,"SELECT jsonb_build_object('id',id,'environment',environment,'state',state,'result_code',result_code,'revision',revision,'amount_raw',amount_raw,'asset_id',asset_id,'asset_version',asset_version,'network_id',network_id,'reservation_held',reservation_held,'dispatch_attempts',dispatch_attempts,'signed_sha256',signed_sha256,'fixture_tx_id',fixture_tx_id,'evidence',evidence)::text FROM payouts WHERE organization_id=$1 AND id=$2").await?;
    if p["environment"] != a.environment {
        return Err(missing());
    }
    Ok(p)
}
async fn observe(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    kind: &str,
    id: Uuid,
) -> Result<Value> {
    let prefix = format!("/v1/organizations/{}", a.org);
    let (source, state, proven, lookup, replay, links) = match kind {
        "payout" => {
            let p = payout(c, a, id).await?;
            let s = p["state"].as_str().ok_or_else(internal)?.to_owned();
            let proven = payout_proven(&p);
            let lookup = matches!(
                s.as_str(),
                "unknown_outcome"
                    | "submitted_fixture"
                    | "chain_confirmed_fixture"
                    | "chain_finalized_fixture"
                    | "action_required_fixture"
            );
            (
                p,
                s,
                proven,
                lookup,
                false,
                vec![
                    format!("{prefix}/payouts/{id}"),
                    format!("{prefix}/payouts/{id}/events"),
                ],
            )
        }
        "sweep" => {
            let s=json_row(c,a.org,id,"SELECT jsonb_build_object('id',id,'state',state,'rule_revision',rule_revision,'payout_id',payout_id,'amount_raw',amount_raw::text,'asset_id',asset_id,'plan_sha256',plan_sha256,'plan',plan)::text FROM fixture_sweep_proposals WHERE organization_id=$1 AND id=$2").await?;
            let mut source = json!({"proposal":s});
            let mut proven = source["proposal"]["state"] == "released"
                && source["proposal"]["payout_id"].is_null();
            let mut lookup = false;
            if let Some(p) = source["proposal"]["payout_id"].as_str() {
                let p = payout(c, a, uid(p)?).await?;
                proven = matches!(
                    source["proposal"]["state"].as_str(),
                    Some("settled" | "released")
                ) && payout_proven(&p);
                lookup = matches!(
                    p["state"].as_str(),
                    Some(
                        "unknown_outcome"
                            | "submitted_fixture"
                            | "chain_confirmed_fixture"
                            | "chain_finalized_fixture"
                            | "action_required_fixture"
                    )
                );
                source["payout"] = p;
            }
            let state = source["proposal"]["state"]
                .as_str()
                .ok_or_else(internal)?
                .to_owned();
            (
                source,
                state,
                proven,
                lookup,
                false,
                vec![
                    format!("{prefix}/treasury/proposals"),
                    format!("{prefix}/treasury/events"),
                ],
            )
        }
        "cctp" => {
            let t=json_row(c,a.org,id,"SELECT jsonb_build_object('id',id,'environment',environment,'phase',phase,'revision',revision,'source_payout_id',source_payout_id,'mint_dispatches',mint_dispatches,'mint_identity',mint_identity,'mint_evidence',mint_evidence,'mint_evidence_sha256',mint_evidence_sha256,'attestation_sha256',attestation_sha256)::text FROM fixture_cctp_transfers WHERE organization_id=$1 AND id=$2").await?;
            if t["environment"] != a.environment {
                return Err(missing());
            }
            let p = payout(
                c,
                a,
                uid(t["source_payout_id"].as_str().ok_or_else(internal)?)?,
            )
            .await?;
            let state = t["phase"].as_str().ok_or_else(internal)?.to_owned();
            let complete = p["state"] == "chain_finalized_fixture"
                && payout_proven(&p)
                && state == "DESTINATION_VERIFIED"
                && t["mint_dispatches"] == 1
                && t["mint_evidence"]
                    .as_str()
                    .is_some_and(|v| t["mint_evidence_sha256"] == crypto::hash(v));
            let failed = p["state"] == "failed_confirmed_fixture"
                && payout_proven(&p)
                && t["mint_dispatches"] == 0;
            (
                json!({"transfer":t,"source_payout":p}),
                state,
                complete || failed,
                true,
                false,
                vec![
                    format!("{prefix}/crosschain-intents/{id}"),
                    format!("{prefix}/crosschain-intents/{id}/events"),
                ],
            )
        }
        "receipt" => {
            let p=json_row(c,a.org,id,"SELECT jsonb_build_object('id',id,'environment',environment,'state',state,'revision',revision,'dispatches',dispatches,'statement',statement,'issuer_public_key',issuer_public_key,'signed_receipt',signed_receipt,'bundle_sha256',bundle_sha256)::text FROM proof_receipts WHERE organization_id=$1 AND id=$2").await?;
            if p["environment"] != a.environment {
                return Err(missing());
            }
            let state = p["state"].as_str().ok_or_else(internal)?.to_owned();
            let valid = p["signed_receipt"]
                .as_str()
                .and_then(|v| serde_json::from_str::<azums_signer::evidence::Signed>(v).ok())
                .zip(p["statement"].as_str().and_then(|v| {
                    serde_json::from_str::<azums_signer::evidence::Statement>(v).ok()
                }))
                .is_some_and(|(sig, s)| {
                    sig.verify(
                        &s,
                        p["issuer_public_key"].as_str().unwrap_or_default(),
                        a.environment,
                    )
                    .is_ok()
                });
            let lookup = state == "UNKNOWN";
            let proven = state == "ISSUED" && valid;
            (
                p,
                state,
                proven,
                lookup,
                false,
                vec![
                    format!("{prefix}/evidence/receipts/{id}/export"),
                    format!("{prefix}/evidence/receipts/{id}/facts"),
                ],
            )
        }
        "webhook" => {
            let p=json_row(c,a.org,id,"SELECT jsonb_build_object('id',d.id,'environment',e.environment,'state',d.state,'revision',d.revision,'attempts',d.attempts,'endpoint_id',d.endpoint_id,'event_id',d.event_id,'endpoint_enabled',e.enabled,'payload_sha256',f.payload_sha256,'receiver_effect_count',r.effect_count,'receiver_sha256',r.payload_sha256)::text FROM webhook_deliveries d JOIN webhook_endpoints e ON e.organization_id=d.organization_id AND e.id=d.endpoint_id JOIN fixture_webhook_events f ON f.organization_id=d.organization_id AND f.id=d.event_id LEFT JOIN webhook_fixture_receipts r ON r.organization_id=d.organization_id AND r.endpoint_id=d.endpoint_id AND r.event_id=d.event_id WHERE d.organization_id=$1 AND d.id=$2").await?;
            if p["environment"] != a.environment {
                return Err(missing());
            }
            let state = p["state"].as_str().ok_or_else(internal)?.to_owned();
            let proven = state == "delivered"
                && p["receiver_effect_count"] == 1
                && p["receiver_sha256"] == p["payload_sha256"];
            let replay = state == "dead_letter" && p["endpoint_enabled"] == true;
            (
                p,
                state,
                proven,
                false,
                replay,
                vec![format!("{prefix}/webhooks/deliveries/{id}")],
            )
        }
        "solana_stream" | "base_stream" => {
            let table = if kind == "solana_stream" {
                "solana_fixture_streams"
            } else {
                "base_fixture_streams"
            };
            let p=json_row(c,a.org,id,&format!("SELECT (to_jsonb(s)-ARRAY['created_by','request_id','created_at','updated_at'])::text FROM {table} s WHERE organization_id=$1 AND id=$2")).await?;
            if p["environment"] != a.environment {
                return Err(missing());
            }
            let healthy = p["last_error"].is_null()
                && p["paused"] == false
                && p["revision"].as_i64().is_some_and(|v| v > 0);
            let state = if healthy {
                "INDEXER_CURRENT_FIXTURE"
            } else {
                "INDEXER_ACTION_REQUIRED"
            }
            .to_owned();
            let route = if kind == "solana_stream" {
                "solana-indexer"
            } else {
                "base-indexer"
            };
            (
                p,
                state,
                healthy,
                false,
                false,
                vec![
                    format!("{prefix}/{route}/streams/{id}"),
                    format!("{prefix}/{route}/streams/{id}/pages"),
                ],
            )
        }
        "obligation" => {
            let p = outcomes::view(c, a, id).await?;
            let state = p["summary"]["business_state"]
                .as_str()
                .ok_or_else(internal)?
                .to_owned();
            let proven = matches!(
                state.as_str(),
                "FULFILLED_FIXTURE" | "PARTIALLY_FULFILLED_FIXTURE"
            ) && p["summary"]["disputed"] == false;
            (
                p,
                state,
                proven,
                false,
                false,
                vec![
                    format!("{prefix}/obligations/{id}"),
                    format!("{prefix}/obligations/{id}/events"),
                    format!("{prefix}/obligations/{id}/receipts"),
                ],
            )
        }
        _ => return Err(bad("supported recovery subject required")),
    };
    let result = json!({"subject_kind":kind,"subject_id":id,"environment":a.environment,"state":state,"classification":model::classification(&state,proven),"can_resolve":model::can_resolve(&state,proven),"lookup_allowed":lookup,"replay_allowed":replay,"evidence_links":links,"source":source,"trust_level":"INTERNAL_SIMULATION_OR_CUSTOMER_ASSERTION","case_changes_financial_truth":false,"native_chain_verified":false,"actual_erp_delivery_verified":false,"actual_invoice_settled":false,"production_enabled":false});
    if encode(&result)?.len() > 131072 {
        return Err(bad(
            "complete source snapshot exceeds 128 KiB; no truncated case evidence stored",
        ));
    }
    Ok(result)
}
async fn event(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    r: &PgRow,
    kind: &str,
    note: &str,
) -> Result<()> {
    let payload = encode(
        &json!({"case_id":r.try_get::<Uuid,_>("id")?,"revision":r.try_get::<i64,_>("revision")?,"state":r.try_get::<String,_>("state")?,"assigned_to":r.try_get::<Uuid,_>("assigned_to")?,"event_type":kind,"note":note,"actor_id":a.user,"snapshot_sha256":r.try_get::<String,_>("latest_sha256")?,"snapshot":serde_json::from_str::<Value>(&r.try_get::<String,_>("latest_snapshot")?).map_err(|_|internal())?,"case_changes_financial_truth":false}),
    )?;
    db::query("INSERT INTO recovery_case_events(id,organization_id,case_id,revision,event_type,actor_id,request_id,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(Uuid::new_v4()).bind(a.org).bind(r.try_get::<Uuid,_>("id")?).bind(r.try_get::<i64,_>("revision")?).bind(kind).bind(a.user).bind(a.request).bind(&payload).bind(crypto::hash(&payload)).execute(c).await?;
    Ok(())
}
fn view(r: &PgRow) -> Result<Value> {
    Ok(
        json!({"id":r.try_get::<Uuid,_>("id")?,"environment":r.try_get::<String,_>("environment")?,"subject_kind":r.try_get::<String,_>("subject_kind")?,"subject_id":r.try_get::<Uuid,_>("subject_id")?,"reason":r.try_get::<String,_>("reason")?,"created_by":r.try_get::<Uuid,_>("created_by")?,"assigned_to":r.try_get::<Uuid,_>("assigned_to")?,"state":r.try_get::<String,_>("state")?,"revision":r.try_get::<i64,_>("revision")?,"initial_snapshot":serde_json::from_str::<Value>(&r.try_get::<String,_>("initial_snapshot")?).map_err(|_|internal())?,"initial_sha256":r.try_get::<String,_>("initial_sha256")?,"latest_snapshot":serde_json::from_str::<Value>(&r.try_get::<String,_>("latest_snapshot")?).map_err(|_|internal())?,"latest_sha256":r.try_get::<String,_>("latest_sha256")?,"resolution":r.try_get::<Option<String>,_>("resolution")?,"requires_current_observation":true,"case_changes_financial_truth":false}),
    )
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
        return Err(denied("local recovery fixtures only"));
    }
    if rest == ["recovery", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"local_recovery_cases","subject_kinds":["payout","sweep","cctp","receipt","webhook","solana_stream","base_stream","obligation"],"human_changes_only":true,"original_identity_lookup_only":true,"case_changes_financial_truth":false,"automatic_resubmission":false,"native_chain_verified":false,"actual_erp_delivery_verified":false,"production_enabled":false}),
        ));
    }
    if rest == ["recovery", "cases"] {
        if method == Method::GET {
            let rows=db::query("SELECT id,subject_kind,subject_id,state,revision,assigned_to,reason FROM recovery_cases WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 200").bind(a.org).fetch_all(c).await?;
            let mut list = vec![];
            for r in rows {
                list.push(json!({"id":r.try_get::<Uuid,_>("id")?,"subject_kind":r.try_get::<String,_>("subject_kind")?,"subject_id":r.try_get::<Uuid,_>("subject_id")?,"state":r.try_get::<String,_>("state")?,"revision":r.try_get::<i64,_>("revision")?,"assigned_to":r.try_get::<Uuid,_>("assigned_to")?,"reason":r.try_get::<String,_>("reason")?}));
            }
            return Ok(ok(
                json!({"cases":list,"limit":200,"requires_current_observation":true}),
            ));
        }
        if method == Method::POST {
            manage(&a)?;
            let v: Create = parse(body)?;
            text(&v.reason, 240)?;
            let key = headers
                .get("idempotency-key")
                .and_then(|h| h.to_str().ok())
                .filter(|k| {
                    (8..=80).contains(&k.len())
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                })
                .ok_or_else(|| bad("safe Idempotency-Key required"))?;
            let digest = crypto::hash(&encode(&v)?);
            if let Some(r) = db::query(
                "SELECT * FROM recovery_cases WHERE organization_id=$1 AND idempotency_hash=$2",
            )
            .bind(a.org)
            .bind(crypto::hash(key))
            .fetch_optional(&mut *c)
            .await?
            {
                if r.try_get::<String, _>("input_sha256")? != digest {
                    return Err(conflict("case key binds a different subject or reason"));
                }
                return Ok(ok(json!({"case":view(&r)?,"replayed":true})));
            }
            let snapshot = encode(&observe(c, &a, &v.subject_kind, v.subject_id).await?)?;
            let id = Uuid::new_v4();
            db::query("INSERT INTO recovery_cases(id,organization_id,environment,subject_kind,subject_id,reason,idempotency_hash,input_sha256,created_by,assigned_to,request_id,initial_snapshot,initial_sha256,latest_snapshot,latest_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$9,$10,$11,$12,$11,$12)").bind(id).bind(a.org).bind(a.environment).bind(v.subject_kind).bind(v.subject_id).bind(v.reason).bind(crypto::hash(key)).bind(digest).bind(a.user).bind(a.request).bind(&snapshot).bind(crypto::hash(&snapshot)).execute(&mut *c).await?;
            let r = row(c, a.org, id).await?;
            event(
                c,
                &a,
                &r,
                "opened",
                "Original evidence retained; no financial action",
            )
            .await?;
            return Ok(Reply {
                status: StatusCode::CREATED,
                body: json!({"case":view(&r)?,"replayed":false}),
                cookie: None,
            });
        }
    }
    if rest.len() >= 3 && rest[..2] == ["recovery", "cases"] {
        let id = uid(rest[2])?;
        let r = row(c, a.org, id).await?;
        if method == Method::GET && rest.len() == 3 {
            let mut v = view(&r)?;
            v["current_observation"] = observe(
                c,
                &a,
                r.try_get::<String, _>("subject_kind")?.as_str(),
                r.try_get("subject_id")?,
            )
            .await?;
            v["snapshot_changed"] = json!(
                crypto::hash(&encode(&v["current_observation"])?)
                    != r.try_get::<String, _>("latest_sha256")?
            );
            v["resolution_currentness"] = json!(if v["state"] == "RESOLVED_FIXTURE"
                && v["snapshot_changed"] == true
            {
                "SOURCE_CHANGED_NEW_CASE_REQUIRED"
            } else {
                "RECORDED_SNAPSHOT_ONLY"
            });
            return Ok(ok(json!({"case":v})));
        }
        if method == Method::GET && rest.len() == 4 && rest[3] == "events" {
            let (count,bytes): (i64,i64) = db::query_as(
                "SELECT count(*)::bigint,COALESCE(sum(octet_length(payload)),0)::bigint FROM recovery_case_events WHERE organization_id=$1 AND case_id=$2",
            )
            .bind(a.org)
            .bind(id)
            .fetch_one(&mut *c)
            .await?;
            if count > 1000 || bytes > 1048576 {
                return Err(bad("complete recovery timeline exceeds export bound"));
            }
            let rows=db::query("SELECT revision,event_type,actor_id,payload,payload_sha256 FROM recovery_case_events WHERE organization_id=$1 AND case_id=$2 ORDER BY revision").bind(a.org).bind(id).fetch_all(c).await?;
            let mut events = vec![];
            for r in rows {
                events.push(json!({"revision":r.try_get::<i64,_>("revision")?,"event_type":r.try_get::<String,_>("event_type")?,"actor_id":r.try_get::<Uuid,_>("actor_id")?,"payload":r.try_get::<String,_>("payload")?,"payload_sha256":r.try_get::<String,_>("payload_sha256")?}));
            }
            return Ok(ok(json!({"events":events,"immutable":true})));
        }
        if method == Method::POST && rest.len() == 4 && rest[3] == "actions" {
            manage(&a)?;
            let v: Action = parse(body)?;
            text(&v.note, 240)?;
            if r.try_get::<i64, _>("revision")? != v.expected_revision {
                return Err(conflict("case changed; inspect current evidence"));
            }
            let state: String = r.try_get("state")?;
            if state == "RESOLVED_FIXTURE" {
                return Err(conflict(
                    "resolved case is retained; open a new case for later evidence",
                ));
            }
            let kind: String = r.try_get("subject_kind")?;
            let subject: Uuid = r.try_get("subject_id")?;
            let current = observe(c, &a, &kind, subject).await?;
            let mut next = state;
            let mut owner: Uuid = r.try_get("assigned_to")?;
            let mut resolution: Option<String> = None;
            match v.action.as_str() {
                "refresh" | "note" => {}
                "assign" => {
                    owner = v.assigned_to.ok_or_else(|| bad("assigned_to required"))?;
                    let eligible:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND m.role IN ('owner','admin','developer','operator','finance') AND u.email_verified AND u.mfa_cipher IS NOT NULL)").bind(a.org).bind(owner).fetch_one(&mut *c).await?;
                    if !eligible {
                        return Err(denied("assignee must be an active authorized MFA member"));
                    }
                }
                "escalate" => next = "ESCALATED".into(),
                "resolve" => {
                    if current["can_resolve"] != true {
                        return Err(conflict(
                            "uncertain or unproven source cannot be resolved; retain holds and escalate",
                        ));
                    }
                    next = "RESOLVED_FIXTURE".into();
                    resolution = Some(v.note.clone());
                }
                "lookup" => {
                    if current["lookup_allowed"] != true {
                        return Err(conflict("source has no safe original-identity lookup now"));
                    }
                    let payment = matches!(kind.as_str(), "payout" | "sweep" | "cctp");
                    if !permissions(a.role).contains(&if payment {
                        "payouts:write"
                    } else {
                        "outcomes:write"
                    }) {
                        return Err(denied("source lookup permission required"));
                    }
                    match kind.as_str() {
                        "payout" => {
                            payouts::route(
                                c,
                                config,
                                actor(&a),
                                &Method::POST,
                                &["payouts", &subject.to_string(), "reconcile"],
                                headers,
                                json!({}),
                            )
                            .await?;
                        }
                        "sweep" => {
                            let p = current["source"]["payout"]["id"]
                                .as_str()
                                .ok_or_else(internal)?;
                            payouts::route(
                                c,
                                config,
                                actor(&a),
                                &Method::POST,
                                &["payouts", p, "reconcile"],
                                headers,
                                json!({}),
                            )
                            .await?;
                        }
                        "cctp" => {
                            crosschain::route(
                                c,
                                config,
                                actor(&a),
                                &Method::POST,
                                &["crosschain-intents", &subject.to_string(), "reconcile"],
                                headers,
                                json!({}),
                            )
                            .await?;
                        }
                        "receipt" => {
                            evidence::route(
                                c,
                                config,
                                actor(&a),
                                &Method::POST,
                                &["evidence", "receipts", &subject.to_string(), "reconcile"],
                                headers,
                                json!({}),
                            )
                            .await?;
                        }
                        _ => return Err(bad("lookup not supported for subject")),
                    }
                }
                "replay" => {
                    if current["replay_allowed"] != true
                        || !permissions(a.role).contains(&"webhooks:write")
                    {
                        return Err(denied(
                            "only an enabled dead-letter delivery can replay with webhook authority",
                        ));
                    }
                    collections::route(
                        c,
                        config,
                        actor(&a),
                        &Method::POST,
                        &["webhooks", "deliveries", &subject.to_string(), "replay"],
                        headers,
                        json!({"expected_revision":current["source"]["revision"]}),
                    )
                    .await?;
                }
                _ => {
                    return Err(bad(
                        "safe case action required; no resubmit, release or declare-failed action",
                    ));
                }
            }
            if v.assigned_to.is_some() && v.action != "assign" {
                return Err(bad("assigned_to is only valid for assignment"));
            }
            let snapshot = encode(&current)?;
            db::query("UPDATE recovery_cases SET state=$1,revision=revision+1,assigned_to=$2,latest_snapshot=$3,latest_sha256=$4,resolution=$5 WHERE organization_id=$6 AND id=$7").bind(next).bind(owner).bind(&snapshot).bind(crypto::hash(&snapshot)).bind(resolution).bind(a.org).bind(id).execute(&mut *c).await?;
            let r = row(c, a.org, id).await?;
            event(c, &a, &r, &v.action, &v.note).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "recovery.case_action",
                id,
                a.request,
                json!({"action":v.action,"case_changes_financial_truth":false}),
            )
            .await?;
            return Ok(ok(
                json!({"case":view(&r)?,"source_action":v.action,"case_changes_financial_truth":false}),
            ));
        }
    }
    Err(missing())
}
fn actor<'a>(a: &'a signers::Actor<'a>) -> signers::Actor<'a> {
    signers::Actor {
        org: a.org,
        user: a.user,
        key: a.key,
        role: a.role,
        request: a.request,
        environment: a.environment,
    }
}
