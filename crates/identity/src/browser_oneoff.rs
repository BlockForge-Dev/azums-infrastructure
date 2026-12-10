//! Private manual browser-key provisioning. No public route can arm or dispatch.
use super::*;
use azums_providers::{
    browser_oneoff::{self as native, BrowserCreateRequest},
    turnkey::Turnkey,
    turnkey_native_stamp::Envelope,
};
use serde::Deserialize;
use std::{io::Read, path::Path, time::Duration};
type Op<T> = std::result::Result<T, &'static str>;
const ORIGINALS_SQL: &str = "SELECT g.id,g.provider_parent,g.owner_id,g.intent_sha256,g.state,g.closed_at IS NOT NULL AS closed,g.provider_activity,g.provider_child,g.before_child_ids::text AS before_document,GREATEST(floor(extract(epoch FROM g.expires_at)*1000)::bigint,COALESCE((SELECT max(w.expires_epoch*1000) FROM turnkey_native_device_windows w WHERE w.attempt_id=g.id),0),COALESCE((SELECT max(p.expires_epoch*1000) FROM turnkey_native_setup_preparations p JOIN turnkey_native_setup_sessions ss ON ss.id=p.session_id WHERE ss.attempt_id=g.id),0)) AS upper_bound,COALESCE(e.credential_id,g.intent_document::jsonb#>>'{rootUsers,0,authenticators,0,attestation,credentialId}') AS credential_id,(NOT EXISTS(SELECT 1 FROM turnkey_native_device_windows w WHERE w.attempt_id=g.id AND w.closed_at IS NULL) AND NOT EXISTS(SELECT 1 FROM turnkey_native_setup_sessions ss WHERE ss.attempt_id=g.id AND ss.expires_epoch>floor(extract(epoch FROM clock_timestamp())))) AS windows_closed FROM turnkey_oneoff_creations g LEFT JOIN native_wallet_enrollments e ON e.manual_attempt_id=g.id AND e.organization_id=g.organization_id WHERE g.organization_id=$1 AND g.dispatch_attempts=1 AND g.state IN ('reserved','unknown','failed') ORDER BY g.id";

fn same_children(before: &[Uuid], after: &[Uuid]) -> bool {
    let a: std::collections::BTreeSet<_> = before.iter().copied().collect();
    let b: std::collections::BTreeSet<_> = after.iter().copied().collect();
    a.len() == before.len() && b.len() == after.len() && a == b
}

fn root_authenticator(users: &Value, expected: &str) -> Op<()> {
    if !digest(expected) {
        return Err("original parent authenticator digest invalid");
    }
    let users = users["users"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() < 100)
        .ok_or("bounded current parent users required")?;
    let roots: Vec<_> = users
        .iter()
        .filter(|u| u["userId"] == native::ROOT)
        .collect();
    if roots.len() != 1 {
        return Err("exact current parent root required");
    }
    let authenticators = roots[0]["authenticators"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 20)
        .ok_or("bounded current parent authenticators required")?;
    let matches = authenticators
        .iter()
        .filter(|a| {
            let direct = a["credentialId"].as_str();
            let nested = a
                .pointer("/credential/credentialId")
                .and_then(Value::as_str);
            let credential = match (direct, nested) {
                (Some(v), None) | (None, Some(v)) => Some(v),
                (Some(a), Some(b)) if a == b => Some(a),
                _ => None,
            };
            a.get("deletedAt").is_none_or(Value::is_null)
                && a.get("revoked").is_none_or(|v| v == &json!(false))
                && credential.is_some_and(|v| {
                    !v.is_empty() && v.len() <= 2048 && crypto::hash(v) == expected
                })
        })
        .count();
    if matches != 1 {
        return Err("native parent credential is no longer registered exactly once");
    }
    Ok(())
}

fn exported(
    id: Uuid,
    enrollment: Uuid,
    body: String,
    root: String,
    public: String,
    issued: i64,
    expires: i64,
    request: String,
) -> Value {
    json!({"scope_id":id,"enrollment_id":enrollment,"body":body,
        "root_credential_sha256":root,"browser_public_key":public,
        "issued_epoch":issued,"expires_epoch":expires,"request_sha256":request,
        "new_provider_permission":false,"financial_authority":false})
}

