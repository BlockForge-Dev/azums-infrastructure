//! Tenant-owned requests and revocable, bounded exports. No staff or asset execution.
use super::*;
use db::postgres::PgRow;
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    subject_kind: String,
    subject_id: Uuid,
    category: String,
    description: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    expected_revision: i64,
    state: String,
    note: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    expected_revision: i64,
    expires_in_seconds: i64,
}
fn encode(v: &Value) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn text(s: &str) -> Result<()> {
    let lower = s.to_ascii_lowercase();
    if s.trim() != s
        || s.is_empty()
        || s.len() > 240
        || !s.bytes().all(|b| (32..=126).contains(&b))
        || [
            "azums_test_",
            "bearer ",
            "-----begin",
            "otpauth:",
            "private_key",
            "private key",
            "password=",
            "secret=",
            "token=",
        ]
        .iter()
        .any(|v| lower.contains(v))
        || s.split(|c: char| !c.is_ascii_hexdigit())
            .any(|v| v.len() >= 64)
    {
        return Err(bad(
            "use a short description without credentials, keys or private personal data",
        ));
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
        return Err(denied("support changes require an authorized MFA human"));
    }
    Ok(())
}
fn consent(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
        return Err(denied("support export consent requires owner/admin MFA"));
    }
    Ok(())
}
async fn row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT *,(extract(epoch from created_at)*1000)::bigint AS created_at_ms FROM support_requests WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
fn view(r: &PgRow) -> Result<Value> {
    Ok(
        json!({"id":r.try_get::<Uuid,_>("id")?,"subject_kind":r.try_get::<String,_>("subject_kind")?,"subject_id":r.try_get::<Uuid,_>("subject_id")?,"category":r.try_get::<String,_>("category")?,"description":r.try_get::<String,_>("description")?,"state":r.try_get::<String,_>("state")?,"revision":r.try_get::<i64,_>("revision")?,"original_snapshot":r.try_get::<String,_>("original_snapshot")?,"original_sha256":r.try_get::<String,_>("original_sha256")?,"created_at_ms":r.try_get::<i64,_>("created_at_ms")?,"source_snapshot_is_as_of":true,"financial_resolution":false}),
    )
}
async fn event(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    case: Uuid,
    kind: &str,
    v: Value,
) -> Result<()> {
    let raw = encode(&v)?;
    db::query("INSERT INTO support_events(id,organization_id,case_id,event_type,actor_id,request_id,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8)").bind(Uuid::new_v4()).bind(a.org).bind(case).bind(kind).bind(a.user).bind(a.request).bind(&raw).bind(crypto::hash(&raw)).execute(&mut *c).await?;
    audit(
        c,
        Some(a.org),
        a.user,
        kind,
        case,
        a.request,
        json!({"support_only":true,"financial_authority":false}),
    )
    .await?;
    Ok(())
}
pub(super) async fn route(
    c: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    match rest {
        ["support", "capabilities"] => Ok(ok(
            json!({"tenant_owned_requests":true,"export_consent_max_seconds":3600,"staff_sessions_enabled":false,"impersonation_enabled":false,"email_delivery_enabled":false,"financial_actions_enabled":false,"subject_kinds":["wallet","order","payout","sweep","invoice","recovery"]}),
        )),
        ["support", "requests"] if method == Method::GET => {
            let rows=db::query("SELECT *,(extract(epoch from created_at)*1000)::bigint AS created_at_ms FROM support_requests WHERE organization_id=$1 ORDER BY created_at DESC LIMIT 201").bind(a.org).fetch_all(c).await?;
            if rows.len() > 200 {
                return Err(conflict("complete support list exceeds local bound"));
            }
            Ok(ok(
                json!({"requests":rows.iter().map(view).collect::<Result<Vec<_>>>()?,"complete":true}),
            ))
        }
        ["support", "requests"] => {
            manage(&a)?;
            let v: Create = parse(body)?;
            text(&v.description)?;
            if ![
                "integration",
                "unknown_status",
                "billing_question",
                "evidence_mismatch",
                "other",
            ]
            .contains(&v.category.as_str())
            {
                return Err(bad("known support category required"));
            }
            let key = headers
                .get("idempotency-key")
                .and_then(|v| v.to_str().ok())
                .filter(|v| {
                    (8..=80).contains(&v.len())
                        && v.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                })
                .ok_or_else(|| bad("stable support Idempotency-Key required"))?;
            let hash = crypto::hash(key);
            let input = crypto::hash(&encode(
                &json!({"kind":v.subject_kind,"id":v.subject_id,"category":v.category,"description":v.description}),
            )?);
            if let Some(r) = db::query(
                "SELECT *,(extract(epoch from created_at)*1000)::bigint AS created_at_ms FROM support_requests WHERE organization_id=$1 AND idempotency_hash=$2",
            )
            .bind(a.org)
            .bind(&hash)
            .fetch_optional(&mut *c)
            .await?
            {
                if r.try_get::<String, _>("input_sha256")? != input {
                    return Err(conflict("support key binds a different request"));
                }
                return Ok(ok(json!({"support_request":view(&r)?,"replayed":true})));
            }
            let snapshot =
                encode(&developer::snapshot(c, a.org, &v.subject_kind, v.subject_id).await?)?;
            let id = Uuid::new_v4();
            db::query("INSERT INTO support_requests(id,organization_id,environment,subject_kind,subject_id,category,description,original_snapshot,original_sha256,idempotency_hash,input_sha256,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)").bind(id).bind(a.org).bind(a.environment).bind(v.subject_kind).bind(v.subject_id).bind(v.category).bind(v.description).bind(&snapshot).bind(crypto::hash(&snapshot)).bind(hash).bind(input).bind(a.user).bind(a.request).execute(&mut *c).await?;
            event(
                c,
                &a,
                id,
                "support.created",
                json!({"source_sha256":crypto::hash(&snapshot)}),
            )
            .await?;
            Ok(created(
                json!({"support_request":view(&row(c,a.org,id).await?)?,"replayed":false}),
            ))
        }
        ["support", "requests", id] => Ok(ok(
            json!({"support_request":view(&row(c,a.org,uid(id)?).await?)?}),
        )),
        ["support", "requests", id, "events"] => {
            let id = uid(id)?;
            row(c, a.org, id).await?;
            let rows=db::query("SELECT event_type,actor_id,request_id,document,document_sha256 FROM support_events WHERE organization_id=$1 AND case_id=$2 ORDER BY created_at LIMIT 501").bind(a.org).bind(id).fetch_all(c).await?;
            if rows.len() > 500 {
                return Err(conflict("complete support history exceeds local bound"));
            }
            let values=rows.iter().map(|r|Ok(json!({"event_type":r.try_get::<String,_>("event_type")?,"actor_id":r.try_get::<Uuid,_>("actor_id")?,"request_id":r.try_get::<Uuid,_>("request_id")?,"document":r.try_get::<String,_>("document")?,"document_sha256":r.try_get::<String,_>("document_sha256")?}))).collect::<Result<Vec<_>>>()?;
            Ok(ok(json!({"events":values,"complete":true})))
        }
        ["support", "requests", id, "actions"] => {
            manage(&a)?;
            let id = uid(id)?;
            let r = row(c, a.org, id).await?;
            let v: Action = parse(body)?;
            text(&v.note)?;
            if r.try_get::<i64, _>("revision")? != v.expected_revision
                || r.try_get::<String, _>("state")? == "CLOSED"
            {
                return Err(conflict("support revision changed or case is closed"));
            }
            if !["OPEN", "WAITING_CUSTOMER", "CLOSED"].contains(&v.state.as_str()) {
                return Err(bad("administrative support state required"));
            }
            db::query("UPDATE support_requests SET state=$1,revision=revision+1 WHERE organization_id=$2 AND id=$3").bind(&v.state).bind(a.org).bind(id).execute(&mut *c).await?;
            event(
                c,
                &a,
                id,
                "support.action",
                json!({"state":v.state,"note":v.note,"financial_resolution":false}),
            )
            .await?;
            Ok(ok(
                json!({"support_request":view(&row(c,a.org,id).await?)?}),
            ))
        }
        ["support", "requests", id, "grants"] if method == Method::GET => {
            let id = uid(id)?;
            row(c, a.org, id).await?;
            let rows=db::query("SELECT id,EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=support_grants.organization_id AND m.user_id=support_grants.created_by AND m.active AND m.role IN ('owner','admin') AND u.email_verified AND u.mfa_cipher IS NOT NULL) AS grantor_authorized,expires_at<=clock_timestamp() AS expired,revoked_at IS NOT NULL AS revoked,package_sha256,(extract(epoch from expires_at)*1000)::bigint AS expires_at_ms FROM support_grants WHERE organization_id=$1 AND case_id=$2 ORDER BY created_at LIMIT 201").bind(a.org).bind(id).fetch_all(c).await?;
            if rows.len() > 200 {
                return Err(conflict("complete consent list exceeds local bound"));
            }
            let values=rows.iter().map(|r|Ok(json!({"id":r.try_get::<Uuid,_>("id")?,"grantor_authorized":r.try_get::<bool,_>("grantor_authorized")?,"expired":r.try_get::<bool,_>("expired")?,"revoked":r.try_get::<bool,_>("revoked")?,"expires_at_ms":r.try_get::<i64,_>("expires_at_ms")?,"package_sha256":r.try_get::<String,_>("package_sha256")?}))).collect::<Result<Vec<_>>>()?;
            Ok(ok(json!({"grants":values,"complete":true})))
        }
        ["support", "requests", id, "grants"] => {
            consent(&a)?;
            let id = uid(id)?;
            let r = row(c, a.org, id).await?;
            let v: Grant = parse(body)?;
            if r.try_get::<i64, _>("revision")? != v.expected_revision {
                return Err(conflict("support revision changed"));
            }
            if !(1..=3600).contains(&v.expires_in_seconds) {
                return Err(bad("consent must expire within one hour"));
            }
            if r.try_get::<String, _>("state")? == "CLOSED" {
                return Err(conflict(
                    "open a new support request before granting new consent",
                ));
            }
            db::query("UPDATE support_requests SET revision=revision+1 WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *c).await?;
            let grant = Uuid::new_v4();
            let doc = encode(
                &json!({"protocol":"azums-support-export-v1","organization_id":a.org,"environment":a.environment,"support_request":view(&r)?,"grant_id":grant,"consented_by":a.user,"source_is_as_of":true,"source_provenance":"INTERNAL_SIMULATION","staff_access_enabled":false,"financial_authority":false,"actual_payment_verified":false}),
            )?;
            let digest = crypto::hash(&doc);
            db::query("INSERT INTO support_grants(id,organization_id,case_id,created_by,created_at,expires_at,package_document,package_sha256,request_id) VALUES($1,$2,$3,$4,statement_timestamp(),statement_timestamp()+($5::bigint * interval '1 second'),$6,$7,$8)").bind(grant).bind(a.org).bind(id).bind(a.user).bind(v.expires_in_seconds).bind(doc).bind(&digest).bind(a.request).execute(&mut *c).await?;
            event(c,&a,id,"support.consent_granted",json!({"grant_id":grant,"package_sha256":digest,"expires_in_seconds":v.expires_in_seconds})).await?;
            Ok(created(
                json!({"grant_id":grant,"package_sha256":digest,"staff_access_enabled":false}),
            ))
        }
        ["support", "requests", id, "grants", grant, "revoke"] => {
            consent(&a)?;
            let _: Empty = parse(body)?;
            let id = uid(id)?;
            row(c, a.org, id).await?;
            let grant = uid(grant)?;
            let changed=db::query("UPDATE support_grants SET revoked_at=clock_timestamp() WHERE organization_id=$1 AND case_id=$2 AND id=$3 AND revoked_at IS NULL").bind(a.org).bind(id).bind(grant).execute(&mut *c).await?.rows_affected();
            if changed == 0 {
                return Err(conflict("consent missing or already revoked"));
            }
            event(
                c,
                &a,
                id,
                "support.consent_revoked",
                json!({"grant_id":grant}),
            )
            .await?;
            Ok(ok(json!({"revoked":true})))
        }
        ["support", "requests", id, "grants", grant, "export"] => {
            consent(&a)?;
            let id = uid(id)?;
            row(c, a.org, id).await?;
            let raw:Option<String>=db::query_scalar("SELECT g.package_document FROM support_grants g JOIN iam_memberships m ON m.organization_id=g.organization_id AND m.user_id=g.created_by AND m.active AND m.role IN ('owner','admin') JOIN iam_users u ON u.id=m.user_id AND u.email_verified AND u.mfa_cipher IS NOT NULL WHERE g.organization_id=$1 AND g.case_id=$2 AND g.id=$3 AND g.revoked_at IS NULL AND g.expires_at>clock_timestamp()").bind(a.org).bind(id).bind(uid(grant)?).fetch_optional(&mut *c).await?;
            let doc =
                raw.ok_or_else(|| denied("active consent from a current owner/admin required"))?;
            event(c,&a,id,"support.exported",json!({"grant_id":grant,"package_sha256":crypto::hash(&doc),"staff_access_enabled":false})).await?;
            Ok(ok(
                json!({"document_sha256":crypto::hash(&doc),"document":doc,"staff_access_enabled":false}),
            ))
        }
        _ => Err(missing()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_explanations_do_not_admit_key_material() {
        assert!(text("Investigate the retained payout status").is_ok());
        for s in [
            "Bearer abcdef",
            "otpauth://secret",
            "private_key data",
            "password=abc",
            &"a".repeat(64),
        ] {
            assert!(text(s).is_err());
        }
    }
    #[test]
    fn notes_reject_hidden_controls_and_unbounded_content() {
        for s in [
            "",
            " padding",
            "line\nfeed",
            "hidden\u{202e}",
            &"x".repeat(241),
        ] {
            assert!(text(s).is_err());
        }
        assert!(text(&"x".repeat(240)).is_ok());
    }
    #[test]
    fn consent_requires_a_human_owner_or_admin() {
        for role in [
            "owner",
            "admin",
            "developer",
            "operator",
            "finance",
            "approver",
            "auditor",
        ] {
            let a = signers::Actor {
                org: Uuid::nil(),
                user: Uuid::nil(),
                key: None,
                role,
                request: Uuid::nil(),
                environment: "local",
            };
            assert_eq!(consent(&a).is_ok(), matches!(role, "owner" | "admin"));
            let key = signers::Actor {
                key: Some(Uuid::nil()),
                ..a
            };
            assert!(consent(&key).is_err());
        }
    }
}
