//! Private one-shot native creation transport. No public HTTP endpoint.
//! The original uncertain reservation, enrollment and accepted key are retained.
use super::*;
use azums_providers::{
    turnkey::Turnkey,
    turnkey_native_stamp::{Envelope, NativeRequest},
};
use serde::Deserialize;
use std::{io::Read, path::Path, time::Duration};

const ATTEMPT: &str = "314db30e-3943-47f9-9409-8db7f479451b";
const ENROLLMENT: &str = "9742feda-e642-423e-b492-e6fbecb075f3";
const ORG: &str = "ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8";
const OWNER: &str = "163af4f1-ed18-4aad-ba8f-a791e2464c2e";
const PARENT: &str = "60d45888-5f74-48f4-bfcf-104c6ff09050";
const ROOT: &str = "97c7d707-69c2-4a17-9bca-0e9b5cf67f2e";
const INTENT: &str = "98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d";
const DISPATCHER: &str = "d2c956eac68080fd717b5d1707647f567d48590e818eb0d34832584e89967061";
const ORIGIN: &str = "https://app.turnkey.com";
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn enabled(config: &Config) -> std::result::Result<(), &'static str> {
    if config.environment != "staging"
        || config.browser_origin != "https://staging.getazums.com"
        || std::env::var("AZUMS_NATIVE_STAMP_WINDOW_ENABLED").as_deref() != Ok("true")
    {
        return Err("separately reviewed native wallet window is disabled");
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    window_id: Uuid,
    disposition_id: Uuid,
    attempt_id: Uuid,
    enrollment_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    provider_parent: Uuid,
    founder_decision_sha256: String,
    reviewed_policy_sha256: String,
    root_credential_sha256: String,
    transport_evidence_sha256: String,
    issued_epoch: u64,
    expires_epoch: u64,
    one_unfunded_creation_only: bool,
    encrypted_native_handoff_approved: bool,
}
impl Approval {
    fn validate(&self, epoch: u64) -> std::result::Result<(), &'static str> {
        if self.window_id.is_nil()
            || self.disposition_id.is_nil()
            || self.window_id == self.disposition_id
            || self.window_id == self.attempt_id
            || self.disposition_id == self.attempt_id
            || self.attempt_id.to_string() != ATTEMPT
            || self.enrollment_id.to_string() != ENROLLMENT
            || self.organization_id.to_string() != ORG
            || self.owner_id.to_string() != OWNER
            || self.provider_parent.to_string() != PARENT
            || ![
                &self.founder_decision_sha256,
                &self.reviewed_policy_sha256,
                &self.root_credential_sha256,
                &self.transport_evidence_sha256,
            ]
            .iter()
            .all(|s| digest(s))
            || !self.one_unfunded_creation_only
            || !self.encrypted_native_handoff_approved
            || self.issued_epoch > epoch
            || epoch.saturating_sub(self.issued_epoch) > 60
            || self.expires_epoch <= epoch
            || self.expires_epoch.saturating_sub(self.issued_epoch) > 900
            || self.expires_epoch.saturating_sub(epoch) < 360
        {
            return Err("fresh exact reviewed one-workspace native creation scope required");
        }
        Ok(())
    }
}
fn checked_inventory(
    activities: &[Value],
    before: &[Uuid],
    after: &[Uuid],
    parent: Uuid,
    upper_ms: i64,
    provider_epoch: i64,
    epoch: u64,
) -> std::result::Result<(), &'static str> {
    let b: std::collections::BTreeSet<_> = before.iter().copied().collect();
    let a: std::collections::BTreeSet<_> = after.iter().copied().collect();
    if before.len() != 1
        || before[0].to_string() != "94dbb0ce-1d15-48d1-a834-51f7699c8db0"
        || b.len() != before.len()
        || a.len() != after.len()
        || b != a
        || activities.is_empty()
        || activities.len() >= 100
        || upper_ms < 0
        || (provider_epoch as i128 - epoch as i128).abs() > 300
        || provider_epoch as i128 * 1000 <= upper_ms as i128 + 3_900_000
        || epoch as i128 * 1000 <= upper_ms as i128 + 3_900_000
    {
        return Err(
            "complete unchanged provider inventory and closed request-time bounds required",
        );
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut inception = false;
    for v in activities {
        let id = v["id"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .filter(|v| !v.is_nil())
            .ok_or("activity identity missing")?;
        let kind = v["type"].as_str().ok_or("activity type missing")?;
        let status = v["status"].as_str().ok_or("activity status missing")?;
        if v["organizationId"] != parent.to_string()
            || !ids.insert(id)
            || ![
                "ACTIVITY_STATUS_CREATED",
                "ACTIVITY_STATUS_PENDING",
                "ACTIVITY_STATUS_CONSENSUS_NEEDED",
                "ACTIVITY_STATUS_COMPLETED",
                "ACTIVITY_STATUS_FAILED",
                "ACTIVITY_STATUS_REJECTED",
            ]
            .contains(&status)
        {
            return Err("incomplete or unsupported activity inventory");
        }
        if kind == "ACTIVITY_TYPE_CREATE_ORGANIZATION_V2"
            && status == "ACTIVITY_STATUS_COMPLETED"
            && v.pointer("/createdAt/seconds")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<i64>().ok())
                .is_some_and(|t| t >= 0 && t as i128 * 1000 < upper_ms as i128)
        {
            inception = true;
        }
        if kind.starts_with("ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION") {
            if kind != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8" {
                return Err("unsupported creation activity keeps original case held");
            }
            let name = v
                .pointer("/intent/createSubOrganizationIntentV8/subOrganizationName")
                .and_then(Value::as_str)
                .ok_or("creation activity intent missing")?;
            if [
                ATTEMPT,
                "f1577464-b68b-43c1-abc2-da162d1b7f17",
                "ff2cd097-f846-4453-b395-a2c944c85771",
            ]
            .iter()
            .any(|s| name == format!("Azums staging control proof {s}"))
            {
                return Err("an original activity exists; reconcile without another submission");
            }
        }
    }
    if !inception {
        return Err("parent inception coverage missing");
    }
    Ok(())
}
async fn prepare(
    pool: &PgPool,
    config: &Config,
    path: &str,
) -> std::result::Result<(), &'static str> {
    let raw = std::fs::read(path).map_err(|_| "review unavailable")?;
    if raw.len() > 8192 {
        return Err("review exceeds bound");
    }
    let review: Approval = serde_json::from_slice(&raw).map_err(|_| "review invalid")?;
    review.validate(now())?;
    let row=db::query("SELECT g.*,e.credential_id,e.attestation_sha256,floor(extract(epoch FROM g.expires_at)*1000)::bigint AS upper_ms,g.before_child_ids::text AS before_document FROM turnkey_oneoff_creations g JOIN native_wallet_enrollments e ON e.manual_attempt_id=g.id WHERE g.id=$1 AND e.id=$2 AND g.organization_id=$3 AND g.owner_id=$4 AND g.provider_parent=$5 AND g.state='unknown' AND g.closed_at IS NOT NULL AND g.dispatch_attempts=1 AND g.provider_activity IS NULL AND g.provider_child IS NULL AND turnkey_accepted_registration(e) AND e.state IN ('expired','awaiting_manual_approval') AND e.provider_suborganization IS NULL AND EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=g.organization_id AND m.user_id=g.owner_id AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL)")
        .bind(review.attempt_id).bind(review.enrollment_id).bind(review.organization_id).bind(review.owner_id).bind(review.provider_parent).fetch_one(pool).await.map_err(|_|"original accepted enrollment and active MFA owner required")?;
    let params: String = row
        .try_get("intent_document")
        .map_err(|_| "original intent unavailable")?;
    let parameters: Value = serde_json::from_str(&params).map_err(|_| "intent invalid")?;
    if crypto::hash(&parameters.to_string()) != INTENT {
        return Err("retained intent changed");
    }
    let upper: i64 = row
        .try_get("upper_ms")
        .map_err(|_| "original upper bound unavailable")?;
    let before: Vec<Uuid> = serde_json::from_str(
        &row.try_get::<String, _>("before_document")
            .map_err(|_| "before inventory missing")?,
    )
    .map_err(|_| "before inventory invalid")?;
    let credential: String = row
        .try_get("credential_id")
        .map_err(|_| "accepted credential missing")?;
    let file = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
        .map_err(|_| "read-only platform settings unavailable")?;
    let provider = Turnkey::load(&config.environment, Path::new(&file))?;
    if provider.organization != review.provider_parent {
        return Err("provider parent changed");
    }
    // Exactly eight bounded read queries; no provider submission from preparation.
    let observed = now();
    let (activities, after, date) = tokio::time::timeout(Duration::from_secs(20), async {
        provider.validate_platform_identity().await?;
        let c = provider.configs(provider.organization).await?;
        if c.pointer("/configs/quorum/userIds") != Some(&json!([ROOT]))
            || c.pointer("/configs/quorum/threshold") != Some(&json!(1))
        {
            return Err("parent root changed");
        }
        let policies = provider.policies().await?;
        if policies["policies"]
            .as_array()
            .is_none_or(|p| p.iter().any(|v| v["effect"] == "EFFECT_ALLOW"))
        {
            return Err("delegated provider permission exists");
        }
        let (activities, after) = provider.continuation_inventory().await?;
        let found = provider.find_customer_credential(&credential).await?;
        if found["organizationIds"] != json!([]) {
            return Err("customer credential already belongs to a provider workspace");
        }
        let (_, date) = provider.platform_clock_observation().await?;
        Ok((activities, after, date))
    })
    .await
    .map_err(|_| "provider read scope timed out; no creation authorized")??;
    let provider_epoch: i64 = db::query_scalar("SELECT turnkey_checked_provider_http_epoch($1)")
        .bind(&date)
        .fetch_one(pool)
        .await
        .map_err(|_| "provider clock invalid")?;
    let epoch = now();
    review.validate(epoch)?;
    checked_inventory(
        &activities,
        &before,
        &after,
        review.provider_parent,
        upper,
        provider_epoch,
        epoch,
    )?;
    let evidence=json!({"attempt_id":review.attempt_id,"intent_sha256":INTENT,"original_request_upper_bound_ms":upper,"observed_epoch":observed,"provider_epoch":provider_epoch,"provider_date_header":date,"complete_activity_inventory":true,"complete_child_inventory":true,"includes_parent_inception_activity":true,"all_activity_states_checked":true,"dispatcher_source_sha256":DISPATCHER,"matching_activity_count":0,"credential_binding_count":0,"before_child_ids":before,"after_child_ids":after,"activities_sha256":crypto::hash(&json!(activities).to_string())}).to_string();
    let body=json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","organizationId":review.provider_parent,"timestampMs":(epoch*1000).to_string(),"parameters":parameters}).to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "native window storage unavailable")?;
    db::query("INSERT INTO turnkey_device_request_dispositions(id,attempt_id,organization_id,owner_id,provider_parent,original_intent_sha256,dispatcher_source_sha256,original_request_upper_bound_ms,evidence_document,evidence_sha256,founder_decision_sha256,reviewed_policy_sha256,observed_epoch,provider_epoch,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)")
        .bind(review.disposition_id).bind(review.attempt_id).bind(review.organization_id).bind(review.owner_id).bind(review.provider_parent).bind(INTENT).bind(DISPATCHER).bind(upper).bind(&evidence).bind(crypto::hash(&evidence)).bind(&review.founder_decision_sha256).bind(&review.reviewed_policy_sha256).bind(observed as i64).bind(provider_epoch).bind(epoch as i64).bind(review.expires_epoch as i64).execute(&mut *tx).await.map_err(|_|"reviewed disposition rejected; inspect without retry")?;
    db::query("INSERT INTO turnkey_native_device_windows(id,attempt_id,disposition_id,enrollment_id,organization_id,owner_id,provider_parent,native_origin,intent_sha256,registration_sha256,root_credential_sha256,transport_evidence_sha256,founder_decision_sha256,request_document,request_sha256,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)")
        .bind(review.window_id).bind(review.attempt_id).bind(review.disposition_id).bind(review.enrollment_id).bind(review.organization_id).bind(review.owner_id).bind(review.provider_parent).bind(ORIGIN).bind(INTENT).bind(row.try_get::<String,_>("attestation_sha256").map_err(|_|"accepted registration digest missing")?).bind(review.root_credential_sha256).bind(review.transport_evidence_sha256).bind(review.founder_decision_sha256).bind(&body).bind(crypto::hash(&body)).bind(epoch as i64).bind(review.expires_epoch as i64).execute(&mut *tx).await.map_err(|_|"native window rejected; original rows remain unchanged")?;
    tx.commit()
        .await
        .map_err(|_| "native window commit uncertain; inspect without retry")?;
    println!(
        "{}",
        json!({"window_id":review.window_id,"request_sha256":crypto::hash(&body),"issued_epoch":epoch,"expires_epoch":review.expires_epoch,"provider_reads":8,"creation_submitted":false,"original_guard_retained":true})
    );
    Ok(())
}
const RESERVE: &str = "UPDATE turnkey_native_device_windows SET state='reserved',dispatch_attempts=1,reserved_at=clock_timestamp() WHERE id=$1 AND state='prepared' AND dispatch_attempts=0 AND closed_at IS NULL AND issued_epoch<=floor(extract(epoch FROM clock_timestamp())) AND expires_epoch>floor(extract(epoch FROM clock_timestamp()))+360 AND EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds' AND observed_at<=clock_timestamp())";
const DISPATCH: &str = "UPDATE turnkey_native_device_windows SET state='submitting',dispatch_started_at=clock_timestamp() WHERE id=$1 AND state='reserved' AND dispatch_attempts=1 AND dispatch_started_at IS NULL AND closed_at IS NULL AND expires_epoch>floor(extract(epoch FROM clock_timestamp()))+360 AND EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds' AND observed_at<=clock_timestamp())";
async fn close(pool: &PgPool, id: Uuid) -> std::result::Result<(), &'static str> {
    db::query("UPDATE turnkey_native_device_windows SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE id=$1 AND closed_at IS NULL").bind(id).execute(pool).await.map_err(|_|"closure uncertain; no new request permitted")?;
    Ok(())
}
async fn submit(pool: &PgPool, config: &Config, id: Uuid) -> std::result::Result<(), &'static str> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| "bounded encrypted handoff input unavailable")?;
    if bytes.len() > 65536 {
        return Err("native envelope exceeds bound");
    }
    let envelope: Envelope =
        serde_json::from_slice(&bytes).map_err(|_| "native envelope invalid")?;
    let (body,root):(String,String)=db::query_as("SELECT request_document,root_credential_sha256 FROM turnkey_native_device_windows WHERE id=$1 AND state='reserved' AND dispatch_started_at IS NULL AND closed_at IS NULL").bind(id).fetch_one(pool).await.map_err(|_|"one original native reservation required")?;
    let request = NativeRequest::checked(&config.environment, &body, &root, envelope)?;
    // Committed durable state precedes the only possible external effect.
    if db::query(DISPATCH)
        .bind(id)
        .execute(pool)
        .await
        .map_err(|_| "dispatch claim uncertain; do not submit")?
        .rows_affected()
        != 1
    {
        return Err("dispatch already consumed or too close to expiry");
    }
    let response = request.submit().await;
    let reply = match response {
        Ok(v) => v,
        Err(e) => {
            let _ = close(pool, id).await;
            return Err(e);
        }
    };
    let saved=db::query("INSERT INTO turnkey_native_provider_replies(window_id,provider_activity,http_status,response_sha256,provider_error_code) VALUES($1,$2,$3,$4,$5)")
        .bind(id).bind(reply.activity).bind(reply.status as i32).bind(&reply.response_sha256).bind(reply.error_code).execute(pool).await;
    // Even an HTTP 200 is not ownership/acceptance. Reconcile independently.
    let closure = close(pool, id).await;
    saved.map_err(
        |_| "provider reply persistence uncertain; reconcile original window without resubmission",
    )?;
    closure?;
    println!(
        "{}",
        json!({"window_id":id,"provider_activity":reply.activity,"http_status":reply.status,"response_sha256":reply.response_sha256,"provider_error_code":reply.error_code,"state":"unknown","provider_submissions":1,"wallet_accepted":false,"reconciliation_required":true})
    );
    Ok(())
}
pub(super) async fn run(
    pool: &PgPool,
    config: &Config,
    args: &[String],
) -> std::result::Result<(), &'static str> {
    enabled(config)?;
    match args.first().map(String::as_str) {
        Some("native-window-prepare") if args.len() == 2 => prepare(pool, config, &args[1]).await,
        Some(
            action @ ("native-window-reserve"
            | "native-window-submit"
            | "native-window-status"
            | "native-window-close"),
        ) if args.len() == 2 => {
            let id = Uuid::parse_str(&args[1]).map_err(|_| "exact native window required")?;
            match action {
                "native-window-reserve" => {
                    if db::query(RESERVE)
                        .bind(id)
                        .execute(pool)
                        .await
                        .map_err(|_| "reservation failed or uncertain")?
                        .rows_affected()
                        != 1
                    {
                        return Err("one current unused window and independent watchdog required");
                    }
                    println!(
                        "{}",
                        json!({"window_id":id,"reserved":true,"provider_requests":0})
                    );
                    Ok(())
                }
                "native-window-submit" => submit(pool, config, id).await,
                "native-window-close" => close(pool, id).await,
                _ => {
                    let value:String=db::query_scalar("SELECT json_build_object('window_id',id,'attempt_id',attempt_id,'enrollment_id',enrollment_id,'state',state,'dispatch_attempts',dispatch_attempts,'request_sha256',request_sha256,'issued_epoch',issued_epoch,'expires_epoch',expires_epoch,'provider_activity',(SELECT provider_activity FROM turnkey_native_provider_replies WHERE window_id=w.id),'resolved',EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE device_window_id=w.id))::text FROM turnkey_native_device_windows w WHERE id=$1").bind(id).fetch_one(pool).await.map_err(|_|"native window unavailable")?;
                    println!("{value}");
                    Ok(())
                }
            }
        }
        Some("native-window-reconcile") if args.len() == 3 => {
            let id = Uuid::parse_str(&args[1]).map_err(|_| "exact native window required")?;
            super::manual_reconciliation::run_with_window(pool, config, id, &args[2]).await
        }
        _ => Err("exact native window command required"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn approval() -> Value {
        json!({"window_id":Uuid::from_u128(111),"disposition_id":Uuid::from_u128(112),"attempt_id":ATTEMPT,"enrollment_id":ENROLLMENT,"organization_id":ORG,"owner_id":OWNER,"provider_parent":PARENT,"founder_decision_sha256":"1".repeat(64),"reviewed_policy_sha256":"2".repeat(64),"root_credential_sha256":"3".repeat(64),"transport_evidence_sha256":"4".repeat(64),"issued_epoch":10000,"expires_epoch":10900,"one_unfunded_creation_only":true,"encrypted_native_handoff_approved":true})
    }
    #[test]
    fn exact_fresh_decision_scope_is_required() {
        let v = approval();
        let a: Approval = serde_json::from_value(v.clone()).unwrap_or_else(|_| panic!("fixture"));
        assert!(a.validate(10000).is_ok());
        for t in [9999, 10061, 10900] {
            assert!(a.validate(t).is_err());
        }
        for field in [
            "attempt_id",
            "enrollment_id",
            "organization_id",
            "owner_id",
            "provider_parent",
        ] {
            let mut x = v.clone();
            x[field] = json!(Uuid::from_u128(999));
            let a: Approval = serde_json::from_value(x).unwrap_or_else(|_| panic!("fixture"));
            assert!(a.validate(10000).is_err());
        }
        for field in [
            "one_unfunded_creation_only",
            "encrypted_native_handoff_approved",
        ] {
            let mut x = v.clone();
            x[field] = json!(false);
            let a: Approval = serde_json::from_value(x).unwrap_or_else(|_| panic!("fixture"));
            assert!(a.validate(10000).is_err());
        }
    }
    fn inventory() -> (Vec<Value>, Vec<Uuid>, Uuid) {
        let p = Uuid::parse_str(PARENT).unwrap_or_else(|_| panic!("constant"));
        let b = vec![
            Uuid::parse_str("94dbb0ce-1d15-48d1-a834-51f7699c8db0")
                .unwrap_or_else(|_| panic!("constant")),
        ];
        (
            vec![
                json!({"id":Uuid::from_u128(11),"organizationId":p,"type":"ACTIVITY_TYPE_CREATE_ORGANIZATION_V2","status":"ACTIVITY_STATUS_COMPLETED","createdAt":{"seconds":"800"}}),
            ],
            b,
            p,
        )
    }
    #[test]
    fn inventory_requires_closed_bounds_and_parent_inception() {
        let (v, b, p) = inventory();
        assert!(checked_inventory(&v, &b, &b, p, 1_000_000, 5000, 5000).is_ok());
        for (t, e) in [(4890, 4890), (5000, 5301), (5301, 5000)] {
            assert!(checked_inventory(&v, &b, &b, p, 1_000_000, t, e).is_err());
        }
        assert!(checked_inventory(&[], &b, &b, p, 1_000_000, 5000, 5000).is_err());
        assert!(checked_inventory(&v, &b, &[], p, 1_000_000, 5000, 5000).is_err());
    }
    #[test]
    fn any_old_activity_regardless_of_status_keeps_the_case_held() {
        let (v, b, p) = inventory();
        for status in [
            "ACTIVITY_STATUS_PENDING",
            "ACTIVITY_STATUS_COMPLETED",
            "ACTIVITY_STATUS_REJECTED",
            "ACTIVITY_STATUS_FAILED",
        ] {
            let mut a = v.clone();
            a.push(json!({"id":Uuid::from_u128(12),"organizationId":p,"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","status":status,"intent":{"createSubOrganizationIntentV8":{"subOrganizationName":format!("Azums staging control proof {ATTEMPT}")}}}));
            assert!(checked_inventory(&a, &b, &b, p, 1_000_000, 5000, 5000).is_err());
        }
    }
    #[test]
    fn malformed_duplicate_or_unsupported_inventory_cannot_authorize() {
        let (v, b, p) = inventory();
        for extra in [
            v[0].clone(),
            json!({}),
            json!({"id":Uuid::from_u128(12),"organizationId":p,"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V7","status":"ACTIVITY_STATUS_COMPLETED"}),
        ] {
            let mut a = v.clone();
            a.push(extra);
            assert!(checked_inventory(&a, &b, &b, p, 1_000_000, 5000, 5000).is_err());
        }
    }
}