#[cfg(test)]
pub(crate) async fn check_original_query_mapping(pool: &PgPool) {
    let query = format!(
        "WITH original AS ({ORIGINALS_SQL}) SELECT pg_typeof((SELECT provider_parent FROM original LIMIT 1))::text||'|'||pg_typeof((SELECT owner_id FROM original LIMIT 1))::text||'|'||pg_typeof((SELECT upper_bound FROM original LIMIT 1))::text||'|'||pg_typeof((SELECT windows_closed FROM original LIMIT 1))::text||'|'||pg_typeof((SELECT before_document FROM original LIMIT 1))::text"
    );
    let mapping: String = db::query_scalar(&query)
        .bind(Uuid::nil())
        .fetch_one(pool)
        .await
        .expect("required historical fields remain selected with native SQL types");
    assert_eq!(mapping, "uuid|uuid|bigint|boolean|text");
}
fn enabled(config: &Config) -> Op<()> {
    if config.environment != "staging"
        || config.browser_origin != "https://staging.getazums.com"
        || std::env::var("AZUMS_BROWSER_ONEOFF_ENABLED").as_deref() != Ok("true")
    {
        return Err("private staging browser creation is not enabled");
    }
    Ok(())
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn provider(config: &Config) -> Op<Turnkey> {
    let path = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
        .map_err(|_| "private read-only provider setting required")?;
    Turnkey::load(&config.environment, Path::new(&path))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    scope_id: Uuid,
    organization_id: Uuid,
    enrollment_id: Uuid,
    owner_id: Uuid,
    provider_parent: Uuid,
    provider_root: Uuid,
    root_credential_sha256: String,
    founder_decision_sha256: String,
    reviewed_policy_sha256: String,
    transport_evidence_sha256: String,
    issued_epoch: u64,
    expires_epoch: u64,
    one_unfunded_creation_only: bool,
    no_reusable_provider_permission: bool,
}
impl Approval {
    fn validate(&self, epoch: u64) -> Op<()> {
        if [
            self.scope_id,
            self.organization_id,
            self.enrollment_id,
            self.owner_id,
        ]
        .iter()
        .any(Uuid::is_nil)
            || self.scope_id == self.enrollment_id
            || self.provider_parent.to_string() != native::PARENT
            || self.provider_root.to_string() != native::ROOT
            || !self.one_unfunded_creation_only
            || !self.no_reusable_provider_permission
            || ![
                &self.root_credential_sha256,
                &self.founder_decision_sha256,
                &self.reviewed_policy_sha256,
                &self.transport_evidence_sha256,
            ]
            .iter()
            .all(|s| digest(s))
            || self.issued_epoch > epoch
            || epoch - self.issued_epoch > 60
            || self.expires_epoch <= epoch + 120
            || self.expires_epoch - self.issued_epoch > 900
        {
            return Err("fresh exact bounded customer browser creation decision required");
        }
        Ok(())
    }
}
async fn parent_ready(p: &Turnkey) -> Op<()> {
    p.validate_platform_identity().await?;
    if p.organization.to_string() != native::PARENT {
        return Err("provider parent differs from original scope");
    }
    let c = p.configs(p.organization).await?;
    if c.pointer("/configs/quorum/threshold") != Some(&json!(1))
        || c.pointer("/configs/quorum/userIds") != Some(&json!([native::ROOT]))
    {
        return Err("native parent root changed");
    }
    let policies = p.policies().await?;
    if policies["policies"]
        .as_array()
        .is_none_or(|v| v.iter().any(|p| p["effect"] == "EFFECT_ALLOW"))
    {
        return Err("reusable delegated provider permission exists");
    }
    Ok(())
}
fn inventory_clear(
    activities: &[Value],
    parent: Uuid,
    intents: &[(Uuid, String, i64)],
    provider_epoch: i64,
    epoch: u64,
) -> Op<()> {
    if activities.is_empty()
        || activities.len() >= 100
        || (provider_epoch as i128 - epoch as i128).abs() > 300
    {
        return Err("fresh complete original activity coverage required");
    }
    for (id, sha, upper) in intents {
        if *upper < 0
            || provider_epoch as i128 * 1000 <= *upper as i128 + 3_900_000
            || epoch as i128 * 1000 <= *upper as i128 + 3_900_000
        {
            return Err("old authorization timestamp bound is not conclusively closed");
        }
        let mut inception = false;
        for a in activities {
            if a["organizationId"] != parent.to_string()
                || a["id"]
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .is_none()
            {
                return Err("unbounded original activity identity");
            }
            let kind = a["type"].as_str().ok_or("original activity type missing")?;
            let status = a["status"]
                .as_str()
                .ok_or("original activity status missing")?;
            if ![
                "ACTIVITY_STATUS_CREATED",
                "ACTIVITY_STATUS_PENDING",
                "ACTIVITY_STATUS_COMPLETED",
                "ACTIVITY_STATUS_FAILED",
                "ACTIVITY_STATUS_REJECTED",
                "ACTIVITY_STATUS_CONSENSUS_NEEDED",
            ]
            .contains(&status)
            {
                return Err("unknown original activity status keeps creation held");
            }
            if kind.starts_with("ACTIVITY_TYPE_CREATE_ORGANIZATION")
                && a.pointer("/createdAt/seconds")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<i64>().ok())
                    .is_some_and(|s| s >= 0 && s as i128 * 1000 < *upper as i128)
            {
                inception = true;
            }
            if kind.starts_with("ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION") {
                if kind != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8" {
                    return Err("unsupported original creation type keeps creation held");
                }
                let intent = a
                    .pointer("/intent/createSubOrganizationIntentV8")
                    .ok_or("original creation intent missing")?;
                let intent_sha = match a.get("original_intent_sha256") {
                    Some(value) => value
                        .as_str()
                        .filter(|v| digest(v))
                        .ok_or("retained original intent digest invalid")?
                        .to_owned(),
                    None => crypto::hash(&intent.to_string()),
                };
                if intent_sha == *sha
                    || intent["subOrganizationName"] == format!("Azums staging control proof {id}")
                {
                    return Err(
                        "original creation activity exists; reconcile it before creating anything",
                    );
                }
            }
        }
        if !inception {
            return Err("provider inventory does not prove original inception coverage");
        }
    }
    Ok(())
}
/// These app-readable scope rows retain only the facts used by the historical
/// check. Provider results, OAuth tokens, exports and user records stay out.
fn public_activity_inventory(activities: &[Value]) -> Op<Vec<Value>> {
    activities.iter().map(|a| {
        let mut row=json!({"id":a["id"],"organizationId":a["organizationId"],"type":a["type"],"status":a["status"]});
        if let Some(seconds)=a.pointer("/createdAt/seconds") { row["createdAt"]=json!({"seconds":seconds}); }
        if a["type"].as_str().is_some_and(|v|v.starts_with("ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION")) {
            let intent=a.pointer("/intent/createSubOrganizationIntentV8").ok_or("original creation intent unavailable")?;
            let name=intent["subOrganizationName"].as_str().filter(|v|v.len()<=256).ok_or("bounded original child name required")?;
            row["intent"]=json!({"createSubOrganizationIntentV8":{"subOrganizationName":name}});
            row["original_intent_sha256"]=json!(crypto::hash(&intent.to_string()));
        }
        Ok(row)
    }).collect()
}
async fn prepare(pool: &PgPool, config: &Config, file: &str) -> Op<()> {
    let raw = std::fs::read(file).map_err(|_| "private browser scope decision unavailable")?;
    if raw.len() > 8192 {
        return Err("browser scope decision exceeds bound");
    }
    let a: Approval = serde_json::from_slice(&raw).map_err(|_| "browser scope decision invalid")?;
    a.validate(now())?;
    let row=db::query("SELECT e.browser_public_key,e.credential_id,e.attestation_sha256,k.public_key_sha256 FROM native_wallet_enrollments e JOIN native_browser_wallet_registrations k ON k.organization_id=e.organization_id AND k.enrollment_id=e.id JOIN iam_memberships m ON m.organization_id=e.organization_id AND m.user_id=e.created_by JOIN iam_users u ON u.id=e.created_by JOIN organizations o ON o.id=e.organization_id WHERE m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL AND o.status='active' AND e.id=$1 AND e.organization_id=$2 AND e.created_by=$3 AND e.authorization_method='browser_key' AND e.browser_provisioning_method='manual_oneoff' AND e.state='awaiting_manual_approval' AND e.dispatch_attempts=0 AND e.approval_id IS NULL AND k.created_by=e.created_by AND k.public_key=e.browser_public_key AND k.registration_sha256=e.attestation_sha256")
 .bind(a.enrollment_id).bind(a.organization_id).bind(a.owner_id).fetch_one(pool).await.map_err(|_|"accepted original customer browser registration required")?;
    let public: String = row
        .try_get("browser_public_key")
        .map_err(|_| "original browser public key missing")?;
    let credential: String = row
        .try_get("credential_id")
        .map_err(|_| "original browser identity missing")?;
    let parameters = native::parameters(a.enrollment_id, &public)?;
    let existing: bool = db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=$1)",
    )
    .bind(a.organization_id)
    .fetch_one(pool)
    .await
    .map_err(|_| "existing customer wallet inventory unavailable")?;
    if existing {
        return Err(
            "customer workspace already has a connected wallet; preserve and use its ownership flow",
        );
    }

    // Every consumed historical founder case is individually checked. No history
    // row is changed and an unsupported case cannot disappear behind a new key.
    let originals = db::query(ORIGINALS_SQL)
        .bind(a.organization_id)
        .fetch_all(pool)
        .await
        .map_err(|_| "historical wallet cases unavailable")?;
    let p = provider(config)?;
    let observed = now();
    let (activities, before, date, old_cases, key_checks) =
        tokio::time::timeout(Duration::from_secs(30), async {
            parent_ready(&p).await?;
            root_authenticator(&p.users(p.organization).await?, &a.root_credential_sha256)?;
            let (activities, before) = p.continuation_inventory().await?;
            let found = p.find_browser_customer(&credential).await?;
            if found["organizationIds"] != json!([]) {
                return Err("original browser public key already belongs to a provider workspace");
            }
            let mut cases = Vec::new();
            let mut key_checks = Vec::new();
            for old in &originals {
                let id: Uuid = old.try_get("id").map_err(|_| "original case ID missing")?;
                let sha: String = old
                    .try_get("intent_sha256")
                    .map_err(|_| "original intent digest missing")?;
                let expected = match id.to_string().as_str() {
                    "314db30e-3943-47f9-9409-8db7f479451b" => {
                        "98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d"
                    }
                    "f1577464-b68b-43c1-abc2-da162d1b7f17" => {
                        "72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7"
                    }
                    _ => return Err("unreviewed historical provider case remains held"),
                };
                if old
                    .try_get::<Uuid, _>("provider_parent")
                    .map_err(|_| "original parent unavailable")?
                    != a.provider_parent
                    || old
                        .try_get::<Uuid, _>("owner_id")
                        .map_err(|_| "original owner unavailable")?
                        != a.owner_id
                    || sha != expected
                    || old
                        .try_get::<String, _>("state")
                        .map_err(|_| "original state unavailable")?
                        != "unknown"
                    || !old
                        .try_get::<bool, _>("closed")
                        .map_err(|_| "original closure unavailable")?
                    || !old
                        .try_get::<bool, _>("windows_closed")
                        .map_err(|_| "original windows unavailable")?
                    || old
                        .try_get::<Option<Uuid>, _>("provider_activity")
                        .map_err(|_| "original activity unavailable")?
                        .is_some()
                    || old
                        .try_get::<Option<Uuid>, _>("provider_child")
                        .map_err(|_| "original child unavailable")?
                        .is_some()
                {
                    return Err("original provider outcome is not cleared");
                }
                let original_before: Vec<Uuid> = serde_json::from_str(
                    &old.try_get::<String, _>("before_document")
                        .map_err(|_| "original child inventory unavailable")?,
                )
                .map_err(|_| "original child inventory invalid")?;
                if !same_children(&original_before, &before) {
                    return Err("provider children changed since original uncertain request");
                }
                if let Some(key) = old
                    .try_get::<Option<String>, _>("credential_id")
                    .map_err(|_| "original customer binding unavailable")?
                {
                    if p.find_customer_credential(&key).await?["organizationIds"] != json!([]) {
                        return Err("historical customer credential has a provider workspace");
                    }
                    key_checks.push(json!({"attempt_id":id,"credential_sha256":crypto::hash(&key),"missing":true}));
                }
                cases.push((
                    id,
                    sha,
                    old.try_get::<i64, _>("upper_bound")
                        .map_err(|_| "original timestamp bound missing")?,
                ));
            }
            let (_, date) = p.platform_clock_observation().await?;
            Ok((activities, before, date, cases, key_checks))
        })
        .await
        .map_err(|_| "bounded provider review timed out; nothing armed")??;
    let provider_epoch: i64 = db::query_scalar("SELECT turnkey_checked_provider_http_epoch($1)")
        .bind(&date)
        .fetch_one(pool)
        .await
        .map_err(|_| "authenticated provider clock invalid")?;
    inventory_clear(
        &activities,
        p.organization,
        &old_cases,
        provider_epoch,
        now(),
    )?;
    a.validate(now())?;
    let document = parameters.to_string();
    let body=json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","organizationId":a.provider_parent,"timestampMs":(a.issued_epoch*1000).to_string(),"parameters":parameters}).to_string();
    let activity_document = json!(public_activity_inventory(&activities)?).to_string();
    let clearance=json!({"legacy_clearance_version":1,"provider_parent":a.provider_parent,"observed_epoch":observed,"provider_epoch":provider_epoch,"provider_date_header":date,"complete_activity_inventory":true,"complete_child_inventory":true,"all_original_cases_reconciled":true,"before_child_ids":before,"original_cases":old_cases,"activities_document":activity_document,"activities_sha256":crypto::hash(&activity_document),"original_key_checks":key_checks,"new_browser_key_missing":true,"parent_had_no_allow_policy":true,"reusable_provider_permission_added":false}).to_string();
    if clearance.len() > 524288 {
        return Err("bounded legacy clearance evidence required");
    }
    db::query("INSERT INTO native_browser_oneoff_scopes(id,organization_id,enrollment_id,owner_id,provider_parent,provider_root,public_key_sha256,registration_sha256,root_credential_sha256,founder_decision_sha256,reviewed_policy_sha256,transport_evidence_sha256,request_document,request_sha256,intent_document,intent_sha256,before_child_ids,clearance_document,clearance_sha256,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17::jsonb,$18,$19,$20,$21)")
 .bind(a.scope_id).bind(a.organization_id).bind(a.enrollment_id).bind(a.owner_id).bind(a.provider_parent).bind(a.provider_root).bind(row.try_get::<String,_>("public_key_sha256").map_err(|_|"public key digest unavailable")?).bind(row.try_get::<String,_>("attestation_sha256").map_err(|_|"registration digest unavailable")?).bind(a.root_credential_sha256).bind(a.founder_decision_sha256).bind(a.reviewed_policy_sha256).bind(a.transport_evidence_sha256).bind(&body).bind(crypto::hash(&body)).bind(document.clone()).bind(crypto::hash(&document)).bind(json!(before).to_string()).bind(&clearance).bind(crypto::hash(&clearance)).bind(a.issued_epoch as i64).bind(a.expires_epoch as i64).execute(pool).await.map_err(|_|"scope persistence failed or uncertain; inspect original ID before retry")?;
    println!(
        "{}",
        json!({"scope_id":a.scope_id,"enrollment_id":a.enrollment_id,"request_sha256":crypto::hash(&body),"issued_epoch":a.issued_epoch,"expires_epoch":a.expires_epoch,"creation_submitted":false,"original_cases_preserved":true,"new_provider_permission":false})
    );
    Ok(())
}
/// Compatibility is limited to the retained founder registration. A closed,
/// unused manual scope supplies a prior audited clearance, never an authorization
/// to retry its request. All provider facts are freshly read again after the
/// separate service policy is installed, without requiring parent_ready's
/// pre-policy zero-ALLOW condition.
pub(super) async fn recheck_service_legacy_clearance(
    pool: &PgPool,
    reader: &Turnkey,
    scope: Uuid,
    enrollment: Uuid,
    org: Uuid,
    owner: Uuid,
    expires_at: &str,
) -> Op<String> {
    let held = || "fresh exact founder legacy clearance required";
    let allowed: bool = db::query_scalar(
        "SELECT native_browser_legacy_clearance($1,$2,$3,$4,$5,$6::text::timestamptz)",
    )
    .bind(scope)
    .bind(enrollment)
    .bind(org)
    .bind(owner)
    .bind(reader.organization)
    .bind(expires_at)
    .fetch_one(pool)
    .await
    .map_err(|_| held())?;
    if !allowed {
        return Err(held());
    }
    let row = db::query("SELECT s.clearance_document,s.clearance_sha256,s.before_child_ids::text AS before_document,s.root_credential_sha256,e.credential_id FROM native_browser_oneoff_scopes s JOIN native_wallet_enrollments e ON e.id=s.enrollment_id AND e.organization_id=s.organization_id WHERE s.id=$1")
        .bind(scope).fetch_one(pool).await.map_err(|_|held())?;
    let prior_document: String = row.try_get("clearance_document").map_err(|_| held())?;
    let prior: Value = serde_json::from_str(&prior_document).map_err(|_| held())?;
    let prior_sha: String = row.try_get("clearance_sha256").map_err(|_| held())?;
    let before: Vec<Uuid> = serde_json::from_str(
        &row.try_get::<String, _>("before_document")
            .map_err(|_| held())?,
    )
    .map_err(|_| held())?;
    let original_cases: Vec<(Uuid, String, i64)> =
        serde_json::from_value(prior["original_cases"].clone()).map_err(|_| held())?;
    let retained_activities: Vec<Value> =
        serde_json::from_str(prior["activities_document"].as_str().ok_or_else(held)?)
            .map_err(|_| held())?;
    inventory_clear(
        &retained_activities,
        reader.organization,
        &original_cases,
        prior["provider_epoch"].as_i64().ok_or_else(held)?,
        prior["observed_epoch"].as_u64().ok_or_else(held)?,
    )?;
    let originals = db::query(ORIGINALS_SQL)
        .bind(org)
        .fetch_all(pool)
        .await
        .map_err(|_| held())?;
    if originals.len() != 2 || original_cases.len() != 2 {
        return Err(held());
    }
    let observed = now();
    tokio::time::timeout(Duration::from_secs(30), async {
        if reader.organization.to_string()!=native::PARENT { return Err(held()); }
        let config=reader.configs(reader.organization).await?;
        if config.pointer("/configs/quorum/threshold")!=Some(&json!(1))
            || config.pointer("/configs/quorum/userIds")!=Some(&json!([native::ROOT])) { return Err(held()); }
        root_authenticator(&reader.users(reader.organization).await?,&row.try_get::<String,_>("root_credential_sha256").map_err(|_|held())?)?;
        let (activities,children)=reader.continuation_inventory().await?;
        if !same_children(&before,&children) { return Err("original child snapshot changed; preserve historical outcome"); }
        let mut cases=Vec::new();
        let mut key_checks=Vec::new();
        for old in &originals {
            let id:Uuid=old.try_get("id").map_err(|_|held())?;
            let sha:String=old.try_get("intent_sha256").map_err(|_|held())?;
            let expected=match id.to_string().as_str() {
                "314db30e-3943-47f9-9409-8db7f479451b"=>"98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d",
                "f1577464-b68b-43c1-abc2-da162d1b7f17"=>"72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7",
                _=>return Err(held()),
            };
            if sha!=expected
                || old.try_get::<Uuid,_>("provider_parent").map_err(|_|held())?!=reader.organization
                || old.try_get::<Uuid,_>("owner_id").map_err(|_|held())?!=owner
                || old.try_get::<String,_>("state").map_err(|_|held())?!="unknown"
                || !old.try_get::<bool,_>("closed").map_err(|_|held())?
                || !old.try_get::<bool,_>("windows_closed").map_err(|_|held())?
                || old.try_get::<Option<Uuid>,_>("provider_activity").map_err(|_|held())?.is_some()
                || old.try_get::<Option<Uuid>,_>("provider_child").map_err(|_|held())?.is_some()
            {return Err(held());}
            let original_before:Vec<Uuid>=serde_json::from_str(&old.try_get::<String,_>("before_document").map_err(|_|held())?).map_err(|_|held())?;
            if !same_children(&original_before,&children) {return Err(held());}
            let key:String=old.try_get::<Option<String>,_>("credential_id").map_err(|_|held())?.ok_or_else(held)?;
            if reader.find_customer_credential(&key).await?["organizationIds"]!=json!([]) {return Err("original customer credential has a provider workspace");}
            key_checks.push(json!({"attempt_id":id,"credential_sha256":crypto::hash(&key),"missing":true}));
            cases.push((id,sha,old.try_get::<i64,_>("upper_bound").map_err(|_|held())?));
        }
        if cases!=original_cases || json!(key_checks)!=prior["original_key_checks"] {return Err(held());}
        let new_key:String=row.try_get("credential_id").map_err(|_|held())?;
        if reader.find_browser_customer(&new_key).await?["organizationIds"]!=json!([]) {return Err("original browser key already has a provider workspace");}
        let (_,date)=reader.platform_clock_observation().await?;
        let provider_epoch:i64=db::query_scalar("SELECT turnkey_checked_provider_http_epoch($1)").bind(&date).fetch_one(pool).await.map_err(|_|held())?;
        inventory_clear(&activities,reader.organization,&cases,provider_epoch,now())?;
        let document=json!({"scope_id":scope,"scope_clearance_sha256":prior_sha,"provider_parent":reader.organization,
            "observed_epoch":observed,"provider_epoch":provider_epoch,"provider_date_header":date,
            "before_child_ids":children,"original_cases":cases,"original_key_checks":key_checks,
            "complete_activity_inventory":true,"complete_child_inventory":true,"all_original_cases_reconciled":true,
            "new_browser_key_missing":true,"activities_document":json!(public_activity_inventory(&activities)?).to_string()}).to_string();
        if document.len()>524288 {return Err("bounded fresh legacy evidence required");}
        Ok(document)
    }).await.map_err(|_|"fresh original provider review timed out; no dispatch permitted")?
}

