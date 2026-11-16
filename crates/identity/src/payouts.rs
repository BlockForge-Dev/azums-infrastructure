//! Customer-approved development payout orchestration. No native transactions.
use super::*;
use azums_signer::payout::{self as protocol, Signed, Template};
use db::postgres::PgRow;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    wallet_id: Uuid,
    merchant_reference: String,
    asset_id: String,
    asset_version: String,
    recipient_reference: String,
    amount_raw: String,
    max_fee_raw: String,
    scenario: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approve {
    expected_revision: i64,
    ttl_seconds: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    expected_revision: i64,
    paused: bool,
}
pub(super) const SELECT: &str = "SELECT p.*,p.asset_snapshot::text AS asset_json FROM payouts p";
fn encode<T: serde::Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn optional_json(row: &PgRow, key: &str) -> Result<Value> {
    row.try_get::<Option<String>, _>(key)?
        .map(|s| serde_json::from_str(&s).map_err(|_| internal()))
        .transpose()
        .map(|v| v.unwrap_or(Value::Null))
}
pub(super) fn view(r: &PgRow) -> Result<Value> {
    let asset: azums_registry::Asset =
        serde_json::from_str(&r.try_get::<String, _>("asset_json")?).map_err(|_| internal())?;
    let amount: String = r.try_get("amount_raw")?;
    let mut result = json!({"id":r.try_get::<Uuid,_>("id")?,"organization_id":r.try_get::<Uuid,_>("organization_id")?,"wallet_id":r.try_get::<Uuid,_>("wallet_id")?,"merchant_reference":r.try_get::<String,_>("merchant_reference")?,"network_id":r.try_get::<String,_>("network_id")?,"asset_id":asset.asset_id,"asset_version":asset.asset_version,"token_identifier":asset.token_identifier,"symbol":asset.symbol,"amount_raw":amount,"amount_decimal":azums_registry::to_decimal(&amount,&asset).map_err(bad)?,"recipient_reference":r.try_get::<String,_>("recipient_reference")?,"max_fee_raw":r.try_get::<String,_>("max_fee_raw")?,"state":r.try_get::<String,_>("state")?,"revision":r.try_get::<i64,_>("revision")?,"result_code":r.try_get::<String,_>("result_code")?,"reservation_held":r.try_get::<bool,_>("reservation_held")?,"dispatch_attempts":r.try_get::<i32,_>("dispatch_attempts")?,"template":optional_json(r,"template")?,"signed_envelope":optional_json(r,"signed_envelope")?,"signed_sha256":r.try_get::<Option<String>,_>("signed_sha256")?,"fixture_tx_id":r.try_get::<Option<String>,_>("fixture_tx_id")?,"evidence":optional_json(r,"evidence")?,"fixture_only":true,"native_transaction_signed":false,"actual_payout_verified":false,"financial_credit_created":false,"merchant_invoice_settled":false,"production_enabled":false});
    for field in [
        "created_by",
        "approved_by",
        "actor_key_id",
        "binding_id",
        "request_id",
    ] {
        result[field] = json!(r.try_get::<Option<Uuid>, _>(field)?);
    }
    result["binding_revision"] = json!(r.try_get::<i64, _>("binding_revision")?);
    result["control_revision"] = json!(r.try_get::<Option<i64>, _>("control_revision")?);
    Ok(result)
}
async fn row(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query(&format!(
        "{SELECT} WHERE p.organization_id=$1 AND p.id=$2 FOR UPDATE"
    ))
    .bind(org)
    .bind(id)
    .fetch_optional(conn)
    .await?
    .ok_or_else(missing)
}
async fn control(conn: &mut PgConnection, a: &signers::Actor<'_>) -> Result<Value> {
    db::query("INSERT INTO payout_controls(organization_id,environment,updated_by) VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(a.org).bind(a.environment).bind(a.user).execute(&mut *conn).await?;
    let r = db::query("SELECT paused,revision FROM payout_controls WHERE organization_id=$1")
        .bind(a.org)
        .fetch_one(conn)
        .await?;
    Ok(
        json!({"paused":r.try_get::<bool,_>("paused")?,"revision":r.try_get::<i64,_>("revision")?,"fixture_only":true,"live_payouts_enabled":false}),
    )
}
async fn event(conn: &mut PgConnection, org: Uuid, id: Uuid, code: &str) -> Result<()> {
    let r = row(conn, org, id).await?;
    let payload = encode(&view(&r)?)?;
    db::query("INSERT INTO payout_events(id,organization_id,payout_id,revision,state,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(Uuid::new_v4()).bind(org).bind(id).bind(r.try_get::<i64,_>("revision")?).bind(r.try_get::<String,_>("state")?).bind(&payload).bind(crypto::hash(&payload)).execute(&mut *conn).await?;
    audit(conn,Some(org),r.try_get::<Uuid,_>("created_by")?,"payout.fixture_state_changed",id,r.try_get::<Uuid,_>("request_id")?,json!({"state":r.try_get::<String,_>("state")?,"revision":r.try_get::<i64,_>("revision")?,"code":code,"actual_payout_verified":false})).await
}
async fn transition(
    conn: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    state: &str,
    code: &str,
    evidence: Option<&str>,
    release: bool,
) -> Result<()> {
    db::query("UPDATE payouts SET state=$1,result_code=$2,evidence=coalesce($3,evidence),revision=revision+1,reservation_held=CASE WHEN $4 THEN false ELSE reservation_held END,lease_owner=NULL,lease_until=NULL,lookup_requested=false,next_due_at=clock_timestamp()+interval '1 second',updated_at=now() WHERE organization_id=$5 AND id=$6").bind(state).bind(code).bind(evidence).bind(release).bind(org).bind(id).execute(&mut *conn).await?;
    treasury::settle(conn, org, id).await?;
    financial::settle(conn, org, id).await?;
    sponsorship::settle(conn, org, id).await?;
    base_sponsorship::settle(conn, org, id).await?;
    event(conn, org, id, code).await
}
async fn authorized(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<bool> {
    let base:bool=db::query_scalar("SELECT o.status='active' AND NOT c.paused AND c.revision=p.control_revision AND b.status='connected' AND b.mode='fixture_protocol_signing' AND b.revision=p.binding_revision AND EXISTS(SELECT 1 FROM iam_memberships m WHERE m.organization_id=p.organization_id AND m.user_id=p.created_by AND m.active AND m.role IN ('owner','admin','developer','operator')) AND EXISTS(SELECT 1 FROM iam_memberships m WHERE m.organization_id=p.organization_id AND m.user_id=p.approved_by AND m.active AND m.role IN ('owner','admin','approver')) AND (p.actor_key_id IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.id=p.actor_key_id AND k.organization_id=p.organization_id AND k.created_by=p.created_by AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','payouts:read','payouts:write'])) FROM payouts p JOIN organizations o ON o.id=p.organization_id JOIN signer_bindings b ON b.organization_id=p.organization_id AND b.id=p.binding_id JOIN payout_controls c ON c.organization_id=p.organization_id WHERE p.organization_id=$1 AND p.id=$2").bind(org).bind(id).fetch_one(&mut *conn).await?;
    Ok(base
        && crosschain::permitted(conn, org, id).await?
        && risk::permitted(conn, org, id).await?
        && treasury::permitted(conn, org, id).await?
        && financial::permitted(conn, org, id).await?
        && sponsorship::permitted(conn, org, id).await?
        && base_sponsorship::permitted(conn, org, id).await?)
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
        return Err(denied("payout fixtures restricted to development"));
    }
    if rest == ["payouts", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"fixture_only","assets":["USDC_SOL","USDT_SOL","USDC_BASE"],"transaction_encoding":protocol::PROTOCOL,"external_customer_protocol_approval_required":true,"live_signing":false,"live_broadcast":false,"actual_payouts_verified":0,"risk_cleared":false,"financial_policy_certified":false,"gas_sponsorship":false,"recovery":"Original identity lookup only. Unknown outcomes retain the wallet reservation and cannot be rebroadcast."}),
        ));
    }
    if rest == ["payouts", "control"] {
        let current = control(conn, &a).await?;
        if method == Method::GET {
            return Ok(ok(json!({"control":current})));
        }
        if method == Method::PATCH {
            let input: Control = parse(body)?;
            if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
                return Err(denied(
                    "owner/admin MFA session required for payout control",
                ));
            }
            if current["revision"].as_i64() != Some(input.expected_revision) {
                return Err(conflict("payout control revision changed"));
            }
            db::query("UPDATE payout_controls SET paused=$1,revision=revision+1,updated_by=$2,updated_at=now() WHERE organization_id=$3").bind(input.paused).bind(a.user).bind(a.org).execute(&mut *conn).await?;
            audit(
                conn,
                Some(a.org),
                a.user,
                "payout.fixture_control_updated",
                a.org,
                a.request,
                json!({"paused":input.paused,"revision":input.expected_revision+1}),
            )
            .await?;
            return Ok(ok(json!({"control":control(conn,&a).await?})));
        }
    }
    if rest == ["payouts"] && method == Method::POST {
        let v: Create = parse(body)?;
        if !azums_signer::wallet::customer_reference(&v.merchant_reference)
            || !azums_signer::fixture_reference(&v.recipient_reference, "fixture_wallet_")
            || !protocol::SCENARIOS.contains(&v.scenario.as_str())
        {
            return Err(bad("bounded fixture references and scenario required"));
        }
        let asset = azums_registry::asset(&v.asset_id, &v.asset_version).map_err(bad)?;
        azums_registry::to_decimal(&v.amount_raw, &asset).map_err(bad)?;
        if v.amount_raw == "0" {
            return Err(bad("positive raw units required"));
        }
        let cap = v
            .max_fee_raw
            .parse::<u64>()
            .map_err(|_| bad("bounded native fee cap required"))?;
        if cap.to_string() != v.max_fee_raw || cap > 1_000_000_000_000_000_000 {
            return Err(bad("canonical bounded native fee cap required"));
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
        let digest = crypto::hash(&encode(
            &json!({"wallet_id":v.wallet_id,"reference":v.merchant_reference,"asset_id":v.asset_id,"version":v.asset_version,"recipient":v.recipient_reference,"amount_raw":v.amount_raw,"max_fee_raw":v.max_fee_raw,"scenario":v.scenario}),
        )?);
        if let Some(r) = db::query(
            "SELECT id,input_digest FROM payouts WHERE organization_id=$1 AND idempotency_hash=$2",
        )
        .bind(a.org)
        .bind(crypto::hash(key))
        .fetch_optional(&mut *conn)
        .await?
        {
            if r.try_get::<String, _>("input_digest")? != digest {
                return Err(conflict("payout key binds different economics"));
            }
            return Ok(ok(
                json!({"payout":view(&row(conn,a.org,r.try_get("id")?).await?)?,"replayed":true}),
            ));
        }
        let w=db::query("SELECT w.binding_id,w.binding_revision,w.state,w.network_id,b.status,b.revision,b.mode FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2 AND w.environment=$3").bind(a.org).bind(v.wallet_id).bind(a.environment).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        if w.try_get::<String, _>("state")? != "provisioned_fixture"
            || w.try_get::<String, _>("status")? != "connected"
            || w.try_get::<String, _>("mode")? != "fixture_protocol_signing"
            || w.try_get::<i64, _>("revision")? != w.try_get::<i64, _>("binding_revision")?
        {
            return Err(denied(
                "current provisioned strict customer wallet required",
            ));
        }
        if w.try_get::<String, _>("network_id")? != asset.network_id {
            return Err(bad("payout asset and wallet network differ"));
        }
        if db::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM payouts WHERE organization_id=$1 AND merchant_reference=$2)").bind(a.org).bind(&v.merchant_reference).fetch_one(&mut *conn).await?{return Err(conflict("merchant payout reference already retained"));}
        risk::entry(
            conn,
            a.org,
            v.wallet_id,
            w.try_get("binding_id")?,
            &asset.network_id,
            &v.recipient_reference,
        )
        .await?;
        let _ = control(conn, &a).await?;
        let id = Uuid::new_v4();
        let state = if cap < protocol::fee(&asset.network_id).map_err(bad)?.1 {
            "fee_required_fixture"
        } else {
            "received_fixture"
        };
        billing_meter::admission(conn, a.org, a.environment, "payout", id).await?;
        db::query("INSERT INTO payouts(id,organization_id,environment,merchant_reference,wallet_id,binding_id,binding_revision,network_id,asset_id,asset_version,asset_snapshot,recipient_reference,amount_raw,max_fee_raw,scenario,idempotency_hash,input_digest,created_by,actor_key_id,request_id,state) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::jsonb,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)").bind(id).bind(a.org).bind(a.environment).bind(v.merchant_reference).bind(v.wallet_id).bind(w.try_get::<Uuid,_>("binding_id")?).bind(w.try_get::<i64,_>("binding_revision")?).bind(&asset.network_id).bind(&v.asset_id).bind(&v.asset_version).bind(encode(&asset)?).bind(v.recipient_reference).bind(v.amount_raw).bind(v.max_fee_raw).bind(v.scenario).bind(crypto::hash(key)).bind(digest).bind(a.user).bind(a.key).bind(a.request).bind(state).execute(&mut *conn).await?;
        event(conn, a.org, id, "immutable_instruction_received").await?;
        return Ok(created(json!({"payout":view(&row(conn,a.org,id).await?)?})));
    }
    if method == Method::GET && rest.len() <= 2 {
        let id = rest.get(1).map(|v| uid(v)).transpose()?;
        let rows=db::query(&format!("{SELECT} WHERE p.organization_id=$1 AND ($2::uuid IS NULL OR p.id=$2) ORDER BY p.created_at DESC,p.id LIMIT 200")).bind(a.org).bind(id).fetch_all(conn).await?;
        if id.is_some() && rows.is_empty() {
            return Err(missing());
        }
        return Ok(ok(
            json!({"payouts":rows.iter().map(view).collect::<Result<Vec<_>>>()?,"limit":200}),
        ));
    }
    if rest.len() < 3 {
        return Err(missing());
    }
    let id = uid(rest[1])?;
    let r = row(conn, a.org, id).await?;
    if rest[2] == "events" && method == Method::GET {
        let rows=db::query("SELECT id,revision,state,payload,payload_sha256 FROM payout_events WHERE organization_id=$1 AND payout_id=$2 ORDER BY revision DESC LIMIT 200").bind(a.org).bind(id).fetch_all(conn).await?;
        let mut events = vec![];
        for e in rows {
            events.push(json!({"id":e.try_get::<Uuid,_>("id")?,"revision":e.try_get::<i64,_>("revision")?,"state":e.try_get::<String,_>("state")?,"payload":e.try_get::<String,_>("payload")?,"payload_sha256":e.try_get::<String,_>("payload_sha256")?}));
        }
        return Ok(ok(json!({"events":events,"limit":200})));
    }
    if method != Method::POST {
        return Err(missing());
    }
    let state: String = r.try_get("state")?;
    match rest[2] {
        "approve" => {
            if a.key.is_some() || !matches!(a.role, "owner" | "admin" | "approver") {
                return Err(denied("payout approver MFA session required"));
            }
            let input: Approve = parse(body)?;
            if input.expected_revision != r.try_get::<i64, _>("revision")?
                || state != "received_fixture"
            {
                return Err(conflict("payout state/revision changed"));
            }
            if !(1..=300).contains(&input.ttl_seconds) {
                return Err(bad("approval TTL must be 1-300 seconds"));
            }
            if !treasury::permitted(conn, a.org, id).await? {
                return Err(denied("sweep treasury or deposit authorization changed"));
            }
            let c = control(conn, &a).await?;
            if c["paused"] == true {
                return Err(denied("payouts paused"));
            }
            let wallet: Uuid = r.try_get("wallet_id")?;
            let busy:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM payouts WHERE organization_id=$1 AND wallet_id=$2 AND reservation_held)").bind(a.org).bind(wallet).fetch_one(&mut *conn).await?;
            if busy {
                return Err(conflict("wallet reserved by unresolved payout"));
            }
            let b=db::query("SELECT status,mode,revision,customer_public_key FROM signer_bindings WHERE organization_id=$1 AND id=$2").bind(a.org).bind(r.try_get::<Uuid,_>("binding_id")?).fetch_one(&mut *conn).await?;
            if b.try_get::<String, _>("status")? != "connected"
                || b.try_get::<i64, _>("revision")? != r.try_get::<i64, _>("binding_revision")?
                || b.try_get::<String, _>("mode")? != "fixture_protocol_signing"
            {
                return Err(denied("signer authority changed"));
            }
            db::query("INSERT INTO payout_sequences(organization_id,wallet_id) VALUES($1,$2) ON CONFLICT DO NOTHING").bind(a.org).bind(wallet).execute(&mut *conn).await?;
            let sequence:i64=db::query_scalar("UPDATE payout_sequences SET next_sequence=next_sequence+1 WHERE organization_id=$1 AND wallet_id=$2 RETURNING next_sequence-1").bind(a.org).bind(wallet).fetch_one(&mut *conn).await?;
            let asset: azums_registry::Asset =
                serde_json::from_str(&r.try_get::<String, _>("asset_json")?)
                    .map_err(|_| internal())?;
            let (unit, estimate) = protocol::fee(&asset.network_id).map_err(bad)?;
            let mut template = Template {
                protocol: protocol::PROTOCOL.into(),
                environment: a.environment.into(),
                organization_id: a.org,
                payout_id: id,
                wallet_id: wallet,
                source_reference: format!("fixture_provisioned_{}", wallet.simple()),
                binding_id: r.try_get("binding_id")?,
                binding_revision: r.try_get("binding_revision")?,
                control_revision: c["revision"].as_i64().ok_or_else(internal)?,
                customer_public_key: b.try_get("customer_public_key")?,
                network_id: asset.network_id.clone(),
                asset_id: asset.asset_id,
                asset_version: asset.asset_version,
                token_identifier: asset.token_identifier,
                recipient_reference: r.try_get("recipient_reference")?,
                amount_raw: r.try_get("amount_raw")?,
                fee_unit: unit.into(),
                estimated_fee_raw: estimate.to_string(),
                max_fee_raw: r.try_get("max_fee_raw")?,
                sequence,
                fixture_blockhash: if asset.network_id == "solana-mainnet" {
                    Some(azums_signer::nonce().map_err(bad)?)
                } else {
                    None
                },
                expires_at: azums_signer::now() + input.ttl_seconds,
                scenario: r.try_get("scenario")?,
                financial_authorization: None,
                sponsorship: None,
                base_sponsorship: None,
                crosschain_authorization: None,
            };
            crosschain::prepare(conn, a.org, &mut template).await?;
            sponsorship::reserve(conn, &a, &mut template).await?;
            base_sponsorship::reserve(conn, &a, &mut template).await?;
            financial::reserve(conn, &a, &mut template).await?;
            risk::authorize(conn, a.org, &template).await?;
            template
                .validate(a.environment, azums_signer::now())
                .map_err(bad)?;
            db::query("UPDATE payouts SET approved_by=$1,control_revision=$2,template=$3,reservation_held=true,state='awaiting_customer_approval',result_code='manual_fixture_approval',revision=revision+1,updated_at=now() WHERE id=$4").bind(a.user).bind(template.control_revision).bind(encode(&template)?).bind(id).execute(&mut *conn).await?;
            if !authorized(conn, a.org, id).await? {
                return Err(denied("creator or signing authority changed"));
            }
            event(conn, a.org, id, "manual_fixture_approval").await?;
            audit(
                conn,
                Some(a.org),
                a.user,
                "payout.fixture_operator_approved",
                id,
                a.request,
                json!({"actor_key_id":a.key,"actual_payout_verified":false}),
            )
            .await?;
            return Ok(ok(
                json!({"payout":view(&row(conn,a.org,id).await?)?,"customer_approval_required":true}),
            ));
        }
        "signed" => {
            let signed: Signed = parse(body)?;
            let raw = encode(&signed)?;
            if let Some(prior) = r.try_get::<Option<String>, _>("signed_envelope")? {
                if prior != raw {
                    return Err(conflict("payout already binds different signed bytes"));
                }
                return Ok(ok(json!({"payout":view(&r)?,"replayed":true})));
            }
            if state != "awaiting_customer_approval" {
                return Err(conflict("payout not awaiting external customer approval"));
            }
            let template: Template = serde_json::from_str(&r.try_get::<String, _>("template")?)
                .map_err(|_| internal())?;
            let adapter = azums_signer::client::Adapter::load(a.environment).map_err(bad)?;
            signed
                .verify(
                    &template,
                    &adapter.public_key,
                    a.environment,
                    azums_signer::now(),
                )
                .map_err(bad)?;
            if !authorized(conn, a.org, id).await? {
                return Err(denied("payout authority changed"));
            }
            db::query("UPDATE payouts SET signed_envelope=$1,signed_sha256=$2,fixture_tx_id=$3,state='queued_fixture',result_code='external_protocol_envelope_verified',revision=revision+1,updated_at=now() WHERE id=$4").bind(&raw).bind(crypto::hash(&raw)).bind(signed.identity().map_err(bad)?).bind(id).execute(&mut *conn).await?;
            event(conn, a.org, id, "external_protocol_envelope_verified").await?;
            audit(
                conn,
                Some(a.org),
                a.user,
                "payout.fixture_signed_envelope_accepted",
                id,
                a.request,
                json!({"actor_key_id":a.key,"actual_payout_verified":false}),
            )
            .await?;
            return Ok(ok(json!({"payout":view(&row(conn,a.org,id).await?)?})));
        }
        "reconcile" => {
            if body != json!({}) {
                return Err(bad("empty reconcile request required"));
            }
            if ![
                "unknown_outcome",
                "submitted_fixture",
                "chain_confirmed_fixture",
                "chain_finalized_fixture",
                "action_required_fixture",
            ]
            .contains(&state.as_str())
            {
                return Err(conflict("only retained network outcomes may be looked up"));
            }
            db::query("UPDATE payouts SET lookup_requested=true,next_due_at=clock_timestamp() WHERE id=$1").bind(id).execute(&mut *conn).await?;
            audit(
                conn,
                Some(a.org),
                a.user,
                "payout.fixture_lookup_requested",
                id,
                a.request,
                json!({"external_submit_retried":false}),
            )
            .await?;
            return Ok(Reply {
                status: StatusCode::ACCEPTED,
                body: json!({"payout_id":id,"lookup_queued":true,"external_submit_retried":false}),
                cookie: None,
            });
        }
        _ => {}
    }
    let _ = config;
    Err(missing())
}

