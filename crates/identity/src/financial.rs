//! Azums-mediated fixture policy gates. External unrestricted keys remain monitor-only.
use super::*;
use azums_signer::payout::{FinancialAuthorization, Template};
use serde::{Deserialize, Serialize};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    expected_revision: i64,
    enabled: bool,
    halted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    expected_revision: i64,
    asset_id: String,
    asset_version: String,
    recipients: Vec<String>,
    wallet_ids: Vec<Uuid>,
    per_transfer_raw: String,
    daily_limit_raw: String,
    approval_roles: Vec<String>,
    max_authorizations_per_minute: i64,
    authorization_ttl_seconds: i64,
    valid_for_seconds: i64,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn rules(row: &db::postgres::PgRow) -> Result<Policy> {
    let doc: Value =
        serde_json::from_str(&row.try_get::<String, _>("document")?).map_err(|_| internal())?;
    serde_json::from_value(doc["rules"].clone()).map_err(|_| internal())
}
async fn clock(conn: &mut PgConnection) -> Result<i64> {
    Ok(
        db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
            .fetch_one(conn)
            .await?,
    )
}
async fn settings(conn: &mut PgConnection, org: Uuid) -> Result<(bool, bool, i64)> {
    Ok(db::query_as(
        "SELECT enabled,halted,revision FROM financial_controls WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_optional(conn)
    .await?
    .unwrap_or((false, false, 0)))
}
fn control_view((enabled, halted, revision): (bool, bool, i64)) -> Value {
    json!({"enabled":enabled,"halted":halted,"revision":revision,"mode":if enabled{"azums_path_fixture_gated"}else{"monitor_only"},"external_signer_enforcement":"monitor_only","certified_signer_routes":0,"live_payments_enabled":false})
}
async fn latest(
    conn: &mut PgConnection,
    org: Uuid,
    asset: &str,
    version: &str,
) -> Result<Option<db::postgres::PgRow>> {
    Ok(db::query("SELECT * FROM financial_policies WHERE organization_id=$1 AND asset_id=$2 AND asset_version=$3 ORDER BY revision DESC LIMIT 1").bind(org).bind(asset).bind(version).fetch_optional(conn).await?)
}
async fn event(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    let payload:String=db::query_scalar("SELECT to_jsonb(a)::text FROM financial_authorizations a WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *conn).await?;
    db::query("INSERT INTO financial_events(id,organization_id,authorization_id,revision,payload,payload_sha256) SELECT $1,organization_id,id,revision,$2,$3 FROM financial_authorizations WHERE organization_id=$4 AND id=$5").bind(Uuid::new_v4()).bind(&payload).bind(crypto::hash(&payload)).bind(org).bind(id).execute(conn).await?;
    Ok(())
}
/// Caller holds the canonical organization lock. The reservation and payout approval commit together.
pub(super) async fn reserve(
    conn: &mut PgConnection,
    a: &signers::Actor<'_>,
    t: &mut Template,
) -> Result<()> {
    let (enabled, halted, control_revision) = settings(conn, a.org).await?;
    if halted {
        return Err(denied("financial policy halt active"));
    }
    if !enabled {
        return Ok(());
    }
    let p = latest(conn, a.org, &t.asset_id, &t.asset_version)
        .await?
        .ok_or_else(|| denied("no current financial policy for asset"))?;
    let policy = rules(&p)?;
    let time = clock(conn).await?;
    if !policy.recipients.contains(&t.recipient_reference)
        || !policy.wallet_ids.contains(&t.wallet_id)
        || !policy.approval_roles.iter().any(|v| v == a.role)
    {
        return Err(denied("recipient source or approval role denied by policy"));
    }
    let day = time.div_euclid(86400);
    let (within_transfer,within_budget,within_rate):(bool,bool,bool)=db::query_as("SELECT $4::numeric<=$5::numeric,coalesce(sum(amount_raw::numeric) FILTER(WHERE budget_day=$3 AND state<>'released'),0)+$4::numeric<=$6::numeric,count(*) FILTER(WHERE created_at>=date_trunc('minute',clock_timestamp()))<$7 FROM financial_authorizations WHERE organization_id=$1 AND asset_id=$2 AND asset_version=$8").bind(a.org).bind(&t.asset_id).bind(day).bind(&t.amount_raw).bind(&policy.per_transfer_raw).bind(&policy.daily_limit_raw).bind(policy.max_authorizations_per_minute).bind(&t.asset_version).fetch_one(&mut *conn).await?;
    if !within_transfer {
        return Err(denied("financial per-transfer limit exceeded"));
    }
    if !within_budget {
        return Err(denied("financial daily budget exhausted"));
    }
    if !within_rate {
        return Err(denied("financial authorization rate exhausted"));
    }
    let end = financial_model::expiry(
        time,
        t.expires_at,
        p.try_get("expires_at")?,
        policy.authorization_ttl_seconds,
    )
    .ok_or_else(|| denied("financial policy or authorization expired"))?;
    t.expires_at = end;
    let grant = FinancialAuthorization {
        id: Uuid::new_v4(),
        policy_id: p.try_get("id")?,
        policy_revision: p.try_get("revision")?,
        policy_sha256: p.try_get("document_sha256")?,
        control_revision,
        expires_at: end,
    };
    t.financial_authorization = Some(grant.clone());
    db::query("INSERT INTO financial_authorizations(id,organization_id,payout_id,policy_id,policy_revision,policy_sha256,control_revision,asset_id,asset_version,network_id,recipient_reference,amount_raw,budget_day,template_sha256,expires_at,approved_by,approval_role) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)").bind(grant.id).bind(a.org).bind(t.payout_id).bind(grant.policy_id).bind(grant.policy_revision).bind(&grant.policy_sha256).bind(control_revision).bind(&t.asset_id).bind(&t.asset_version).bind(&t.network_id).bind(&t.recipient_reference).bind(&t.amount_raw).bind(day).bind(crypto::hash(&encode(t)?)).bind(end).bind(a.user).bind(a.role).execute(&mut *conn).await?;
    event(conn, a.org, grant.id).await?;
    audit(conn,Some(a.org),a.user,"financial.fixture_reserved",t.payout_id,a.request,json!({"authorization_id":grant.id,"policy_sha256":grant.policy_sha256,"actual_funds_reserved":false})).await
}
pub(super) async fn permitted(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<bool> {
    let (enabled, halted, revision) = settings(conn, org).await?;
    if halted {
        return Ok(false);
    }
    let raw: Option<String> =
        db::query_scalar("SELECT template FROM payouts WHERE organization_id=$1 AND id=$2")
            .bind(org)
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
    let Some(raw) = raw else { return Ok(!enabled) };
    let t: Template = serde_json::from_str(&raw).map_err(|_| internal())?;
    let Some(g) = &t.financial_authorization else {
        return Ok(!enabled);
    };
    if !enabled || halted || g.control_revision != revision || g.expires_at <= clock(conn).await? {
        return Ok(false);
    }
    let Some(p) = latest(conn, org, &t.asset_id, &t.asset_version).await? else {
        return Ok(false);
    };
    let policy = rules(&p)?;
    if p.try_get::<Uuid, _>("id")? != g.policy_id
        || p.try_get::<String, _>("document_sha256")? != g.policy_sha256
        || p.try_get::<i64, _>("revision")? != g.policy_revision
    {
        return Ok(false);
    }
    let permitted:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM financial_authorizations f JOIN payouts p ON p.organization_id=f.organization_id AND p.id=f.payout_id JOIN iam_memberships m ON m.organization_id=f.organization_id AND m.user_id=f.approved_by WHERE f.organization_id=$1 AND f.payout_id=$2 AND f.id=$3 AND f.state='reserved' AND f.template_sha256=$4 AND f.control_revision=$5 AND f.expires_at>extract(epoch FROM clock_timestamp()) AND m.active AND m.role=f.approval_role)").bind(org).bind(id).bind(g.id).bind(crypto::hash(&encode(&t)?)).bind(revision).fetch_one(&mut *conn).await?;
    if !permitted {
        return Ok(false);
    }
    let role = db_role(&t, conn, org).await?;
    Ok(policy.approval_roles.contains(&role))
}
async fn db_role(t: &Template, conn: &mut PgConnection, org: Uuid) -> Result<String> {
    Ok(db::query_scalar("SELECT approval_role FROM financial_authorizations WHERE organization_id=$1 AND payout_id=$2").bind(org).bind(t.payout_id).fetch_one(conn).await?)
}
pub(super) async fn consume(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    if !permitted(conn, org, id).await? {
        return Err(denied(
            "financial authorization changed or already consumed",
        ));
    }
    let changed:Option<Uuid>=db::query_scalar("UPDATE financial_authorizations SET state='consumed',revision=revision+1,updated_at=clock_timestamp() WHERE organization_id=$1 AND payout_id=$2 AND state='reserved' RETURNING id").bind(org).bind(id).fetch_optional(&mut *conn).await?;
    if let Some(id) = changed {
        event(conn, org, id).await?
    }
    Ok(())
}
pub(super) async fn settle(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    let row:Option<(Uuid,String,String,bool,bool)>=db::query_as("SELECT f.id,f.state,p.state,p.signed_envelope IS NOT NULL,p.dispatch_attempts=1 FROM financial_authorizations f JOIN payouts p ON p.organization_id=f.organization_id AND p.id=f.payout_id WHERE f.organization_id=$1 AND f.payout_id=$2").bind(org).bind(id).fetch_optional(&mut *conn).await?;
    let Some((auth, old, state, signed, dispatched)) = row else {
        return Ok(());
    };
    let target = if state == "action_required_fixture" && old == "spent_fixture" {
        Some("consumed")
    } else {
        financial_model::terminal(&state, signed, dispatched)
    };
    if let Some(target) = target.filter(|s| *s != old) {
        db::query("UPDATE financial_authorizations SET state=$1,revision=revision+1,updated_at=clock_timestamp() WHERE organization_id=$2 AND id=$3").bind(target).bind(org).bind(auth).execute(&mut *conn).await?;
        event(conn, org, auth).await?;
    }
    Ok(())
}
pub(super) async fn route(
    conn: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("financial fixtures restricted to development"));
    }
    if rest == ["financial", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"fixture_only","budget_contract":"authorization-day-principal-v1","external_signer_enforcement":"monitor_only","certified_signer_routes":0,"live_payments_enabled":false,"actual_funds_reserved":false,"billing_enabled":false,"maximum_policy_recipients":20,"maximum_policy_wallets":50}),
        ));
    }
    if rest == ["financial", "control"] {
        let current = settings(conn, a.org).await?;
        if method == Method::GET {
            return Ok(ok(json!({"control":control_view(current)})));
        }
        if method == Method::PATCH {
            human(&a)?;
            let v: Control = parse(body)?;
            if v.expected_revision != current.2 {
                return Err(conflict("financial control revision changed"));
            }
            if current.0 && !v.enabled {
                return Err(denied("enabled financial gates cannot be downgraded"));
            }
            if current.2 == 0 {
                db::query("INSERT INTO financial_controls(organization_id,enabled,halted,updated_by) VALUES($1,$2,$3,$4)").bind(a.org).bind(v.enabled).bind(v.halted).bind(a.user).execute(&mut *conn).await?;
            } else {
                db::query("UPDATE financial_controls SET enabled=$1,halted=$2,revision=revision+1,updated_by=$3,updated_at=clock_timestamp() WHERE organization_id=$4").bind(v.enabled).bind(v.halted).bind(a.user).bind(a.org).execute(&mut *conn).await?;
            }
            audit(
                conn,
                Some(a.org),
                a.user,
                "financial.fixture_control_updated",
                a.org,
                a.request,
                json!({"enabled":v.enabled,"halted":v.halted}),
            )
            .await?;
            return Ok(ok(
                json!({"control":control_view(settings(conn,a.org).await?)}),
            ));
        }
    }
    if rest == ["financial", "policies"] {
        if method == Method::GET {
            let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(p)::text FROM financial_policies p WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 100").bind(a.org).fetch_all(&mut *conn).await?;
            let current:Vec<String>=db::query_scalar("SELECT DISTINCT ON(asset_id,asset_version) to_jsonb(p)::text FROM financial_policies p WHERE organization_id=$1 ORDER BY asset_id,asset_version,revision DESC").bind(a.org).fetch_all(conn).await?;
            return Ok(ok(
                json!({"policies":rows.iter().map(|r|serde_json::from_str::<Value>(r).map_err(|_|internal())).collect::<Result<Vec<_>>>()?,"current_policies":current.iter().map(|r|serde_json::from_str::<Value>(r).map_err(|_|internal())).collect::<Result<Vec<_>>>()?,"limit":100}),
            ));
        }
        if method == Method::POST {
            human(&a)?;
            let mut v: Policy = parse(body)?;
            let asset = azums_registry::asset(&v.asset_id, &v.asset_version).map_err(bad)?;
            azums_registry::to_decimal(&v.per_transfer_raw, &asset).map_err(bad)?;
            if v.per_transfer_raw == "0"
                || v.daily_limit_raw.is_empty()
                || v.daily_limit_raw.len() > 80
                || v.daily_limit_raw.starts_with('0')
                || !v.daily_limit_raw.bytes().all(|b| b.is_ascii_digit())
                || !(1..=20).contains(&v.recipients.len())
                || !(1..=50).contains(&v.wallet_ids.len())
                || v.approval_roles.is_empty()
                || v.approval_roles.len() > 3
                || !(1..=1000).contains(&v.max_authorizations_per_minute)
                || !(1..=300).contains(&v.authorization_ttl_seconds)
                || !(1..=86400).contains(&v.valid_for_seconds)
            {
                return Err(bad("bounded canonical financial policy required"));
            }
            if !v
                .recipients
                .iter()
                .all(|r| azums_signer::fixture_reference(r, "fixture_wallet_"))
                || !v
                    .approval_roles
                    .iter()
                    .all(|r| matches!(r.as_str(), "owner" | "admin" | "approver"))
            {
                return Err(bad("fixture recipients and human approval roles required"));
            }
            for wallet in &v.wallet_ids {
                let valid:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM customer_wallets WHERE organization_id=$1 AND id=$2 AND network_id=$3 AND state='provisioned_fixture')").bind(a.org).bind(wallet).bind(&asset.network_id).fetch_one(&mut *conn).await?;
                if !valid {
                    return Err(denied("policy source wallet unavailable in tenant network"));
                }
            }
            v.recipients.sort();
            v.recipients.dedup();
            v.wallet_ids.sort();
            v.wallet_ids.dedup();
            v.approval_roles.sort();
            v.approval_roles.dedup();
            let revision = latest(conn, a.org, &v.asset_id, &v.asset_version)
                .await?
                .map(|r| r.try_get::<i64, _>("revision"))
                .transpose()?
                .unwrap_or(0);
            if revision != v.expected_revision {
                return Err(conflict("financial policy revision changed"));
            }
            let id = Uuid::new_v4();
            let end = clock(conn).await? + v.valid_for_seconds;
            let raw = encode(
                &json!({"policy_id":id,"organization_id":a.org,"environment":a.environment,"network_id":asset.network_id,"revision":revision+1,"expires_at":end,"rules":v}),
            )?;
            let digest = crypto::hash(&raw);
            db::query("INSERT INTO financial_policies(id,organization_id,asset_id,asset_version,network_id,revision,document,document_sha256,expires_at,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)").bind(id).bind(a.org).bind(v.asset_id).bind(v.asset_version).bind(asset.network_id).bind(revision+1).bind(&raw).bind(&digest).bind(end).bind(a.user).execute(&mut *conn).await?;
            audit(
                conn,
                Some(a.org),
                a.user,
                "financial.fixture_policy_version_created",
                id,
                a.request,
                json!({"revision":revision+1,"policy_sha256":digest}),
            )
            .await?;
            return Ok(created(
                json!({"policy_id":id,"revision":revision+1,"policy_sha256":digest,"expires_at":end}),
            ));
        }
    }
    if rest == ["financial", "budgets"] && method == Method::GET {
        let day = clock(conn).await?.div_euclid(86400);
        let rows:Vec<String>=db::query_scalar("SELECT json_build_object('asset_id',asset_id,'asset_version',asset_version,'network_id',network_id,'budget_day',budget_day,'held_raw',coalesce(sum(amount_raw::numeric) FILTER(WHERE state IN ('reserved','consumed')),0)::text,'spent_fixture_raw',coalesce(sum(amount_raw::numeric) FILTER(WHERE state='spent_fixture'),0)::text,'released_raw',coalesce(sum(amount_raw::numeric) FILTER(WHERE state='released'),0)::text,'issued_count',count(*))::text FROM financial_authorizations WHERE organization_id=$1 AND budget_day=$2 GROUP BY asset_id,asset_version,network_id,budget_day ORDER BY asset_id,asset_version").bind(a.org).bind(day).fetch_all(conn).await?;
        return Ok(ok(
            json!({"budget_day":day,"budgets":rows.iter().map(|s|serde_json::from_str::<Value>(s).map_err(|_|internal())).collect::<Result<Vec<_>>>()?,"source":"canonical_authorization_reservations","actual_funds_reserved":false,"actual_principal_settled":false}),
        ));
    }
    if rest.get(1) == Some(&"authorizations") && method == Method::GET {
        let selected = rest.get(2).map(|v| uid(v)).transpose()?;
        if rest.len() == 4 && rest[3] == "events" {
            let id = selected.ok_or_else(missing)?;
            let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM financial_authorizations WHERE organization_id=$1 AND id=$2)").bind(a.org).bind(id).fetch_one(&mut *conn).await?;
            if !exists {
                return Err(missing());
            }
            let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(e)::text FROM financial_events e WHERE organization_id=$1 AND authorization_id=$2 ORDER BY revision").bind(a.org).bind(id).fetch_all(conn).await?;
            return Ok(ok(
                json!({"events":rows.iter().map(|s|serde_json::from_str::<Value>(s).map_err(|_|internal())).collect::<Result<Vec<_>>>()?}),
            ));
        }
        let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(f)::text FROM financial_authorizations f WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id LIMIT 100").bind(a.org).bind(selected).fetch_all(conn).await?;
        if selected.is_some() && rows.is_empty() {
            return Err(missing());
        }
        return Ok(ok(
            json!({"authorizations":rows.iter().map(|s|serde_json::from_str::<Value>(s).map_err(|_|internal())).collect::<Result<Vec<_>>>()?,"limit":100,"external_signer_enforcement":"monitor_only"}),
        ));
    }
    Err(missing())
}
fn human(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
        Err(denied(
            "owner/admin MFA required for financial policy control",
        ))
    } else {
        Ok(())
    }
}