async fn close(pool: &PgPool, id: Uuid) -> Op<()> {
    db::query("UPDATE native_browser_oneoff_scopes SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp() WHERE id=$1 AND state IN('prepared','submitting')").bind(id).execute(pool).await.map_err(|_|"scope closure uncertain; never resubmit")?;
    Ok(())
}
async fn submit(pool: &PgPool, config: &Config, id: Uuid) -> Op<()> {
    let row=db::query("SELECT s.request_document,s.root_credential_sha256,s.enrollment_id,e.browser_public_key FROM native_browser_oneoff_scopes s JOIN native_wallet_enrollments e ON e.id=s.enrollment_id AND e.organization_id=s.organization_id WHERE s.id=$1 AND s.state='prepared' AND s.dispatch_attempts=0 AND s.closed_at IS NULL AND e.state='awaiting_manual_approval'").bind(id).fetch_one(pool).await.map_err(|_|"one original prepared browser scope required")?;
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(65537)
        .read_to_end(&mut bytes)
        .map_err(|_| "native browser envelope unavailable")?;
    if bytes.len() > 65536 {
        return Err("native browser envelope exceeds bound");
    }
    let envelope: Envelope =
        serde_json::from_slice(&bytes).map_err(|_| "native browser envelope invalid")?;
    let request = BrowserCreateRequest::checked(
        &config.environment,
        row.try_get("enrollment_id")
            .map_err(|_| "original enrollment unavailable")?,
        &row.try_get::<String, _>("browser_public_key")
            .map_err(|_| "original public key unavailable")?,
        &row.try_get::<String, _>("request_document")
            .map_err(|_| "original body unavailable")?,
        &row.try_get::<String, _>("root_credential_sha256")
            .map_err(|_| "original root identity unavailable")?,
        envelope,
    )?;
    let p = provider(config)?;
    tokio::time::timeout(Duration::from_secs(20), async {
        parent_ready(&p).await?;
        root_authenticator(
            &p.users(p.organization).await?,
            &row.try_get::<String, _>("root_credential_sha256")
                .map_err(|_| "original parent credential unavailable")?,
        )
    })
    .await
    .map_err(|_| "fresh parent authorization review timed out; nothing dispatched")??;
    let changed=db::query("UPDATE native_browser_oneoff_scopes SET state='submitting',dispatch_attempts=1,dispatch_started_at=clock_timestamp() WHERE id=$1 AND state='prepared' AND dispatch_attempts=0 AND closed_at IS NULL AND issued_epoch<=floor(extract(epoch FROM clock_timestamp())) AND expires_epoch>floor(extract(epoch FROM clock_timestamp()))+60").bind(id).execute(pool).await.map_err(|_|"dispatch claim uncertain; no provider retry permitted")?.rows_affected();
    if changed != 1 {
        return Err("one-use browser dispatch exhausted or expired");
    }
    let response = request.submit().await;
    let reply = match response {
        Ok(v) => v,
        Err(e) => {
            let _ = close(pool, id).await;
            return Err(e);
        }
    };
    let saved=db::query("INSERT INTO native_browser_oneoff_replies(scope_id,provider_activity,http_status,response_sha256,provider_error_code) VALUES($1,$2,$3,$4,$5)").bind(id).bind(reply.activity).bind(reply.status as i32).bind(&reply.response_sha256).bind(reply.error_code).execute(pool).await;
    close(pool, id).await?;
    saved.map_err(
        |_| "provider reply persistence uncertain; reconcile original scope without retry",
    )?;
    println!(
        "{}",
        json!({"scope_id":id,"provider_activity":reply.activity,"http_status":reply.status,"response_sha256":reply.response_sha256,"provider_error_code":reply.error_code,"state":"unknown","provider_submissions":1,"wallet_accepted":false})
    );
    Ok(())
}
async fn reconcile(pool: &PgPool, config: &Config, id: Uuid, explicit: Option<Uuid>) -> Op<()> {
    let s=db::query("SELECT s.*,e.browser_public_key,e.credential_id,(SELECT provider_activity FROM native_browser_oneoff_replies r WHERE r.scope_id=s.id) AS reply_activity FROM native_browser_oneoff_scopes s JOIN native_wallet_enrollments e ON e.id=s.enrollment_id AND e.organization_id=s.organization_id WHERE s.id=$1 AND s.dispatch_attempts=1 AND s.state IN('submitting','unknown','completed')").bind(id).fetch_one(pool).await.map_err(|_|"original consumed browser scope unavailable")?;
    if s.try_get::<String, _>("state")
        .map_err(|_| "scope state unavailable")?
        == "completed"
    {
        println!(
            "{}",
            json!({"scope_id":id,"state":"completed","provider_requests":0,"as_of_only":true})
        );
        return Ok(());
    }
    let p = provider(config)?;
    parent_ready(&p).await?;
    root_authenticator(
        &p.users(p.organization).await?,
        &s.try_get::<String, _>("root_credential_sha256")
            .map_err(|_| "original parent credential unavailable")?,
    )?;
    let (activities, after) = p.continuation_inventory().await?;
    let intent: Value = serde_json::from_str(
        &s.try_get::<String, _>("intent_document")
            .map_err(|_| "original intent unavailable")?,
    )
    .map_err(|_| "original intent invalid")?;
    let matches: Vec<_> = activities
        .iter()
        .filter(|a| a.pointer("/intent/createSubOrganizationIntentV8") == Some(&intent))
        .collect();
    if matches.len() != 1 {
        return Err("one exact original provider activity required; never resubmit");
    }
    let aid = matches[0]["id"]
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or("original activity identity invalid")?;
    let retained: Option<Uuid> = s
        .try_get("reply_activity")
        .map_err(|_| "original reply identity unavailable")?;
    if explicit.is_some_and(|v| v != aid) || retained.is_some_and(|v| v != aid) {
        return Err("original provider activity identity differs");
    }
    let raw = p.read_activity(aid).await?;
    let issued: i64 = s
        .try_get("issued_epoch")
        .map_err(|_| "original time unavailable")?;
    let expires: i64 = s
        .try_get("expires_epoch")
        .map_err(|_| "original expiry unavailable")?;
    let (child, wallet, native_vote_sha) = manual_reconciliation::activity(
        &raw,
        aid,
        p.organization,
        &intent,
        issued * 1000,
        expires * 1000,
        &[native::ROOT.to_owned()],
    )?;
    let before: Vec<Uuid> = serde_json::from_value(
        s.try_get::<Value, _>("before_child_ids")
            .map_err(|_| "original child snapshot unavailable")?,
    )
    .map_err(|_| "original child snapshot invalid")?;
    manual_reconciliation::child_delta(&before, &after, child)?;
    let public: String = s
        .try_get("browser_public_key")
        .map_err(|_| "original browser key unavailable")?;
    let compressed = azums_providers::browser_key::validate_public_key(&public)?;
    let verified = p
        .inspect_browser_customer(child, &compressed, Some(wallet))
        .await?;
    let accounts = verified["accounts"]
        .as_array()
        .filter(|v| v.len() == 2)
        .ok_or("both verified customer accounts required")?;
    for a in accounts {
        p.test_platform_signature_denial(
            child,
            a["address"].as_str().ok_or("verified address absent")?,
            format!("AZUMS_BROWSER_ONEOFF_CONTROL_NOT_TRANSACTION:{id}").as_bytes(),
            a["network"] == "base_sepolia",
        )
        .await?;
    }
    let root = verified["customer_root"]
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or("verified customer root absent")?;
    let org: Uuid = s
        .try_get("organization_id")
        .map_err(|_| "original tenant unavailable")?;
    let enrollment: Uuid = s
        .try_get("enrollment_id")
        .map_err(|_| "original enrollment unavailable")?;
    let approval_votes=raw["activity"]["votes"].as_array().ok_or("native approval votes unavailable")?.iter().map(|v|json!({"user_id":v["userId"],"selection":v["selection"],"scheme":v["scheme"],"created_at":v["createdAt"]})).collect::<Vec<_>>();
    let evidence=json!({"scope_id":id,"enrollment_id":enrollment,"request_sha256":s.try_get::<String,_>("request_sha256").map_err(|_|"request digest unavailable")?,"public_key_sha256":s.try_get::<String,_>("public_key_sha256").map_err(|_|"key digest unavailable")?,"provider_child":child,"provider_wallet":wallet,"customer_root":root,"provider_activity":aid,"activity_sha256":crypto::hash(&raw.to_string()),"native_parent_vote_sha256":native_vote_sha,"activity_created_at":raw["activity"]["createdAt"],"activity_status":raw["activity"]["status"],"native_parent_votes":approval_votes,"frozen_intent":intent,"parent_root":native::ROOT,"parent_delegated_allow_policies_absent":true,"after_child_ids":after,"customer_exclusive_root_verified":true,"native_parent_approval_verified":true,"exactly_one_child_added":true,"old_case_clearance_retained":true,"platform_signature_denials_verified":true,"provider_identity":verified}).to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "browser resolution transaction unavailable")?;
    db::query("SELECT id FROM native_wallet_enrollments WHERE id=$1 FOR UPDATE")
        .bind(enrollment)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "original enrollment lock unavailable")?;
    db::query("INSERT INTO native_browser_oneoff_resolutions(scope_id,organization_id,enrollment_id,provider_parent,provider_activity,provider_child,provider_wallet,customer_root,evidence_document,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)").bind(id).bind(org).bind(enrollment).bind(p.organization).bind(aid).bind(child).bind(wallet).bind(root).bind(&evidence).bind(crypto::hash(&evidence)).execute(&mut *tx).await.map_err(|_|"browser resolution persistence rejected; inspect original scope")?;
    for a in accounts {
        let account = a["provider_account_id"]
            .as_str()
            .and_then(|v| Uuid::parse_str(v).ok())
            .ok_or("verified account identity invalid")?;
        let network = a["network"].as_str().ok_or("verified network absent")?;
        let address = a["address"].as_str().ok_or("verified address absent")?;
        let address = if network == "base_sepolia" {
            address.to_ascii_lowercase()
        } else {
            address.to_owned()
        };
        db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging',$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(enrollment).bind(network).bind(account).bind(address).execute(&mut *tx).await.map_err(|_|"verified browser account cannot cross tenant or wallet identities")?;
    }
    db::query("UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$3,provider_wallet=$4,provider_customer_root=$5,provider_activity=$6,last_code='browser_customer_and_native_parent_creation_verified',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_manual_approval'").bind(org).bind(enrollment).bind(child).bind(wallet).bind(root).bind(aid).execute(&mut *tx).await.map_err(|_|"original browser connection rejected")?;
    db::query("UPDATE native_browser_oneoff_scopes SET state='completed',closed_at=COALESCE(closed_at,clock_timestamp()) WHERE id=$1").bind(id).execute(&mut *tx).await.map_err(|_|"original scope completion rejected")?;
    tx.commit()
        .await
        .map_err(|_| "browser completion commit uncertain; inspect original scope")?;
    println!(
        "{}",
        json!({"scope_id":id,"enrollment_id":enrollment,"provider_activity":aid,"provider_child":child,"provider_wallet":wallet,"customer_root":root,"customer_browser_key_bound":true,"platform_signing_denied":true,"customer_ownership_proof_still_required":true,"creation_or_financial_submission":false,"evidence_sha256":crypto::hash(&evidence)})
    );
    Ok(())
}
pub async fn run(pool: &PgPool, config: &Config, args: Vec<String>) -> Op<()> {
    enabled(config)?;
    match args.first().map(String::as_str) {
        Some("prepare") if args.len() == 2 => prepare(pool, config, &args[1]).await,
        Some("watchdog") if args.len() == 1 => {
            db::query("INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES($1)")
                .bind(Uuid::new_v4())
                .execute(pool)
                .await
                .map_err(|_| "browser watchdog heartbeat unavailable")?;
            db::query("UPDATE native_browser_oneoff_scopes SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp() WHERE state IN('prepared','submitting') AND expires_epoch<=floor(extract(epoch FROM clock_timestamp()))").execute(pool).await.map_err(|_|"browser watchdog closure unavailable")?;
            Ok(())
        }
        Some(action @ ("export" | "status" | "submit" | "close" | "reconcile"))
            if (args.len() == 2 || action == "reconcile" && args.len() == 3) =>
        {
            let id = Uuid::parse_str(&args[1]).map_err(|_| "original browser scope ID required")?;
            match action {
                "submit" => submit(pool, config, id).await,
                "close" => close(pool, id).await,
                "reconcile" => {
                    reconcile(
                        pool,
                        config,
                        id,
                        args.get(2)
                            .map(|v| {
                                Uuid::parse_str(v)
                                    .map_err(|_| "exact provider activity ID required")
                            })
                            .transpose()?,
                    )
                    .await
                }
                "export" => {
                    let row=db::query("SELECT s.request_document,s.root_credential_sha256,s.issued_epoch,s.expires_epoch,s.request_sha256,e.browser_public_key,s.enrollment_id FROM native_browser_oneoff_scopes s JOIN native_wallet_enrollments e ON e.id=s.enrollment_id WHERE s.id=$1 AND s.state='prepared' AND s.dispatch_attempts=0 AND s.expires_epoch>floor(extract(epoch FROM clock_timestamp()))+60").bind(id).fetch_one(pool).await.map_err(|_|"one fresh unused browser scope required")?;
                    println!(
                        "{}",
                        exported(
                            id,
                            row.try_get::<Uuid, _>("enrollment_id")
                                .map_err(|_| "enrollment unavailable")?,
                            row.try_get::<String, _>("request_document")
                                .map_err(|_| "body unavailable")?,
                            row.try_get::<String, _>("root_credential_sha256")
                                .map_err(|_| "root digest unavailable")?,
                            row.try_get::<String, _>("browser_public_key")
                                .map_err(|_| "public key unavailable")?,
                            row.try_get::<i64, _>("issued_epoch")
                                .map_err(|_| "time unavailable")?,
                            row.try_get::<i64, _>("expires_epoch")
                                .map_err(|_| "expiry unavailable")?,
                            row.try_get::<String, _>("request_sha256")
                                .map_err(|_| "request digest unavailable")?
                        )
                    );
                    Ok(())
                }
                _ => {
                    let raw:String=db::query_scalar("SELECT json_build_object('scope_id',id,'enrollment_id',enrollment_id,'state',state,'dispatch_attempts',dispatch_attempts,'issued_epoch',issued_epoch,'expires_epoch',expires_epoch,'request_sha256',request_sha256,'provider_activity',(SELECT provider_activity FROM native_browser_oneoff_replies WHERE scope_id=s.id),'resolved',EXISTS(SELECT 1 FROM native_browser_oneoff_resolutions WHERE scope_id=s.id))::text FROM native_browser_oneoff_scopes s WHERE id=$1").bind(id).fetch_one(pool).await.map_err(|_|"original browser scope unavailable")?;
                    println!("{raw}");
                    Ok(())
                }
            }
        }
        _ => Err("exact private browser oneoff command required"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const PUBLIC: &str = "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";
    #[test]
    fn retained_original_inventory_discards_provider_credentials_results_and_user_records() {
        let intent = json!({"subOrganizationName":"public-child","rootUsers":[{"oauthProviders":[{"oidcToken":"synthetic-secret"}]}]});
        let raw = vec![
            json!({"id":Uuid::from_u128(8),"organizationId":Uuid::from_u128(9),
            "type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","status":"ACTIVITY_STATUS_COMPLETED",
            "intent":{"createSubOrganizationIntentV8":intent},"result":{"exportBundle":"synthetic-secret"},"votes":[{"user":{"email":"private@example.invalid"}}]}),
        ];
        let retained = public_activity_inventory(&raw).unwrap_or_else(|_| panic!("fixture"));
        let text = json!(retained).to_string();
        assert!(
            !text.contains("synthetic-secret")
                && !text.contains("private@example.invalid")
                && !text.contains("exportBundle")
        );
        assert_eq!(
            retained[0]["original_intent_sha256"],
            crypto::hash(&intent.to_string())
        );
    }
    #[test]
    fn root_credential_must_remain_registered_to_exact_current_parent_owner() {
        let mut users = json!({"users":[{"userId":native::ROOT,"authenticators":[{"credentialId":"fixture-root"}]}]});
        let sha = crypto::hash("fixture-root");
        assert!(root_authenticator(&users, &sha).is_ok());
        for changed in [
            "revoked",
            "deleted",
            "duplicate",
            "different_root",
            "ambiguous",
        ] {
            let mut u = users.clone();
            match changed {
                "revoked" => u["users"][0]["authenticators"][0]["revoked"] = json!(true),
                "deleted" => {
                    u["users"][0]["authenticators"][0]["deletedAt"] = json!({"seconds":"1"})
                }
                "duplicate" => {
                    u["users"][0]["authenticators"] =
                        json!([{"credentialId":"fixture-root"},{"credentialId":"fixture-root"}])
                }
                "different_root" => u["users"][0]["userId"] = json!(Uuid::from_u128(12)),
                _ => {
                    u["users"][0]["authenticators"][0]["credential"] =
                        json!({"credentialId":"other"})
                }
            }
            assert!(root_authenticator(&u, &sha).is_err(), "{changed}");
        }
        users["users"][0]["authenticators"] =
            json!([{"credential":{"credentialId":"fixture-root"}}]);
        assert!(root_authenticator(&users, &sha).is_ok());
    }
    #[test]
    fn child_inventory_order_is_not_identity_and_duplicates_never_clear_a_case() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        assert!(same_children(&[a, b], &[b, a]));
        assert!(!same_children(&[a, a], &[a, a]));
        assert!(!same_children(&[a], &[a, b]));
        assert!(!same_children(&[a, b], &[a]));
    }
    #[test]
    fn rust_native_export_retains_exact_frozen_json_and_public_identity() {
        let enrollment = Uuid::from_u128(7);
        let issued = now() as i64;
        let body = json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","organizationId":native::PARENT,"timestampMs":(issued*1000).to_string(),"parameters":native::parameters(enrollment,PUBLIC).unwrap_or_else(|_|panic!("fixture"))}).to_string();
        let fixture = exported(
            Uuid::from_u128(8),
            enrollment,
            body.clone(),
            crypto::hash("fixture-root"),
            PUBLIC.to_owned(),
            issued,
            issued + 600,
            crypto::hash(&body),
        );
        assert_eq!(fixture["body"], body);
        assert_eq!(fixture["request_sha256"], crypto::hash(&body));
        assert_eq!(fixture["new_provider_permission"], false);
        assert_eq!(fixture["financial_authority"], false);
        if let Ok(path) = std::env::var("AZUMS_TEST_BROWSER_ONEOFF_EXPORT_FIXTURE") {
            std::fs::write(
                path,
                serde_json::to_vec_pretty(&fixture)
                    .unwrap_or_else(|_| panic!("fixture serialization")),
            )
            .unwrap_or_else(|_| panic!("public export fixture persistence"));
        }
    }
    #[test]
    fn missing_original_activity_or_open_window_cannot_clear_historical_uncertainty() {
        let p = Uuid::parse_str(native::PARENT).unwrap_or_else(|_| panic!("fixture"));
        let cases = vec![(Uuid::from_u128(1), "a".repeat(64), 1000)];
        assert!(inventory_clear(&[], p, &cases, 10000, 10000).is_err());
        let mut a = json!({"id":Uuid::from_u128(7),"organizationId":p,"type":"ACTIVITY_TYPE_CREATE_ORGANIZATION_V2","status":"ACTIVITY_STATUS_COMPLETED","createdAt":{"seconds":"0"}});
        assert!(inventory_clear(&[a.clone()], p, &cases, 10000, 10000).is_ok());
        assert!(inventory_clear(&[a.clone()], p, &cases, 1000, 1000).is_err());
        a["status"] = json!("UNKNOWN_STATUS");
        assert!(inventory_clear(&[a], p, &cases, 10000, 10000).is_err());
    }
}
