use super::*;
use azums_signer::{self as protocol, Approval, Intent, Kind, Receipt};

pub(super) struct Actor<'a> {
    pub org: Uuid,
    pub user: Uuid,
    pub key: Option<Uuid>,
    pub role: &'a str,
    pub request: Uuid,
    pub environment: &'a str,
}
fn manage(a: &Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
        return Err(denied(
            "owner or administrator MFA session required for signer connections",
        ));
    }
    Ok(())
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Connect {
    profile: String,
    network_id: String,
    wallet_reference: String,
    customer_public_key: String,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Prepare {
    asset_id: String,
    asset_version: String,
    recipient: String,
    amount_raw: String,
    ttl_seconds: i64,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Revision {
    expected_revision: i64,
}
async fn insert_operation(
    conn: &mut PgConnection,
    a: &Actor<'_>,
    approval: &Approval,
    revision: i64,
) -> Result<()> {
    db::query("INSERT INTO signer_operations(id,organization_id,binding_id,binding_revision,kind,approval,approval_digest,expires_at,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6::jsonb,$7,$8,$9,$10,$11)")
    .bind(approval.operation_id).bind(a.org).bind(approval.binding_id).bind(revision).bind(match approval.kind{Kind::Connect=>"connect",Kind::Sign=>"sign",Kind::Revoke=>"revoke"}).bind(serde_json::to_string(approval).map_err(|_|internal())?).bind(approval.digest().map_err(bad)?).bind(approval.expires_at).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
    audit(conn,Some(a.org),a.user,"signer.approval_prepared",approval.operation_id,a.request,json!({"actor_key_id":a.key,"binding_id":approval.binding_id,"kind":approval.kind,"approval_digest":approval.digest().map_err(bad)?,"fixture_only":true})).await?;
    Ok(())
}
fn view_operation(row: &db::postgres::PgRow) -> Result<Value> {
    let approval: String = row.try_get("approval")?;
    let receipt: Option<String> = row.try_get("receipt")?;
    Ok(
        json!({"id":row.try_get::<Uuid,_>("id")?,"binding_id":row.try_get::<Uuid,_>("binding_id")?,"kind":row.try_get::<String,_>("kind")?,"status":row.try_get::<String,_>("status")?,"expired":row.try_get::<i64,_>("expires_at")?<=protocol::now(),"approval":serde_json::from_str::<Value>(&approval).map_err(|_|internal())?,"receipt":receipt.map(|r|serde_json::from_str::<Value>(&r)).transpose().map_err(|_|internal())?,"customer_asset_signature":false,"mainnet_enabled":false}),
    )
}
pub(super) async fn route(
    conn: &mut PgConnection,
    a: Actor<'_>,
    method: &Method,
    rest: &[&str],
    body: Value,
) -> Result<Reply> {
    let adapter = protocol::client::Adapter::load(a.environment).map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "signer fixture unavailable",
        )
    })?;
    match rest {
        ["signers", "catalog"] if method == Method::GET => {
            let mut profiles = vec![];
            for profile in protocol::PROFILES {
                let caps = adapter.capabilities(profile).await.map_err(|_| {
                    Error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "signer capability negotiation unavailable",
                    )
                })?;
                profiles.push(json!({"profile":profile,"mode":if caps.document.fixture_signing{"fixture_protocol_signing"}else{"observe_only"},"capabilities":caps.document}));
            }
            return Ok(ok(
                json!({"profiles":profiles,"production_signing":false,"key_control_certified":false,"provider_type":"local_fixture","authority":"customer_protocol_approval_required"}),
            ));
        }
        ["signers", "bindings"] if method == Method::POST => {
            manage(&a)?;
            let input: Connect = parse(body)?;
            let caps = adapter.capabilities(&input.profile).await.map_err(bad)?;
            let id = Uuid::new_v4();
            let approval = Approval {
                protocol: protocol::PROTOCOL.into(),
                environment: a.environment.into(),
                organization_id: a.org,
                binding_id: id,
                operation_id: Uuid::new_v4(),
                nonce: protocol::nonce().map_err(bad)?,
                expires_at: protocol::now() + 300,
                profile: input.profile,
                network_id: input.network_id,
                wallet_reference: input.wallet_reference,
                customer_public_key: input.customer_public_key,
                kind: Kind::Connect,
                intent: None,
            };
            approval
                .validate(a.environment, protocol::now())
                .map_err(bad)?;
            if approval.customer_public_key == adapter.public_key {
                return Err(bad("customer and provider protocol keys must differ"));
            }
            let mode = if caps.document.fixture_signing {
                "fixture_protocol_signing"
            } else {
                "observe_only"
            };
            db::query("INSERT INTO signer_bindings(id,organization_id,environment,profile,network_id,wallet_reference,customer_public_key,mode,capabilities,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::jsonb,$10)").bind(id).bind(a.org).bind(a.environment).bind(&approval.profile).bind(&approval.network_id).bind(&approval.wallet_reference).bind(&approval.customer_public_key).bind(mode).bind(serde_json::to_string(&caps.document).map_err(|_|internal())?).bind(a.user).execute(&mut *conn).await?;
            insert_operation(conn, &a, &approval, 0).await?;
            return Ok(created(
                json!({"binding_id":id,"operation_id":approval.operation_id,"approval":approval,"mode":mode,"customer_asset_control_proven":false}),
            ));
        }
        ["signers", "bindings"] | ["signers", "bindings", _] if method == Method::GET => {
            let target = rest.get(2).map(|v| uid(v)).transpose()?;
            let rows=db::query("SELECT id,profile,network_id,wallet_reference,customer_public_key,mode,status,revision FROM signer_bindings WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id DESC LIMIT 20").bind(a.org).bind(target).fetch_all(conn).await?;
            if target.is_some() && rows.is_empty() {
                return Err(missing());
            }
            let mut bindings = vec![];
            for r in rows {
                bindings.push(json!({"id":r.try_get::<Uuid,_>("id")?,"profile":r.try_get::<String,_>("profile")?,"network_id":r.try_get::<String,_>("network_id")?,"wallet_reference":r.try_get::<String,_>("wallet_reference")?,"customer_public_key":r.try_get::<String,_>("customer_public_key")?,"mode":r.try_get::<String,_>("mode")?,"status":r.try_get::<String,_>("status")?,"revision":r.try_get::<i64,_>("revision")?,"policy_enforced":false,"automated_sweep":false,"key_control_certified":false,"live_signing":false}));
            }
            return Ok(ok(
                json!({"bindings":bindings,"limit":20,"fixture_only":true}),
            ));
        }
        ["signers", "bindings", binding, action] if method == Method::POST => {
            let id = uid(binding)?;
            let row=db::query("SELECT profile,network_id,wallet_reference,customer_public_key,status,revision,mode FROM signer_bindings WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(a.org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
            let status: String = row.try_get("status")?;
            let revision: i64 = row.try_get("revision")?;
            if *action == "disable" {
                manage(&a)?;
                let input: Revision = parse(body)?;
                if input.expected_revision != revision {
                    return Err(conflict("signer binding changed"));
                }
                if status != "disabled" && status != "revoked" {
                    db::query("UPDATE signer_bindings SET status='disabled',revision=revision+1 WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *conn).await?;
                    db::query("UPDATE signer_operations SET status='voided' WHERE organization_id=$1 AND binding_id=$2 AND status='pending_external_approval'").bind(a.org).bind(id).execute(&mut *conn).await?;
                }
                audit(
                    conn,
                    Some(a.org),
                    a.user,
                    "signer.locally_disabled",
                    id,
                    a.request,
                    json!({"provider_revocation_confirmed":false}),
                )
                .await?;
                return Ok(ok(
                    json!({"locally_disabled":true,"provider_revocation_confirmed":status=="revoked"}),
                ));
            }
            let kind;
            let intent;
            let operation_revision;
            match *action {
                "requests" => {
                    if status != "connected"
                        || row.try_get::<String, _>("mode")? != "fixture_protocol_signing"
                    {
                        return Err(denied(
                            "only connected fixture signing bindings can prepare requests",
                        ));
                    }
                    let input: Prepare = parse(body)?;
                    if !(1..=300).contains(&input.ttl_seconds) {
                        return Err(bad("request TTL must be one to 300 seconds"));
                    }
                    let asset = azums_registry::asset(&input.asset_id, &input.asset_version)
                        .map_err(bad)?;
                    kind = Kind::Sign;
                    intent = Some((
                        Intent {
                            asset_id: input.asset_id,
                            asset_version: input.asset_version,
                            token_identifier: asset.token_identifier,
                            recipient: input.recipient,
                            amount_raw: input.amount_raw,
                            policy_reference: "fixture_policy_manual".into(),
                        },
                        input.ttl_seconds,
                    ));
                    operation_revision = revision;
                }
                "revoke-challenge" => {
                    manage(&a)?;
                    let input: Revision = parse(body)?;
                    if revision != input.expected_revision {
                        return Err(conflict("signer binding changed"));
                    }
                    if !matches!(status.as_str(), "connected" | "disabled") {
                        return Err(denied("binding must first be connected"));
                    }
                    db::query("UPDATE signer_operations SET status='voided' WHERE organization_id=$1 AND binding_id=$2 AND status='pending_external_approval'").bind(a.org).bind(id).execute(&mut *conn).await?;
                    db::query("UPDATE signer_bindings SET status='disabled',revision=revision+1 WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *conn).await?;
                    kind = Kind::Revoke;
                    intent = None;
                    operation_revision = revision + 1;
                }
                _ => return Err(missing()),
            }
            let ttl = intent.as_ref().map_or(300, |(_, ttl)| *ttl);
            let approval = Approval {
                protocol: protocol::PROTOCOL.into(),
                environment: a.environment.into(),
                organization_id: a.org,
                binding_id: id,
                operation_id: Uuid::new_v4(),
                nonce: protocol::nonce().map_err(bad)?,
                expires_at: protocol::now() + ttl,
                profile: row.try_get("profile")?,
                network_id: row.try_get("network_id")?,
                wallet_reference: row.try_get("wallet_reference")?,
                customer_public_key: row.try_get("customer_public_key")?,
                kind,
                intent: intent.map(|(i, _)| i),
            };
            approval
                .validate(a.environment, protocol::now())
                .map_err(bad)?;
            insert_operation(conn, &a, &approval, operation_revision).await?;
            return Ok(created(
                json!({"operation_id":approval.operation_id,"approval":approval,"external_effect_initiated_by_azums":false}),
            ));
        }
        ["signers", "operations"] | ["signers", "operations", _] => {
            let target = rest.get(2).map(|v| uid(v)).transpose()?;
            if method == Method::GET {
                let rows=db::query("SELECT id,binding_id,kind,status,expires_at,approval::text,receipt::text FROM signer_operations WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id DESC LIMIT 20").bind(a.org).bind(target).fetch_all(conn).await?;
                if target.is_some() && rows.is_empty() {
                    return Err(missing());
                }
                let records = rows
                    .iter()
                    .map(view_operation)
                    .collect::<Result<Vec<_>>>()?;
                return Ok(ok(json!({"operations":records,"limit":20})));
            }
            let id = target.ok_or_else(missing)?;
            let receipt: Receipt = parse(body)?;
            let row=db::query("SELECT o.binding_id,o.binding_revision,o.kind,o.status,o.approval::text,o.receipt::text,b.status AS binding_status,b.revision FROM signer_operations o JOIN signer_bindings b ON b.organization_id=o.organization_id AND b.id=o.binding_id WHERE o.organization_id=$1 AND o.id=$2 FOR UPDATE OF o,b").bind(a.org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
            let status: String = row.try_get("status")?;
            let text: String = row.try_get("approval")?;
            let expected: Approval = serde_json::from_str(&text).map_err(|_| internal())?;
            if expected.kind != Kind::Sign {
                manage(&a)?;
            }
            let encoded = serde_json::to_value(&receipt).map_err(|_| internal())?;
            if status == "verified_fixture" {
                let prior: String = row.try_get("receipt")?;
                if serde_json::from_str::<Value>(&prior).map_err(|_| internal())? != encoded {
                    return Err(conflict(
                        "operation already has different immutable evidence",
                    ));
                }
                return Ok(ok(
                    json!({"status":"verified_fixture","replayed":true,"customer_asset_signature":false}),
                ));
            }
            let binding_status: String = row.try_get("binding_status")?;
            if status != "pending_external_approval"
                || row.try_get::<i64, _>("binding_revision")?
                    != row.try_get::<i64, _>("revision")?
                || match expected.kind {
                    Kind::Connect => binding_status != "challenge",
                    Kind::Sign => binding_status != "connected",
                    Kind::Revoke => binding_status != "disabled",
                }
            {
                return Err(conflict("approval voided or binding authorization changed"));
            }
            receipt
                .verify(
                    &expected,
                    &adapter.public_key,
                    a.environment,
                    protocol::now(),
                )
                .map_err(bad)?;
            db::query("UPDATE signer_operations SET status='verified_fixture',receipt=$1::jsonb,received_at=now() WHERE organization_id=$2 AND id=$3").bind(encoded.to_string()).bind(a.org).bind(id).execute(&mut *conn).await?;
            if expected.kind != Kind::Sign {
                db::query("UPDATE signer_bindings SET status=$1,revision=revision+1 WHERE organization_id=$2 AND id=$3").bind(if expected.kind==Kind::Connect{"connected"}else{"revoked"}).bind(a.org).bind(expected.binding_id).execute(&mut *conn).await?;
            }
            audit(conn,Some(a.org),a.user,"signer.fixture_receipt_verified",id,a.request,json!({"actor_key_id":a.key,"approval_digest":receipt.approval_digest,"outcome":receipt.outcome,"customer_asset_signature":false})).await?;
            return Ok(ok(
                json!({"status":"verified_fixture","replayed":false,"customer_asset_signature":false,"key_control_certified":false}),
            ));
        }
        _ => {}
    }
    Err(missing())
}
