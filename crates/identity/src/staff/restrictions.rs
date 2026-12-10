//! Explicitly granted staff transitions. No customer signing or funds authority.
use super::*;
pub(super) const PERMISSION: &str = "internal.organizations.restrict";
pub(super) fn path(path: &str) -> Option<Uuid> {
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    match parts.as_slice() {
        ["v1", "internal", "organizations", org, "restrictions"] => Uuid::parse_str(org).ok(),
        _ => None,
    }
}
pub(super) async fn granted(conn: &mut PgConnection, user: Uuid) -> Result<bool> {
    Ok(db::query_scalar("SELECT COALESCE((SELECT granted FROM iam_staff_restriction_grants WHERE user_id=$1 ORDER BY recorded_at DESC,id DESC LIMIT 1),false)").bind(user).fetch_one(conn).await?)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    expected_revision: i64,
    state: String,
    reason: String,
    case_reference: String,
}
fn transition(from: &str, to: &str) -> bool {
    match from {
        "active" | "reinstated" => {
            matches!(to, "under_review" | "restricted" | "suspended" | "active") && from != to
        }
        "under_review" => matches!(to, "restricted" | "suspended" | "reinstated"),
        "restricted" => matches!(to, "under_review" | "suspended" | "reinstated"),
        "suspended" => matches!(to, "under_review" | "reinstated"),
        _ => false,
    }
}
async fn current(conn: &mut PgConnection, org: Uuid) -> Result<(String, i64)> {
    let status: String =
        db::query_scalar("SELECT status FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(missing)?;
    let latest:Option<(String,i64)>=db::query_as("SELECT state,revision FROM organization_restriction_history WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1").bind(org).fetch_optional(&mut *conn).await?;
    Ok(latest.unwrap_or((status, 0)))
}
async fn view(conn: &mut PgConnection, org: Uuid, can_write: bool) -> Result<Value> {
    let (state, revision) = current(conn, org).await?;
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'revision',revision,'previous_revision',previous_revision,'previous_state',previous_state,'state',state,'reason',reason,'case_reference',case_reference,'actor_id',created_by,'request_id',request_id,'created_at',created_at)::text FROM organization_restriction_history WHERE organization_id=$1 ORDER BY revision DESC LIMIT 50").bind(org).fetch_all(&mut *conn).await?;
    let allowed: bool =
        db::query_scalar("SELECT allowed FROM organization_financial_admission WHERE id=$1")
            .bind(org)
            .fetch_one(&mut *conn)
            .await?;
    Ok(
        json!({"organization_id":org,"state":state,"revision":revision,"new_financial_work_allowed":allowed,"can_write":can_write,"history":rows.iter().map(|s|serde_json::from_str::<Value>(s).map_err(|_|internal())).collect::<Result<Vec<_>>>()?,"limit":50,"recent_mfa_required":true,"customer_signing_authority_granted":false,"real_money_enabled":false}),
    )
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    org: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if !matches!(*method, Method::GET | Method::POST) {
        return Err(missing());
    }
    let mut conn = state.pool.acquire().await?;
    let first = record(&mut conn, h, &state.config, true).await?;
    let user: Uuid = first.try_get("user_id")?;
    rate(
        &mut conn,
        &format!(
            "staff-restrictions:{user}:{}",
            if method == Method::GET {
                "read"
            } else {
                "write"
            }
        ),
        if method == Method::GET { 120 } else { 30 },
    )
    .await?;
    drop(conn);
    let mut tx = state.pool.begin().await?;
    // Financial admission locks the organization before creator user FKs.
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(missing)?;
    db::query("SELECT id FROM iam_users WHERE id=$1 FOR UPDATE")
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
    let actor = record(&mut tx, h, &state.config, true).await?;
    if !actor.try_get::<bool, _>("platform_read")? {
        return Err(denied("platform record permission required"));
    }
    let session: Uuid = actor.try_get("id")?;
    let recent:bool=db::query_scalar("SELECT COALESCE(staff_mfa_verified_at>clock_timestamp()-interval '5 minutes' AND staff_mfa_verified_at<=clock_timestamp(),false) FROM iam_sessions WHERE id=$1 AND user_id=$2 AND audience='staff' AND mfa_verified AND expires_at>clock_timestamp()").bind(session).bind(user).fetch_one(&mut *tx).await?;
    let can_write = granted(&mut tx, user).await?;
    if method == Method::GET {
        let result = view(&mut tx, org, can_write && recent).await?;
        audit(
            &mut tx,
            Some(org),
            user,
            "staff.organization_restrictions_read",
            org,
            request,
            json!({}),
        )
        .await?;
        tx.commit().await?;
        return Ok(result);
    }
    if !can_write {
        return Err(denied("explicit staff restriction permission required"));
    }
    if !recent {
        return Err(denied("verify staff MFA again before this action"));
    }
    let input: Change = parse(body)?;
    let reason = native_financial::text(&input.reason, 2000)?;
    let case = native_financial::text(&input.case_reference, 120)?;
    if reason.chars().count() < 20 || case.chars().count() < 8 || input.expected_revision < 0 {
        return Err(bad(
            "a current revision, documented reason and case reference are required",
        ));
    }
    let k = native_financial::key(h)?;
    let sha=crypto::hash(&json!({"expected_revision":input.expected_revision,"state":input.state,"reason":reason,"case_reference":case}).to_string());
    let (previous, revision) = current(&mut tx, org).await?;
    let old:Option<(String,String,String)>=db::query_as("SELECT request_sha256,result_document,result_sha256 FROM organization_restriction_history WHERE organization_id=$1 AND created_by=$2 AND idempotency_hash=$3").bind(org).bind(user).bind(&k).fetch_optional(&mut *tx).await?;
    if let Some((original, document, digest)) = old {
        if original != sha {
            return Err(conflict("the original restriction request differs"));
        }
        if crypto::hash(&document) != digest {
            return Err(internal());
        }
        let saved = serde_json::from_str(&document).map_err(|_| internal())?;
        tx.commit().await?;
        return Ok(saved);
    }
    if revision != input.expected_revision || !transition(&previous, &input.state) {
        return Err(conflict(
            "review the current organization state and revision",
        ));
    }
    let next = revision
        .checked_add(1)
        .ok_or_else(|| conflict("restriction revision exhausted"))?;
    let id = Uuid::new_v4();
    let result = json!({"id":id,"organization_id":org,"previous_state":previous,"state":input.state,"revision":next,"case_reference":case,"accepted":true,"customer_signing_authority_granted":false,"real_money_enabled":false});
    let document = result.to_string();
    let digest = crypto::hash(&document);
    db::query("INSERT INTO organization_restriction_history(id,organization_id,revision,previous_revision,previous_state,state,reason,case_reference,created_by,staff_session_id,idempotency_hash,request_sha256,request_id,result_document,result_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)").bind(id).bind(org).bind(next).bind(revision).bind(previous).bind(&input.state).bind(reason).bind(&case).bind(user).bind(session).bind(k).bind(sha).bind(request).bind(document).bind(digest).execute(&mut *tx).await?;
    db::query("UPDATE organizations SET status=$2 WHERE id=$1")
        .bind(org)
        .bind(if matches!(input.state.as_str(), "active" | "reinstated") {
            "active"
        } else {
            "suspended"
        })
        .execute(&mut *tx)
        .await?;
    audit(&mut tx,Some(org),user,"staff.organization_restriction_changed",id,request,json!({"state":input.state,"revision":next,"case_reference":case,"customer_signing_authority_granted":false})).await?;
    tx.commit().await?;
    Ok(result)
}

#[cfg(test)]
pub(super) mod tests;
