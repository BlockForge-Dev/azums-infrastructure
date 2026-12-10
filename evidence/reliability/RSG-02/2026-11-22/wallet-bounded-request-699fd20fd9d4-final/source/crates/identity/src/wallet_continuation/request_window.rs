//! Case-specific provider-state reconciliation, not a claim about past prompts.
//! No submit/signing call; old guard/count/history are never updated.
use super::*;

const CASE: &str = "f1577464-b68b-43c1-abc2-da162d1b7f17";
const INTENT: &str = "72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7";
const AUDIT: &str = "319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf";
pub(super) const KIND: &str = "bounded_original_request_not_accepted";

pub(super) struct Disposition {
    pub(super) id: Uuid,
    pub(super) founder_sha: String,
    audit: Value,
}
fn checked_audit(raw: &str) -> std::result::Result<Value, &'static str> {
    if crypto::hash(raw) != AUDIT {
        return Err("reviewed dispatcher audit changed");
    }
    let audit: Value = serde_json::from_str(raw).map_err(|_| "dispatcher audit invalid")?;
    if audit["attempt_id"] != CASE
        || audit["intent_sha256"] != INTENT
        || audit["prepared_and_typed_code_and_inputs_equivalent"] != true
        || audit["does_not_assert_prompt_was_never_approved"] != true
    {
        return Err("original dispatcher/window binding unavailable");
    }
    Ok(audit)
}
pub(super) async fn retained(
    pool: &PgPool,
    g: &Original,
) -> std::result::Result<Option<Disposition>, &'static str> {
    if g.id.to_string() != CASE {
        return Ok(None);
    }
    let row:Option<(Uuid,String,String)>=db::query_as("SELECT id,founder_approval_sha256,dispatcher_audit_document FROM turnkey_original_case_dispositions WHERE attempt_id=$1 AND organization_id=$2 AND owner_id=$3 AND provider_parent=$4")
        .bind(g.id).bind(g.org).bind(g.owner).bind(g.parent).fetch_optional(pool).await.map_err(|_|"retained original-case disposition unavailable")?;
    row.map(|(id, founder_sha, raw)| {
        Ok(Disposition {
            id,
            founder_sha,
            audit: checked_audit(&raw)?,
        })
    })
    .transpose()
}

pub(super) fn proof(
    g: &Original,
    activities: &[Value],
    children: &[Uuid],
    credential_empty: bool,
    review: &Disposition,
    clock: (&str, i64),
    epoch: u64,
) -> std::result::Result<Proof, &'static str> {
    let (date, provider_epoch) = clock;
    let matches =
        super::verified_inventory(g, activities, children, credential_empty, true, epoch)?;
    checked_window_and_activity_coverage(g, activities, provider_epoch, epoch)?;
    if g.id.to_string() != CASE
        || g.intent_sha != INTENT
        || g.state != "unknown"
        || g.dispatches != 1
        || g.activity.is_some()
        || !matches.is_empty()
        || review.audit["request_timestamp_upper_bound_ms"].as_i64() != Some(g.expires_ms)
        || review.audit["organization_id"] != g.org.to_string()
        || review.audit["provider_parent"] != g.parent.to_string()
        || g.before.len() != 1
        || g.before[0].to_string() != "94dbb0ce-1d15-48d1-a834-51f7699c8db0"
    {
        return Err(
            "complete provider coverage and closed exact original request window required; hold without retry",
        );
    }
    let document=json!({"predecessor_id":g.id,"provider_parent":g.parent,"original_intent_sha256":g.intent_sha,
        "observed_epoch":epoch,"complete_activity_inventory":true,"complete_child_inventory":true,
        "credential_lookup_empty":true,"all_activity_states_checked":true,"includes_parent_inception_activity":true,
        "before_sha256":g.before_sha,"after_sha256":g.before_sha,"matching_creation_count":0,
        "original_dispatch_not_reserved":false,"activity_id":null,"activity_status":"no_accepted_original_activity",
        "activity_has_no_result":true,"activity_exact_intent_and_window":false,
        "original_case_disposition_id":review.id,"disposition_approval_sha256":review.founder_sha,
        "dispatcher_audit_sha256":AUDIT,"request_timestamp_upper_bound_ms":g.expires_ms,
        "provider_date_header":date,"provider_clock_epoch":provider_epoch}).to_string();
    Ok(Proof {
        kind: KIND,
        activity: None,
        document,
    })
}

