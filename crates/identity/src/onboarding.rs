//! Sandbox declarations and fixture KYB; no real compliance or plan eligibility.
use super::*;
use serde::Deserialize;

const NOTICE: &str = "sandbox-onboarding-v1";
const CATALOG: &str = "sandbox-catalog-v1";
const MODELS: [&str; 4] = [
    "payment_fintech",
    "merchant_platform",
    "business_payouts",
    "other",
];
pub(super) struct Actor<'a> {
    pub org: Uuid,
    pub user: Uuid,
    pub role: &'a str,
    pub service_key: bool,
    pub request: Uuid,
}
pub(super) fn blockers() -> Value {
    json!([
        "production_release_disabled",
        "legal_approval_missing",
        "real_compliance_approval_missing",
        "security_approval_missing",
        "production_plan_eligibility_missing"
    ])
}
fn catalog() -> Value {
    json!({"version":CATALOG,"pricing_status":"not_a_commercial_tariff","plans":[
        {"id":"sandbox_free","name":"Developer sandbox","price":null,"currency":null,"production_eligible":false},
        {"id":"evaluation","name":"Evaluation workspace","price":null,"currency":null,"production_eligible":false}
    ]})
}
fn allowed(role: &str, service: bool, finance: bool) -> bool {
    !service && (matches!(role, "owner" | "admin") || finance && role == "finance")
}
fn require_write(actor: &Actor<'_>, finance: bool) -> Result<()> {
    if !allowed(actor.role, actor.service_key, finance) {
        return Err(denied(
            "an authorized MFA user session is required for onboarding changes",
        ));
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    business_name: String,
    country_code: String,
    business_model: String,
    sandbox_notice_version: String,
    sandbox_notice_accepted: bool,
    expected_revision: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    plan_id: String,
    catalog_version: String,
    expected_revision: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submit {
    expected_revision: i64,
}
fn profile_values(input: &Profile) -> Result<(String, String)> {
    let business = input.business_name.trim().to_owned();
    let country = input.country_code.trim().to_ascii_uppercase();
    if !(2..=120).contains(&business.chars().count())
        || business.chars().any(char::is_control)
        || country.len() != 2
        || !country.bytes().all(|c| c.is_ascii_uppercase())
        || !MODELS.contains(&input.business_model.as_str())
        || !input.sandbox_notice_accepted
        || input.sandbox_notice_version != NOTICE
    {
        return Err(bad(
            "valid business declaration and current sandbox notice acknowledgment required",
        ));
    }
    Ok((business, country))
}
async fn ensure(conn: &mut PgConnection, org: Uuid) -> Result<()> {
    db::query(
        "INSERT INTO organization_onboarding(organization_id) VALUES($1) ON CONFLICT DO NOTHING",
    )
    .bind(org)
    .execute(conn)
    .await?;
    Ok(())
}
async fn model(conn: &mut PgConnection, actor: &Actor<'_>) -> Result<Value> {
    let row=db::query("SELECT o.revision,o.profile_revision,o.business_name,o.country_code,o.business_model,o.sandbox_notice_version,o.selected_plan_id,o.plan_catalog_version,o.current_submission_id,k.status AS kyb_status,k.case_ref FROM organization_onboarding o LEFT JOIN iam_kyb_submissions k ON k.organization_id=o.organization_id AND k.id=o.current_submission_id WHERE o.organization_id=$1")
        .bind(actor.org).fetch_one(conn).await?;
    let business: Option<String> = row.try_get("business_name")?;
    let country: Option<String> = row.try_get("country_code")?;
    let business_model: Option<String> = row.try_get("business_model")?;
    let notice: Option<String> = row.try_get("sandbox_notice_version")?;
    let selected: Option<String> = row.try_get("selected_plan_id")?;
    let mut missing = vec![];
    if business.is_none() || country.is_none() || business_model.is_none() {
        missing.push("business_profile");
    }
    if notice.as_deref() != Some(NOTICE) {
        missing.push("sandbox_notice");
    }
    if selected.is_none() {
        missing.push("sandbox_plan");
    }
    Ok(
        json!({"organization_id":actor.org,"revision":row.try_get::<i64,_>("revision")?,"profile_revision":row.try_get::<i64,_>("profile_revision")?,
        "profile":{"business_name":business,"country_code":country,"business_model":business_model,"declaration_only":true},
        "sandbox_notice":{"required_version":NOTICE,"acknowledged_version":notice},"selected_plan_id":selected,"catalog":catalog(),
        "sandbox_setup":{"ready":missing.is_empty(),"missing":missing},
        "kyb":{"mode":"local_fixture","status":row.try_get::<Option<String>,_>("kyb_status")?.unwrap_or_else(||"not_submitted".into()),"submission_id":row.try_get::<Option<Uuid>,_>("current_submission_id")?,"case_reference":row.try_get::<Option<String>,_>("case_ref")?,"real_business_verification":false},
        "workspace_mode":"sandbox","live_mode_available":false,"production_eligibility":{"allowed":false,"blockers":blockers()},
        "actions":{"edit_profile":allowed(actor.role,actor.service_key,false),"select_plan":allowed(actor.role,actor.service_key,true),"submit_kyb":allowed(actor.role,actor.service_key,false)}}),
    )
}
pub(super) async fn route(
    conn: &mut PgConnection,
    actor: Actor<'_>,
    method: &Method,
    rest: &[&str],
    body: Value,
) -> Result<Reply> {
    ensure(conn, actor.org).await?;
    if rest == ["onboarding"] && method == Method::GET {
        return Ok(ok(json!({"onboarding":model(conn,&actor).await?})));
    }
    let row=db::query("SELECT revision,profile_revision,business_name,country_code,business_model,sandbox_notice_version,current_submission_id FROM organization_onboarding WHERE organization_id=$1 FOR UPDATE").bind(actor.org).fetch_one(&mut *conn).await?;
    let revision: i64 = row.try_get("revision")?;
    match rest {
        ["onboarding", "profile"] => {
            require_write(&actor, false)?;
            let input: Profile = parse(body)?;
            let (business, country) = profile_values(&input)?;
            if input.expected_revision != revision {
                return Err(conflict("onboarding changed; refresh before saving"));
            }
            db::query("UPDATE organization_onboarding SET business_name=$1,country_code=$2,business_model=$3,sandbox_notice_version=$4,acknowledged_by=$5,revision=revision+1,profile_revision=profile_revision+1,current_submission_id=NULL,updated_at=now() WHERE organization_id=$6")
                .bind(business).bind(country).bind(input.business_model).bind(NOTICE).bind(actor.user).bind(actor.org).execute(&mut *conn).await?;
            audit(conn,Some(actor.org),actor.user,"onboarding.profile_updated",actor.org,actor.request,json!({"revision":revision+1,"source":"customer_declaration","prior_review_invalidated":true})).await?;
        }
        ["onboarding", "plan"] => {
            require_write(&actor, true)?;
            let input: Plan = parse(body)?;
            if input.expected_revision != revision {
                return Err(conflict(
                    "onboarding changed; refresh before selecting a plan",
                ));
            }
            if input.catalog_version != CATALOG
                || !matches!(input.plan_id.as_str(), "sandbox_free" | "evaluation")
            {
                return Err(bad(
                    "select a current sandbox plan; no production tariff is available",
                ));
            }
            db::query("UPDATE organization_onboarding SET selected_plan_id=$1,plan_catalog_version=$2,plan_selected_by=$3,revision=revision+1,updated_at=now() WHERE organization_id=$4").bind(&input.plan_id).bind(CATALOG).bind(actor.user).bind(actor.org).execute(&mut *conn).await?;
            audit(conn,Some(actor.org),actor.user,"onboarding.plan_selected",actor.org,actor.request,json!({"plan_id":input.plan_id,"catalog_version":CATALOG,"production_eligible":false})).await?;
        }
        ["onboarding", "kyb"] if method == Method::POST => {
            require_write(&actor, false)?;
            let input: Submit = parse(body)?;
            if input.expected_revision != revision {
                return Err(conflict("onboarding changed; refresh before submitting"));
            }
            if row.try_get::<Option<String>, _>("business_name")?.is_none()
                || row
                    .try_get::<Option<String>, _>("sandbox_notice_version")?
                    .as_deref()
                    != Some(NOTICE)
            {
                return Err(bad(
                    "complete the business declaration and sandbox notice first",
                ));
            }
            if row
                .try_get::<Option<Uuid>, _>("current_submission_id")?
                .is_some()
            {
                return Err(conflict(
                    "this profile already has a review submission; edit the declaration for a new version",
                ));
            }
            let id = Uuid::new_v4();
            let snapshot = json!({"business_name":row.try_get::<String,_>("business_name")?,"country_code":row.try_get::<String,_>("country_code")?,"business_model":row.try_get::<String,_>("business_model")?,"sandbox_notice_version":NOTICE});
            db::query("INSERT INTO iam_kyb_submissions(id,organization_id,profile_revision,snapshot,submitted_by,status) VALUES($1,$2,$3,$4::jsonb,$5,'submitted')")
                .bind(id).bind(actor.org).bind(row.try_get::<i64,_>("profile_revision")?).bind(snapshot.to_string()).bind(actor.user).execute(&mut *conn).await?;
            db::query("UPDATE organization_onboarding SET current_submission_id=$1,revision=revision+1,updated_at=now() WHERE organization_id=$2").bind(id).bind(actor.org).execute(&mut *conn).await?;
            audit(
                conn,
                Some(actor.org),
                actor.user,
                "onboarding.kyb_submitted",
                id,
                actor.request,
                json!({"source":"local_fixture","real_business_verification":false}),
            )
            .await?;
            return Ok(created(
                json!({"submission_id":id,"onboarding":model(conn,&actor).await?}),
            ));
        }
        ["onboarding", "kyb"] | ["onboarding", "kyb", _] => {
            let target = rest.get(2).map(|v| uid(v)).transpose()?;
            let rows=db::query("SELECT id,profile_revision,snapshot::text,status,case_ref,to_json(created_at)#>>'{}' AS created_at FROM iam_kyb_submissions WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC LIMIT 20").bind(actor.org).bind(target).fetch_all(&mut *conn).await?;
            if target.is_some() && rows.is_empty() {
                return Err(missing());
            }
            let mut submissions = vec![];
            for r in rows {
                let s: String = r.try_get("snapshot")?;
                submissions.push(json!({"id":r.try_get::<Uuid,_>("id")?,"profile_revision":r.try_get::<i64,_>("profile_revision")?,"snapshot":serde_json::from_str::<Value>(&s).map_err(|_|internal())?,"status":r.try_get::<String,_>("status")?,"case_reference":r.try_get::<Option<String>,_>("case_ref")?,"created_at":r.try_get::<String,_>("created_at")?,"source":"local_fixture","real_business_verification":false}));
            }
            return Ok(ok(json!({"submissions":submissions,"limit":20})));
        }
        _ => return Err(missing()),
    }
    Ok(ok(json!({"onboarding":model(conn,&actor).await?})))
}

pub async fn review_fixture(
    pool: &PgPool,
    config: &Config,
    org: Uuid,
    submission: Uuid,
    decision: &str,
    reference: &str,
) -> std::result::Result<Value, &'static str> {
    if !matches!(config.environment.as_str(), "local" | "sandbox") || !config.faults_enabled {
        return Err("sandbox review fixture disabled");
    }
    let suffix = reference
        .strip_prefix("fixture_case_")
        .ok_or("fixture case reference required")?;
    if suffix.is_empty()
        || suffix.len() > 48
        || !suffix
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || !matches!(
            decision,
            "in_review" | "fixture_approved" | "fixture_rejected"
        )
    {
        return Err("valid fixture review decision and case reference required");
    }
    let result:Result<Value>=async {
        let mut tx=pool.begin().await?;
        db::query("SELECT id FROM organizations WHERE id=$1 AND status='active' FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
        let row=db::query("SELECT k.status,k.case_ref FROM iam_kyb_submissions k JOIN organization_onboarding o ON o.organization_id=k.organization_id AND o.current_submission_id=k.id AND o.profile_revision=k.profile_revision WHERE k.organization_id=$1 AND k.id=$2 FOR UPDATE OF k,o").bind(org).bind(submission).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
        let before:String=row.try_get("status")?;let case:Option<String>=row.try_get("case_ref")?;
        let replayed=before==decision && case.as_deref()==Some(reference);
        if !replayed {
            let valid=before=="submitted" && decision=="in_review" || before=="in_review" && matches!(decision,"fixture_approved"|"fixture_rejected") && case.as_deref()==Some(reference);
            if !valid {return Err(conflict("review transition is stale, terminal or uses a different case"));}
            db::query("UPDATE iam_kyb_submissions SET status=$1,case_ref=$2,reviewed_at=now() WHERE organization_id=$3 AND id=$4").bind(decision).bind(reference).bind(org).bind(submission).execute(&mut *tx).await?;
            db::query("UPDATE organization_onboarding SET revision=revision+1,updated_at=now() WHERE organization_id=$1").bind(org).execute(&mut *tx).await?;
            audit(&mut tx,Some(org),Uuid::nil(),"onboarding.kyb_fixture_reviewed",submission,Uuid::new_v4(),json!({"actor_type":"development_fixture_operator","decision":decision,"case_reference":reference,"real_business_verification":false})).await?;
        }
        tx.commit().await?;
        Ok(json!({"organization_id":org,"submission_id":submission,"status":decision,"replayed":replayed,"mode":"local_fixture","real_business_verification":false,"production_enabled":false}))
    }.await;
    result.map_err(|_|"fixture review failed; verify current organization, submission, status and case reference")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn management_roles_require_human_and_finance_only_selects_plan() {
        for role in [
            "owner",
            "admin",
            "developer",
            "operator",
            "finance",
            "approver",
            "auditor",
            "unknown",
        ] {
            assert_eq!(
                allowed(role, false, false),
                matches!(role, "owner" | "admin")
            );
            assert_eq!(
                allowed(role, false, true),
                matches!(role, "owner" | "admin" | "finance")
            );
            assert!(!allowed(role, true, true));
        }
    }
    #[test]
    fn no_catalog_entry_or_fixture_can_make_production_eligible() {
        let c = catalog();
        assert_eq!(c["plans"].as_array().map(Vec::len), Some(2));
        for plan in c["plans"].as_array().into_iter().flatten() {
            assert_eq!(plan["production_eligible"], false);
            assert!(plan["price"].is_null());
        }
        assert!(blockers().as_array().is_some_and(|b| b.len() == 5));
    }
}