fn lab_client(config: &Config) -> Result<(reqwest::Client, reqwest::Url, String)> {
    azums_fixtures::enabled_environment(&config.environment).map_err(bad)?;
    let origin =
        azums_fixtures::source_url(&std::env::var("AZUMS_LAB_URL").map_err(|_| internal())?)
            .map_err(bad)?;
    let token = azums_fixtures::token().map_err(bad)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| internal())?;
    Ok((client, origin, token))
}
async fn network(config: &Config, signed: &Signed, submit: bool) -> Result<Value> {
    let (client, origin, token) = lab_client(config)?;
    let request = if submit {
        client
            .post(format!("{}v1/fixture/payouts", origin))
            .json(signed)
    } else {
        client.get(format!(
            "{}v1/fixture/payouts/{}",
            origin, signed.proof.template.payout_id
        ))
    };
    let mut response = request
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| internal())?;
    if !response.status().is_success() {
        return Err(internal());
    }
    let mut raw = vec![];
    while let Some(chunk) = response.chunk().await.map_err(|_| internal())? {
        if raw.len() + chunk.len() > 16384 {
            return Err(internal());
        }
        raw.extend_from_slice(&chunk);
    }
    let value: Value = serde_json::from_slice(&raw).map_err(|_| internal())?;
    if value["environment"] != config.environment
        || value["signed_sha256"] != crypto::hash(&encode(signed)?)
        || value["fixture_tx_id"] != signed.identity().map_err(bad)?
        || value["template"]
            != serde_json::to_value(&signed.proof.template).map_err(|_| internal())?
        || value["actual_payout_verified"] != false
        || value["fee_raw"] != signed.proof.template.estimated_fee_raw
    {
        return Err(bad("network evidence differs from immutable signed payout"));
    }
    if ![
        "submitted_fixture",
        "chain_confirmed_fixture",
        "chain_finalized_fixture",
        "failed_confirmed_fixture",
        "orphaned_fixture",
    ]
    .iter()
    .any(|s| value["state"] == *s)
    {
        return Err(bad("unknown fixture network state"));
    }
    Ok(value)
}
pub async fn tick(
    pool: &PgPool,
    config: &Config,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    tick_inner(pool, config, owner)
        .await
        .map_err(|_| "payout_fixture_tick_failed")
}
async fn tick_inner(pool: &PgPool, config: &Config, owner: Uuid) -> Result<()> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM payouts WHERE environment=$1 AND next_due_at<=clock_timestamp() AND (state IN ('queued_fixture','submitted_fixture','chain_confirmed_fixture') OR lookup_requested OR state='dispatching_fixture' AND lease_until<clock_timestamp() OR state='awaiting_customer_approval' AND (template::jsonb->>'expires_at')::bigint<=extract(epoch FROM clock_timestamp())) ORDER BY next_due_at LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some((org, id)) = candidate else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let r = row(&mut tx, org, id).await?;
    let state: String = r.try_get("state")?;
    if state == "dispatching_fixture" {
        let expired: bool =
            db::query_scalar("SELECT lease_until<clock_timestamp() FROM payouts WHERE id=$1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        if expired {
            transition(
                &mut tx,
                org,
                id,
                "unknown_outcome",
                "dispatch_lease_expired",
                None,
                false,
            )
            .await?;
        }
        tx.commit().await?;
        return Ok(());
    }
    if state == "awaiting_customer_approval" {
        let template: Template =
            serde_json::from_str(&r.try_get::<String, _>("template")?).map_err(|_| internal())?;
        if template.expires_at <= azums_signer::now() {
            transition(
                &mut tx,
                org,
                id,
                "expired_fixture",
                "unsigned_fixture_approval_expired",
                None,
                true,
            )
            .await?;
        }
        tx.commit().await?;
        return Ok(());
    }
    let submit = state == "queued_fixture";
    if !submit
        && !r.try_get::<bool, _>("lookup_requested")?
        && !["submitted_fixture", "chain_confirmed_fixture"].contains(&state.as_str())
    {
        tx.commit().await?;
        return Ok(());
    }
    if !submit {
        let due: bool =
            db::query_scalar("SELECT next_due_at<=clock_timestamp() FROM payouts WHERE id=$1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        if !due {
            tx.commit().await?;
            return Ok(());
        }
    }
    let signed: Signed = serde_json::from_str(&r.try_get::<String, _>("signed_envelope")?)
        .map_err(|_| internal())?;
    if submit {
        if !authorized(&mut tx, org, id).await? {
            transition(
                &mut tx,
                org,
                id,
                "action_required_fixture",
                "authority_changed_before_dispatch",
                None,
                false,
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        if signed.proof.template.expires_at <= azums_signer::now() {
            transition(
                &mut tx,
                org,
                id,
                "expired_fixture",
                "unsubmitted_fixture_envelope_expired",
                None,
                true,
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        financial::consume(&mut tx, org, id).await?;
        sponsorship::consume(&mut tx, org, id).await?;
        base_sponsorship::consume(&mut tx, org, id).await?;
        db::query("INSERT INTO payout_dispatches(id,organization_id,payout_id,owner,signed_sha256,fixture_tx_id) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(id).bind(owner).bind(r.try_get::<String,_>("signed_sha256")?).bind(r.try_get::<String,_>("fixture_tx_id")?).execute(&mut *tx).await?;
        db::query("UPDATE payouts SET state='dispatching_fixture',result_code='dispatch_committed',dispatch_attempts=1,lease_owner=$1,lease_until=clock_timestamp()+interval '10 seconds',revision=revision+1,updated_at=now() WHERE id=$2").bind(owner).bind(id).execute(&mut *tx).await?;
        event(&mut tx, org, id, "dispatch_committed").await?;
    } else {
        db::query("UPDATE payouts SET next_due_at=clock_timestamp()+interval '2 seconds',lookup_requested=false WHERE id=$1").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if submit && signed.proof.template.scenario == "crash_after_dispatch" && config.faults_enabled {
        tracing::error!(event="payout_fixture_crash_after_dispatch",payout_id=%id,alert=true);
        std::process::exit(78);
    }
    let result = network(config, &signed, submit).await;
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let current = row(&mut tx, org, id).await?;
    if submit {
        let fenced:bool=db::query_scalar("SELECT state='dispatching_fixture' AND lease_owner=$1 AND lease_until>clock_timestamp() FROM payouts WHERE id=$2").bind(owner).bind(id).fetch_one(&mut *tx).await?;
        if !fenced {
            tx.commit().await?;
            return Ok(());
        }
    } else if current.try_get::<i64, _>("revision")? != r.try_get::<i64, _>("revision")? {
        tx.commit().await?;
        return Ok(());
    }
    match result {
        Ok(evidence) => {
            let observed = evidence["state"].as_str().ok_or_else(internal)?;
            let previous: String = current.try_get("state")?;
            let regressed = previous == "chain_finalized_fixture"
                && observed != "chain_finalized_fixture"
                || previous == "chain_confirmed_fixture" && observed == "submitted_fixture";
            let state = if observed == "orphaned_fixture" || regressed {
                "action_required_fixture"
            } else {
                observed
            };
            let raw = encode(&evidence)?;
            if previous != state
                || current.try_get::<Option<String>, _>("evidence")?.as_deref() != Some(&raw)
            {
                transition(
                    &mut tx,
                    org,
                    id,
                    state,
                    if regressed {
                        "fixture_evidence_regressed"
                    } else {
                        "fixture_network_observed"
                    },
                    Some(&raw),
                    ["chain_finalized_fixture", "failed_confirmed_fixture"].contains(&state),
                )
                .await?;
            }
        }
        Err(_) => {
            if submit {
                transition(
                    &mut tx,
                    org,
                    id,
                    "unknown_outcome",
                    "network_outcome_unconfirmed",
                    None,
                    false,
                )
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Trusted development network simulator; authenticated by the lab transport.
pub async fn fixture_network(
    pool: &PgPool,
    config: &Config,
    raw: Option<&[u8]>,
    id: Option<Uuid>,
) -> std::result::Result<Value, &'static str> {
    fixture_network_inner(pool, config, raw, id)
        .await
        .map_err(|_| "fixture_payout_network_unavailable_or_invalid")
}
async fn fixture_network_inner(
    pool: &PgPool,
    config: &Config,
    raw: Option<&[u8]>,
    id: Option<Uuid>,
) -> Result<Value> {
    azums_fixtures::enabled_environment(&config.environment).map_err(bad)?;
    if let Some(raw) = raw {
        let signed: Signed =
            serde_json::from_slice(raw).map_err(|_| bad("strict payout envelope required"))?;
        let public = std::fs::read_to_string(
            std::env::var("AZUMS_SIGNER_PUBLIC_KEY_FILE").map_err(|_| internal())?,
        )
        .map_err(|_| internal())?;
        signed
            .verify(
                &signed.proof.template,
                public.trim(),
                &config.environment,
                azums_signer::now(),
            )
            .map_err(bad)?;
        let t = &signed.proof.template;
        let encoded = encode(&signed)?;
        let digest = crypto::hash(&encoded);
        let identity = signed.identity().map_err(bad)?;
        let authorized:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM payout_dispatches d JOIN payouts p ON p.organization_id=d.organization_id AND p.id=d.payout_id WHERE d.organization_id=$1 AND d.payout_id=$2 AND d.signed_sha256=$3 AND d.fixture_tx_id=$4 AND p.environment=$5 AND p.signed_sha256=d.signed_sha256)").bind(t.organization_id).bind(t.payout_id).bind(&digest).bind(&identity).bind(&config.environment).fetch_one(pool).await?;
        if !authorized {
            return Err(denied("durable payout dispatch required"));
        }
        if t.scenario == "unavailable_before_submit" {
            return Err(internal());
        }
        db::query("INSERT INTO fixture_payout_chain(organization_id,payout_id,environment,wallet_id,sequence,fixture_tx_id,signed_envelope,signed_sha256,scenario) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(organization_id,payout_id) DO NOTHING").bind(t.organization_id).bind(t.payout_id).bind(&config.environment).bind(t.wallet_id).bind(t.sequence).bind(identity).bind(encoded).bind(&digest).bind(&t.scenario).execute(pool).await?;
        let stored:String=db::query_scalar("SELECT signed_sha256 FROM fixture_payout_chain WHERE organization_id=$1 AND payout_id=$2").bind(t.organization_id).bind(t.payout_id).fetch_one(pool).await?;
        if stored != digest {
            return Err(conflict("network identity already binds another envelope"));
        }
        if t.scenario == "commit_then_timeout" {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            return Err(internal());
        }
        return network_view(pool, config, t.payout_id).await;
    }
    network_view(pool, config, id.ok_or_else(missing)?).await
}
async fn network_view(pool: &PgPool, config: &Config, id: Uuid) -> Result<Value> {
    let r=db::query("SELECT signed_envelope,signed_sha256,fixture_tx_id,scenario,extract(epoch FROM clock_timestamp()-created_at)::bigint AS elapsed FROM fixture_payout_chain WHERE payout_id=$1 AND environment=$2").bind(id).bind(&config.environment).fetch_optional(pool).await?.ok_or_else(missing)?;
    let signed: Signed = serde_json::from_str(&r.try_get::<String, _>("signed_envelope")?)
        .map_err(|_| internal())?;
    let scenario: String = r.try_get("scenario")?;
    let elapsed: i64 = r.try_get("elapsed")?;
    let state = if scenario == "pending" || elapsed < 2 {
        "submitted_fixture"
    } else if scenario == "failed" {
        "failed_confirmed_fixture"
    } else if scenario == "reorg" && elapsed >= 5 {
        "orphaned_fixture"
    } else if elapsed < 5 {
        "chain_confirmed_fixture"
    } else {
        "chain_finalized_fixture"
    };
    Ok(
        json!({"environment":config.environment,"template":signed.proof.template,"signed_sha256":r.try_get::<String,_>("signed_sha256")?,"fixture_tx_id":r.try_get::<String,_>("fixture_tx_id")?,"state":state,"fee_raw":signed.proof.template.estimated_fee_raw,"actual_payout_verified":false,"native_transaction_signed":false,"model":"elapsed_development_clock_not_chain_finality"}),
    )
}