fn checked_window_and_activity_coverage(
    g: &Original,
    activities: &[Value],
    provider_epoch: i64,
    epoch: u64,
) -> std::result::Result<(), &'static str> {
    let names = [
        format!("Azums staging control proof {CASE}"),
        "Azums staging control proof ff2cd097-f846-4453-b395-a2c944c85771".to_owned(),
    ];
    let any_case = activities.iter().any(|a| {
        a.get("intent").and_then(Value::as_object).is_some_and(|v| {
            v.values().any(|v| {
                v["subOrganizationName"]
                    .as_str()
                    .is_some_and(|n| names.iter().any(|s| s == n))
            })
        })
    });
    let inception = activities.iter().any(|a| {
        a["organizationId"] == g.parent.to_string()
            && a["type"] == "ACTIVITY_TYPE_CREATE_ORGANIZATION_V2"
            && a["status"] == "ACTIVITY_STATUS_COMPLETED"
            && super::timestamp_ms(a).is_some_and(|t| t <= g.armed_ms)
    });
    let clock_ok = provider_epoch >= 0
        && (provider_epoch as i128 - epoch as i128).abs() <= 300
        && provider_epoch as i128 * 1000 > g.expires_ms as i128 + 3_900_000
        && epoch as i128 * 1000 > g.expires_ms as i128 + 3_900_000;
    if any_case || !inception || !clock_ok {
        return Err(
            "complete provider coverage and closed exact original request window required; hold without retry",
        );
    }
    // Reject unknown/malformed creation records rather than overlooking a
    // possible original hidden in an unsupported or absent intent shape.
    for a in activities {
        let kind = a["type"].as_str().ok_or("activity type missing")?;
        if kind.starts_with("ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION")
            && (kind != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
                || a.pointer("/intent/createSubOrganizationIntentV8/subOrganizationName")
                    .and_then(Value::as_str)
                    .is_none())
        {
            return Err("creation inventory cannot establish complete original coverage");
        }
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    id: Uuid,
    attempt_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    provider_parent: Uuid,
    original_intent_sha256: String,
    dispatcher_audit_sha256: String,
    founder_approval_sha256: String,
    acknowledges_provider_and_dispatcher_contract: bool,
    issued_epoch: u64,
    expires_epoch: u64,
}
impl Review {
    fn validate(&self, epoch: u64) -> std::result::Result<(), &'static str> {
        if self.id.is_nil()
            || self.id == self.attempt_id
            || self.attempt_id.to_string() != CASE
            || self.organization_id.to_string() != "ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8"
            || self.owner_id.to_string() != "163af4f1-ed18-4aad-ba8f-a791e2464c2e"
            || self.provider_parent.to_string() != "60d45888-5f74-48f4-bfcf-104c6ff09050"
            || self.original_intent_sha256 != INTENT
            || self.dispatcher_audit_sha256 != AUDIT
            || !digest(&self.founder_approval_sha256)
            || !self.acknowledges_provider_and_dispatcher_contract
            || self.issued_epoch == 0
            || self.issued_epoch > epoch
            || self.expires_epoch <= epoch
            || self.expires_epoch <= self.issued_epoch
            || self.expires_epoch - self.issued_epoch > 900
        {
            return Err(
                "fresh exact original-case review required; no past non-approval assertion is inferred",
            );
        }
        Ok(())
    }
}
pub(super) async fn authorize(
    pool: &PgPool,
    config: &Config,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    super::enabled(config)?;
    if std::env::var("AZUMS_ORIGINAL_CASE_REVIEW_ENABLED").as_deref() != Ok("true") {
        return Err("separately reviewed original-case disposition is not activated");
    }
    let r: Review = super::document(path)?;
    r.validate(now())?;
    let request_sha =
        crypto::hash(&serde_json::to_string(&r).map_err(|_| "review encoding failed")?);
    if let Some(retained) = db::query_scalar::<_, String>(
        "SELECT request_sha256 FROM turnkey_original_case_dispositions WHERE id=$1",
    )
    .bind(r.id)
    .fetch_optional(pool)
    .await
    .map_err(|_| "review storage unavailable")?
    {
        if retained != request_sha {
            return Err("retained review cannot be changed");
        }
        println!(
            "{}",
            json!({"disposition_id":r.id,"retained_review":true,"new_creation_authorized":false})
        );
        return Ok(());
    }
    let audit_path = std::env::var("AZUMS_ORIGINAL_DISPATCHER_AUDIT_FILE")
        .map_err(|_| "reviewed static dispatcher audit unavailable")?;
    let raw = std::fs::read(&audit_path).map_err(|_| "dispatcher audit unavailable")?;
    if raw.len() > 8192 {
        return Err("dispatcher audit exceeds bound");
    }
    let raw = String::from_utf8(raw).map_err(|_| "dispatcher audit encoding invalid")?;
    let disposition = Disposition {
        id: r.id,
        founder_sha: r.founder_approval_sha256.clone(),
        audit: checked_audit(&raw)?,
    };
    let g = super::original(pool, r.attempt_id).await?;
    if (g.org, g.owner, g.parent) != (r.organization_id, r.owner_id, r.provider_parent) {
        return Err("original review target changed");
    }
    let file = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
        .map_err(|_| "read-only platform identity unavailable")?;
    let provider = Turnkey::load("staging", Path::new(&file))?;
    let p = super::observe(pool, &provider, &g, Some(&disposition)).await?;
    if p.kind != KIND {
        return Err("provider activity exists; reconcile that original result instead");
    }
    db::query("INSERT INTO turnkey_original_case_dispositions(id,attempt_id,organization_id,owner_id,provider_parent,disposition,original_intent_sha256,dispatcher_audit_document,dispatcher_audit_sha256,founder_approval_sha256,request_sha256,acknowledges_provider_and_dispatcher_contract,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,true,$12,$13,$14,$15)")
        .bind(r.id).bind(r.attempt_id).bind(r.organization_id).bind(r.owner_id).bind(r.provider_parent).bind(KIND).bind(r.original_intent_sha256).bind(raw).bind(AUDIT).bind(r.founder_approval_sha256).bind(request_sha).bind(&p.document).bind(crypto::hash(&p.document)).bind(r.issued_epoch as i64).bind(r.expires_epoch as i64).execute(pool).await.map_err(|_|"original disposition rejected or outcome uncertain; inspect retained review without retry")?;
    println!(
        "{}",
        json!({"disposition_id":r.id,"original_guard_retained":true,"reservation_count_retained":1,"provider_rejection_asserted":false,"new_creation_authorized":false,"wallet_created":false})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_review_needs_current_decision_but_never_claims_past_prompt_history() {
        let value = json!({"id":Uuid::from_u128(123),"attempt_id":CASE,"organization_id":"ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8","owner_id":"163af4f1-ed18-4aad-ba8f-a791e2464c2e","provider_parent":"60d45888-5f74-48f4-bfcf-104c6ff09050","original_intent_sha256":INTENT,"dispatcher_audit_sha256":AUDIT,"founder_approval_sha256":"a".repeat(64),"acknowledges_provider_and_dispatcher_contract":true,"issued_epoch":1000,"expires_epoch":1300});
        let r: Review =
            serde_json::from_value(value.clone()).unwrap_or_else(|_| panic!("review fixture"));
        assert!(r.validate(1000).is_ok());
        assert!(r.validate(999).is_err());
        assert!(r.validate(1300).is_err());
        for field in [
            "attempt_id",
            "organization_id",
            "owner_id",
            "provider_parent",
            "original_intent_sha256",
            "dispatcher_audit_sha256",
        ] {
            let mut changed = value.clone();
            changed[field] = if field.ends_with("sha256") {
                json!("f".repeat(64))
            } else {
                json!(Uuid::from_u128(999))
            };
            let r: Review =
                serde_json::from_value(changed).unwrap_or_else(|_| panic!("changed fixture"));
            assert!(r.validate(1000).is_err());
        }
        let mut missing = value.clone();
        missing["acknowledges_provider_and_dispatcher_contract"] = json!(false);
        let r: Review =
            serde_json::from_value(missing).unwrap_or_else(|_| panic!("review fixture"));
        assert!(r.validate(1000).is_err());
    }
    #[test]
    fn static_dispatcher_audit_is_pinned_without_executing_it() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/original-dispatcher-bound.json");
        let raw = std::fs::read_to_string(path)
            .unwrap_or_else(|_| panic!("retained public dispatcher proof required"));
        assert!(checked_audit(&raw).is_ok());
        assert!(checked_audit(&(raw + " ")).is_err());
        assert!(checked_audit("{}").is_err());
    }
    fn covered_activities(g: &Original) -> Vec<Value> {
        vec![
            json!({"id":Uuid::from_u128(10),"organizationId":g.parent,"type":"ACTIVITY_TYPE_CREATE_ORGANIZATION_V2","status":"ACTIVITY_STATUS_COMPLETED","createdAt":{"seconds":"800","nanos":"0"}}),
        ]
    }
    #[test]
    fn bounded_window_needs_independent_clock_and_parent_inception() {
        let g = super::super::tests::original_fixture();
        let activities = covered_activities(&g);
        assert!(checked_window_and_activity_coverage(&g, &activities, 5000, 5000).is_ok());
        for (provider, local) in [(4890, 4890), (5000, 5301), (5301, 5000), (-1, 5000)] {
            assert!(
                checked_window_and_activity_coverage(&g, &activities, provider, local).is_err()
            );
        }
        assert!(checked_window_and_activity_coverage(&g, &[], 5000, 5000).is_err());
        for (field, invalid) in [
            ("organizationId", json!(Uuid::from_u128(99))),
            ("status", json!("ACTIVITY_STATUS_PENDING")),
            ("createdAt", json!({"seconds":"901","nanos":0})),
        ] {
            let mut changed = activities.clone();
            changed[0][field] = invalid;
            assert!(checked_window_and_activity_coverage(&g, &changed, 5000, 5000).is_err());
        }
    }
    #[test]
    fn any_original_activity_keeps_the_case_held_regardless_of_status() {
        let g = super::super::tests::original_fixture();
        for case in [CASE, "ff2cd097-f846-4453-b395-a2c944c85771"] {
            for status in [
                "ACTIVITY_STATUS_PENDING",
                "ACTIVITY_STATUS_FAILED",
                "ACTIVITY_STATUS_REJECTED",
                "ACTIVITY_STATUS_COMPLETED",
            ] {
                let mut activities = covered_activities(&g);
                activities.push(json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","status":status,"intent":{"createSubOrganizationIntentV8":{"subOrganizationName":format!("Azums staging control proof {case}")}}}));
                assert!(checked_window_and_activity_coverage(&g, &activities, 5000, 5000).is_err());
            }
        }
    }
    #[test]
    fn malformed_or_unsupported_creation_inventory_cannot_hide_an_original() {
        let g = super::super::tests::original_fixture();
        for invalid in [
            json!({}),
            json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V7"}),
            json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","intent":{}}),
        ] {
            let mut activities = covered_activities(&g);
            activities.push(invalid);
            assert!(checked_window_and_activity_coverage(&g, &activities, 5000, 5000).is_err());
        }
    }
}
