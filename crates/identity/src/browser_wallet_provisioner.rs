//! Isolated staging wallet provisioning. The API records customer consent and
//! proof separately. Only this process can claim a provider creation.
use super::*;
use azums_providers::{
    browser_key,
    turnkey::{Turnkey, inspect_browser_provisioning_activity},
};
use serde::Deserialize;
use std::{collections::BTreeSet, io::Read, path::Path};

type Run<T> = std::result::Result<T, &'static str>;
const CREATE: &str = "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8";
const SETTINGS: &str = "AZUMS_TURNKEY_WALLET_PROVISIONER_SETTINGS_FILE";
const APPROVAL: &str = "AZUMS_TURNKEY_WALLET_PROVISIONER_APPROVAL_FILE";
const READER_SETTINGS: &str = "AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE";
mod scale;
#[cfg(test)]
pub(super) use scale::exercise_isolated as exercise_scale_isolated;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    id: Uuid,
    parent_id: Uuid,
    service_user_id: Uuid,
    reader_user_id: Uuid,
    create_policy_id: Uuid,
    deny_policy_id: Uuid,
    issued_at: String,
    expires_at: String,
    maximum_creations: i16,
    workspaces: Vec<Uuid>,
    #[serde(default)]
    legacy_clearance_scope_id: Option<Uuid>,
}

fn utc_literal(s: &str) -> bool {
    s.len() == 20
        && s.bytes().enumerate().all(|(i, byte)| match i {
            4 | 7 => byte == b'-',
            10 => byte == b'T',
            13 | 16 => byte == b':',
            19 => byte == b'Z',
            _ => byte.is_ascii_digit(),
        })
}

impl Approval {
    fn validate(&self) -> Run<()> {
        let ids = [
            self.id,
            self.parent_id,
            self.service_user_id,
            self.reader_user_id,
            self.create_policy_id,
            self.deny_policy_id,
        ];
        if ids.iter().any(Uuid::is_nil)
            || ids.into_iter().collect::<BTreeSet<_>>().len() != ids.len()
            || !(1..=20).contains(&self.maximum_creations)
            || !(1..=20).contains(&self.workspaces.len())
            || self.workspaces.iter().any(Uuid::is_nil)
            || self.workspaces.iter().collect::<BTreeSet<_>>().len() != self.workspaces.len()
            || !utc_literal(&self.issued_at)
            || !utc_literal(&self.expires_at)
        {
            return Err("invalid wallet provisioner approval scope");
        }
        if let Some(scope) = self.legacy_clearance_scope_id {
            if scope.is_nil()
                || ids.contains(&scope)
                || self.maximum_creations != 1
                || self.parent_id.to_string() != "60d45888-5f74-48f4-bfcf-104c6ff09050"
                || self
                    .workspaces
                    .iter()
                    .map(Uuid::to_string)
                    .collect::<Vec<_>>()
                    != ["ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8"]
            {
                return Err("legacy clearance permits only the single retained founder workspace");
            }
        }
        Ok(())
    }

    fn load() -> Run<(Self, String)> {
        let path = std::env::var_os(APPROVAL).ok_or("wallet provisioner approval missing")?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| file.take(8193).read_to_end(&mut bytes))
            .map_err(|_| "wallet provisioner approval unreadable")?;
        if bytes.len() > 8192 {
            return Err("wallet provisioner approval too large");
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| "invalid wallet approval encoding")?;
        let approval: Self = serde_json::from_str(text).map_err(|_| "invalid wallet approval")?;
        approval.validate()?;
        Ok((approval, crypto::hash(text)))
    }

    fn check_policies(&self, response: &Value) -> Run<()> {
        let policies = policy_list(response)?;
        let consensus = format!("approvers.any(user, user.id == '{}')", self.service_user_id);
        let condition = format!("activity.type == '{CREATE}'");
        let deny_other = format!("activity.type != '{CREATE}'");
        let time = format!(
            "time.now >= Timestamp('{}') && time.now < Timestamp('{}')",
            self.issued_at, self.expires_at
        );
        let allows: Vec<_> = policies
            .iter()
            .filter(|p| p["effect"] == "EFFECT_ALLOW")
            .collect();
        if allows.len() != 1
            || allows[0]["policyId"] != self.create_policy_id.to_string()
            || allows[0]["condition"] != condition
            || allows[0]["consensus"] != consensus
            || allows[0]["time"] != time
            || !policies.iter().any(|p| {
                p["policyId"] == self.deny_policy_id.to_string()
                    && p["effect"] == "EFFECT_DENY"
                    && p["condition"] == deny_other
                    && p["consensus"] == consensus
                    && (p["time"].is_null() || p["time"] == "")
            })
        {
            return Err("exclusive bounded Turnkey create permission not verified");
        }
        Ok(())
    }
}

fn policy_list(response: &Value) -> Run<&Vec<Value>> {
    if response.get("pagination").is_some_and(|v| !v.is_null())
        || response
            .get("nextCursor")
            .is_some_and(|v| !v.is_null() && v != "")
    {
        return Err("incomplete provider policy inventory");
    }
    response["policies"]
        .as_array()
        .filter(|p| {
            p.len() < 100
                && p.iter()
                    .all(|v| matches!(v["effect"].as_str(), Some("EFFECT_ALLOW" | "EFFECT_DENY")))
        })
        .ok_or("complete provider policies required")
}

fn provider_uuid(value: &Value) -> Run<Uuid> {
    value
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok())
        .filter(|id| !id.is_nil())
        .ok_or("provider identity unavailable")
}

fn optional_child(value: &Value) -> Run<Option<Uuid>> {
    match value["organizationIds"].as_array().map(Vec::as_slice) {
        Some([]) => Ok(None),
        Some([id]) => Ok(Some(provider_uuid(id)?)),
        _ => Err("one original customer workspace required"),
    }
}

struct Enrollment {
    id: Uuid,
    organization_id: Uuid,
    created_by: Uuid,
    browser_public_key: String,
    public_key_sha256: String,
    registration_sha256: String,
}

impl db::FromRow<'_, db::postgres::PgRow> for Enrollment {
    fn from_row(row: &db::postgres::PgRow) -> std::result::Result<Self, db::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            organization_id: row.try_get("organization_id")?,
            created_by: row.try_get("created_by")?,
            browser_public_key: row.try_get("browser_public_key")?,
            public_key_sha256: row.try_get("public_key_sha256")?,
            registration_sha256: row.try_get("registration_sha256")?,
        })
    }
}

const CANDIDATE: &str = r#"
SELECT e.id, e.organization_id, e.created_by, k.public_key AS browser_public_key,
       k.public_key_sha256, k.registration_sha256
FROM native_wallet_enrollments e
JOIN native_browser_wallet_registrations k ON k.organization_id=e.organization_id AND k.enrollment_id=e.id
JOIN iam_memberships m ON m.organization_id=e.organization_id AND m.user_id=e.created_by
JOIN iam_users u ON u.id=e.created_by
JOIN organization_financial_admission a ON a.id=e.organization_id
WHERE e.organization_id=ANY($1) AND e.environment='staging' AND e.state='awaiting_manual_approval'
  AND e.browser_provisioning_method='manual_oneoff' AND e.authorization_method='browser_key'
  AND e.browser_public_key=k.public_key AND e.attestation_sha256=k.registration_sha256 AND k.created_by=e.created_by
  AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL AND a.allowed
  AND NOT EXISTS (SELECT 1 FROM native_browser_provisioner_dispatches d WHERE d.organization_id=e.organization_id)
  AND NOT EXISTS (SELECT 1 FROM native_wallet_accounts w WHERE w.organization_id=e.organization_id)
  AND ($2::uuid IS NOT NULL OR NOT EXISTS (SELECT 1 FROM native_wallet_enrollments prior WHERE prior.organization_id=e.organization_id AND prior.id<>e.id
    AND (prior.dispatch_attempts<>0 OR prior.provider_suborganization IS NOT NULL OR prior.state IN ('dispatching','unknown_outcome'))))
  AND NOT EXISTS (SELECT 1 FROM native_browser_oneoff_scopes s WHERE s.organization_id=e.organization_id
    AND NOT (s.state='expired' AND s.dispatch_attempts=0 AND s.closed_at IS NOT NULL))
  AND ($2::uuid IS NOT NULL OR NOT EXISTS (SELECT 1 FROM turnkey_oneoff_creations g WHERE g.organization_id=e.organization_id
    AND NOT (g.state='expired' AND g.dispatch_attempts=0 AND g.closed_at IS NOT NULL)))
  AND ($2::uuid IS NULL OR native_browser_legacy_clearance($2,e.id,e.organization_id,e.created_by,$3,$4::text::timestamptz))
ORDER BY e.created_at,e.id LIMIT 1"#;

struct Dispatch {
    enrollment_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    parent_id: Uuid,
    service_user_id: Uuid,
    approval_id: Uuid,
    approval_sha256: String,
    request_document: String,
    request_sha256: String,
    public_key_sha256: String,
    registration_sha256: String,
    browser_public_key: String,
    legacy_clearance_scope_id: Option<Uuid>,
    legacy_recheck_sha256: Option<String>,
}

impl db::FromRow<'_, db::postgres::PgRow> for Dispatch {
    fn from_row(row: &db::postgres::PgRow) -> std::result::Result<Self, db::Error> {
        Ok(Self {
            enrollment_id: row.try_get("enrollment_id")?,
            organization_id: row.try_get("organization_id")?,
            owner_id: row.try_get("owner_id")?,
            parent_id: row.try_get("parent_id")?,
            service_user_id: row.try_get("service_user_id")?,
            approval_id: row.try_get("approval_id")?,
            approval_sha256: row.try_get("approval_sha256")?,
            request_document: row.try_get("request_document")?,
            request_sha256: row.try_get("request_sha256")?,
            public_key_sha256: row.try_get("public_key_sha256")?,
            registration_sha256: row.try_get("registration_sha256")?,
            browser_public_key: row.try_get("browser_public_key")?,
            legacy_clearance_scope_id: row.try_get("legacy_clearance_scope_id")?,
            legacy_recheck_sha256: row.try_get("legacy_recheck_sha256")?,
        })
    }
}

const OUTSTANDING: &str = r#"
SELECT d.enrollment_id,d.organization_id,d.owner_id,d.parent_id,d.service_user_id,d.approval_id,d.approval_sha256,
 d.request_document,d.request_sha256,d.public_key_sha256,d.registration_sha256,e.browser_public_key,d.legacy_clearance_scope_id,d.legacy_recheck_sha256
FROM native_browser_provisioner_dispatches d
JOIN native_wallet_enrollments e ON e.organization_id=d.organization_id AND e.id=d.enrollment_id
WHERE d.parent_id=$1 AND NOT EXISTS (SELECT 1 FROM native_browser_provisioner_resolutions r WHERE r.enrollment_id=d.enrollment_id)
ORDER BY d.created_at,d.enrollment_id LIMIT 1"#;

async fn identity(client: &Turnkey, parent: Uuid, user: Uuid) -> Run<()> {
    if client.organization != parent
        || client.validate_platform_identity().await?["platform_user_id"] != user.to_string()
    {
        return Err("Turnkey provider principal does not match approval");
    }
    Ok(())
}

#[cfg(test)]
mod legacy_approval_tests {
    use super::*;
    fn fixture() -> Approval {
        Approval {
            id: Uuid::from_u128(1),
            parent_id: Uuid::parse_str("60d45888-5f74-48f4-bfcf-104c6ff09050")
                .unwrap_or_else(|_| panic!("fixture")),
            service_user_id: Uuid::from_u128(2),
            reader_user_id: Uuid::from_u128(3),
            create_policy_id: Uuid::from_u128(4),
            deny_policy_id: Uuid::from_u128(5),
            issued_at: "2026-11-24T12:00:00Z".into(),
            expires_at: "2026-11-24T12:10:00Z".into(),
            maximum_creations: 1,
            workspaces: vec![
                Uuid::parse_str("ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8")
                    .unwrap_or_else(|_| panic!("fixture")),
            ],
            legacy_clearance_scope_id: Some(Uuid::from_u128(6)),
        }
    }
    #[test]
    fn legacy_approval_is_one_workspace_one_creation_and_distinct_scope() {
        assert!(fixture().validate().is_ok());
        for change in [
            "nil_scope",
            "same_scope",
            "wrong_parent",
            "wrong_workspace",
            "extra_workspace",
            "extra_budget",
        ] {
            let mut value = fixture();
            match change {
                "nil_scope" => value.legacy_clearance_scope_id = Some(Uuid::nil()),
                "same_scope" => value.legacy_clearance_scope_id = Some(value.id),
                "wrong_parent" => value.parent_id = Uuid::from_u128(20),
                "wrong_workspace" => value.workspaces = vec![Uuid::from_u128(21)],
                "extra_workspace" => value.workspaces.push(Uuid::from_u128(21)),
                _ => value.maximum_creations = 2,
            }
            assert!(value.validate().is_err(), "{change}");
        }
    }
    #[test]
    fn normal_approval_does_not_infer_legacy_authority() {
        let mut value = fixture();
        value.legacy_clearance_scope_id = None;
        value.workspaces = vec![Uuid::from_u128(21)];
        value.maximum_creations = 2;
        assert!(value.validate().is_ok());
        let raw = json!({"id":value.id,"parent_id":value.parent_id,"reader_user_id":value.reader_user_id,
            "service_user_id":value.service_user_id,"create_policy_id":value.create_policy_id,
            "deny_policy_id":value.deny_policy_id,"issued_at":value.issued_at,"expires_at":value.expires_at,
            "maximum_creations":value.maximum_creations,"workspaces":value.workspaces});
        let parsed: Approval = serde_json::from_value(raw).unwrap_or_else(|_| panic!("fixture"));
        assert!(parsed.legacy_clearance_scope_id.is_none());
    }
}

fn current_millis() -> Run<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .ok_or("wallet provisioner clock unavailable")
}

async fn claim(
    pool: &PgPool,
    config: &Config,
    candidate: &Enrollment,
    approval: &Approval,
    approval_sha: &str,
    document: &str,
    legacy_recheck: Option<&str>,
) -> Run<()> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "wallet provisioning database unavailable")?;
    db::query("SET LOCAL lock_timeout = '1500ms'")
        .execute(&mut *tx)
        .await
        .map_err(|_| "wallet lock setup failed")?;
    let active: bool = db::query_scalar("SELECT o.status='active' AND a.allowed FROM organizations o JOIN organization_financial_admission a ON a.id=o.id WHERE o.id=$1 FOR UPDATE OF o")
        .bind(candidate.organization_id).fetch_one(&mut *tx).await.map_err(|_| "wallet workspace unavailable")?;
    if !active {
        return Err("wallet workspace is restricted");
    }
    subscriptions::require_new_chargeable(&mut tx, config, candidate.organization_id)
        .await
        .map_err(|_| "wallet workspace does not allow provisioning")?;
    db::query("INSERT INTO native_browser_provisioner_dispatches(enrollment_id,organization_id,owner_id,parent_id,service_user_id,approval_id,approval_sha256,maximum_creations,request_document,request_sha256,public_key_sha256,registration_sha256,expires_at,legacy_clearance_scope_id,legacy_recheck_document,legacy_recheck_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13::text::timestamptz,$14,$15,$16)")
        .bind(candidate.id).bind(candidate.organization_id).bind(candidate.created_by)
        .bind(approval.parent_id).bind(approval.service_user_id).bind(approval.id).bind(approval_sha)
        .bind(approval.maximum_creations).bind(document).bind(crypto::hash(document))
        .bind(&candidate.public_key_sha256).bind(&candidate.registration_sha256).bind(&approval.expires_at)
        .bind(approval.legacy_clearance_scope_id).bind(legacy_recheck).bind(legacy_recheck.map(crypto::hash))
        .execute(&mut *tx).await.map_err(|_| "wallet dispatch held by original request or approval limits")?;
    tx.commit()
        .await
        .map_err(|_| "wallet dispatch commit uncertain; inspect original request")
}

async fn reconcile(
    pool: &PgPool,
    reader: &Turnkey,
    dispatch: &Dispatch,
    hinted: Option<Uuid>,
) -> Run<bool> {
    let public_key = browser_key::validate_public_key(&dispatch.browser_public_key)?;
    let Some(child) = optional_child(&reader.find_browser_customer(&public_key).await?)? else {
        return Ok(false);
    };
    let body: Value = serde_json::from_str(&dispatch.request_document)
        .map_err(|_| "invalid frozen wallet request")?;
    let activity_id = if let Some(hint) = hinted {
        hint
    } else {
        let activities = reader.browser_provisioning_activities().await?;
        let mut matches = activities.iter().filter(|a| {
            a.pointer("/intent/createSubOrganizationIntentV8") == body.get("parameters")
        });
        let Some(found) = matches.next() else {
            return Ok(false);
        };
        if matches.next().is_some() {
            return Err("ambiguous original Turnkey activity");
        }
        provider_uuid(&found["id"])?
    };
    let observed = reader.read_activity(activity_id).await?;
    let (observed_id, observed_child, wallet) = inspect_browser_provisioning_activity(
        &observed,
        dispatch.parent_id,
        dispatch.service_user_id,
        &body,
    )?;
    if observed_id != activity_id || observed_child != child {
        return Err("original provider activity and customer workspace differ");
    }
    let verified = reader
        .inspect_browser_customer(child, &public_key, Some(wallet))
        .await?;
    let child_policies = reader.browser_provisioning_child_policies(child).await?;
    if policy_list(&child_policies)?
        .iter()
        .any(|v| v["effect"] == "EFFECT_ALLOW")
        || verified["customer_exclusive_root_verified"] != true
        || verified["recovery_overrides_absent"] != true
    {
        return Err("customer-exclusive wallet authority cannot be verified");
    }
    let root = provider_uuid(&verified["customer_root"])?;
    let accounts = verified["accounts"]
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or("both customer wallet accounts required")?;
    let evidence = json!({
        "enrollment_id":dispatch.enrollment_id,"organization_id":dispatch.organization_id,"owner_id":dispatch.owner_id,
        "parent_id":dispatch.parent_id,"service_user_id":dispatch.service_user_id,
        "approval_id":dispatch.approval_id,"approval_sha256":dispatch.approval_sha256,
        "request_sha256":dispatch.request_sha256,"public_key_sha256":dispatch.public_key_sha256,
        "registration_sha256":dispatch.registration_sha256,"provider_activity":activity_id,
        "provider_child":child,"provider_wallet":wallet,"customer_root":root,
        "customer_exclusive_root_verified":true,"platform_signing_authority_absent":true,
        "completed_provider_creation_verified":true,"old_case_clearance_retained":true,
        "legacy_clearance_scope_id":dispatch.legacy_clearance_scope_id,"legacy_recheck_sha256":dispatch.legacy_recheck_sha256,
        "provider_activity_sha256":crypto::hash(&observed.to_string()),"provider_identity":verified,
    })
    .to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "wallet resolution database unavailable")?;
    db::query("SET LOCAL lock_timeout = '1500ms'")
        .execute(&mut *tx)
        .await
        .map_err(|_| "wallet lock setup failed")?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(dispatch.organization_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "original wallet workspace unavailable")?;
    db::query(
        "SELECT id FROM native_wallet_enrollments WHERE id=$1 AND organization_id=$2 FOR UPDATE",
    )
    .bind(dispatch.enrollment_id)
    .bind(dispatch.organization_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "original enrollment unavailable")?;
    let inserted = db::query("INSERT INTO native_browser_provisioner_resolutions(enrollment_id,organization_id,provider_activity,provider_child,provider_wallet,customer_root,evidence_document,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (enrollment_id) DO NOTHING")
        .bind(dispatch.enrollment_id).bind(dispatch.organization_id)
        .bind(activity_id).bind(child).bind(wallet).bind(root).bind(&evidence).bind(crypto::hash(&evidence))
        .execute(&mut *tx).await.map_err(|_| "original wallet resolution rejected")?.rows_affected();
    if inserted == 0 {
        return Ok(false);
    }
    for account in accounts {
        let network = account["network"]
            .as_str()
            .ok_or("wallet network unavailable")?;
        let raw_address = account["address"]
            .as_str()
            .ok_or("wallet address unavailable")?;
        let address = if network == "base_sepolia" {
            raw_address.to_ascii_lowercase()
        } else {
            raw_address.to_owned()
        };
        db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging',$4,$5,$6)")
            .bind(Uuid::new_v4()).bind(dispatch.organization_id).bind(dispatch.enrollment_id)
            .bind(network).bind(provider_uuid(&account["provider_account_id"])?).bind(address)
            .execute(&mut *tx).await.map_err(|_| "verified provider account conflicts with an existing wallet")?;
    }
    let changed = db::query("UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$3,provider_wallet=$4,provider_customer_root=$5,provider_activity=$6,last_code='browser_customer_and_service_creation_verified',updated_at=clock_timestamp() WHERE id=$1 AND organization_id=$2 AND state='awaiting_manual_approval'")
        .bind(dispatch.enrollment_id).bind(dispatch.organization_id).bind(child).bind(wallet).bind(root).bind(activity_id)
        .execute(&mut *tx).await.map_err(|_| "verified original wallet connection rejected")?.rows_affected();
    if changed != 1 {
        return Err("original wallet enrollment state changed");
    }
    tx.commit()
        .await
        .map_err(|_| "wallet resolution commit uncertain; read original")?;
    Ok(true)
}

async fn tick(
    pool: &PgPool,
    config: &Config,
    approval: &Approval,
    approval_sha: &str,
    reader: &Turnkey,
) -> Run<&'static str> {
    if let Some(original) = db::query_as::<_, Dispatch>(OUTSTANDING)
        .bind(approval.parent_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| "original wallet queue unavailable")?
    {
        identity(reader, approval.parent_id, approval.reader_user_id).await?;
        return Ok(if reconcile(pool, reader, &original, None).await? {
            "connected"
        } else {
            "checking_original"
        });
    }
    let valid: bool = db::query_scalar("SELECT $1::text::timestamptz <= clock_timestamp() AND $2::text::timestamptz > clock_timestamp() + interval '60 seconds' AND $2::text::timestamptz - $1::text::timestamptz BETWEEN interval '1 second' AND interval '15 minutes'")
        .bind(&approval.issued_at).bind(&approval.expires_at).fetch_one(pool).await.map_err(|_| "invalid provider approval timestamps")?;
    if !valid {
        return Ok("creation_window_closed");
    }
    let Some(candidate) = db::query_as::<_, Enrollment>(CANDIDATE)
        .bind(&approval.workspaces)
        .bind(approval.legacy_clearance_scope_id)
        .bind(approval.parent_id)
        .bind(&approval.expires_at)
        .fetch_optional(pool)
        .await
        .map_err(|_| "customer wallet queue unavailable")?
    else {
        return Ok("no_eligible_request");
    };
    let path = std::env::var_os(SETTINGS).ok_or("private Turnkey provisioner settings missing")?;
    let writer = Turnkey::load(&config.environment, Path::new(&path))?;
    process_candidate(
        pool,
        config,
        approval,
        approval_sha,
        reader,
        &writer,
        candidate,
    )
    .await
}

async fn process_candidate(
    pool: &PgPool,
    config: &Config,
    approval: &Approval,
    approval_sha: &str,
    reader: &Turnkey,
    writer: &Turnkey,
    candidate: Enrollment,
) -> Run<&'static str> {
    identity(reader, approval.parent_id, approval.reader_user_id).await?;
    identity(writer, approval.parent_id, approval.service_user_id).await?;
    approval.check_policies(&reader.policies().await?)?;
    let key = browser_key::validate_public_key(&candidate.browser_public_key)?;
    if optional_child(&reader.find_browser_customer(&key).await?)?.is_some() {
        return Err("original browser public key already belongs to a workspace");
    }
    let legacy_recheck = match approval.legacy_clearance_scope_id {
        Some(scope) => Some(
            crate::browser_oneoff::recheck_service_legacy_clearance(
                pool,
                reader,
                scope,
                candidate.id,
                candidate.organization_id,
                candidate.created_by,
                &approval.expires_at,
            )
            .await?,
        ),
        None => None,
    };
    let body = writer.browser_provisioning_body(
        candidate.id,
        &candidate.browser_public_key,
        current_millis()?,
    )?;
    let document = body.to_string();
    claim(
        pool,
        config,
        &candidate,
        approval,
        approval_sha,
        &document,
        legacy_recheck.as_deref(),
    )
    .await?;
    // No further path can submit this enrollment, even on timeout or crash.
    let response = writer
        .submit_browser_provisioning(candidate.id, &candidate.browser_public_key, &body)
        .await;
    let hint = response
        .ok()
        .and_then(|r| provider_uuid(&r["activity"]["id"]).ok());
    let original = Dispatch {
        enrollment_id: candidate.id,
        organization_id: candidate.organization_id,
        owner_id: candidate.created_by,
        parent_id: approval.parent_id,
        service_user_id: approval.service_user_id,
        approval_id: approval.id,
        approval_sha256: approval_sha.to_owned(),
        request_sha256: crypto::hash(&document),
        request_document: document,
        public_key_sha256: candidate.public_key_sha256,
        registration_sha256: candidate.registration_sha256,
        browser_public_key: candidate.browser_public_key,
        legacy_clearance_scope_id: approval.legacy_clearance_scope_id,
        legacy_recheck_sha256: legacy_recheck.as_deref().map(crypto::hash),
    };
    Ok(if reconcile(pool, reader, &original, hint).await? {
        "connected"
    } else {
        "checking_original"
    })
}

async fn configured_tick(pool: &PgPool, config: &Config) -> Run<&'static str> {
    let (approval, sha) = Approval::load()?;
    let path =
        std::env::var_os(READER_SETTINGS).ok_or("independent Turnkey reader settings missing")?;
    let reader = Turnkey::load(&config.environment, Path::new(&path))?;
    tokio::time::timeout(
        std::time::Duration::from_secs(75),
        tick(pool, config, &approval, &sha, &reader),
    )
    .await
    .map_err(|_| "wallet provisioner timed out; inspect original dispatch")?
}

pub async fn run(pool: &PgPool, config: &Config, args: Vec<String>) -> Run<()> {
    if config.environment != "staging"
        || config.browser_origin != "https://staging.getazums.com"
        || std::env::var("AZUMS_WALLET_PROVISIONER_ENABLED").as_deref() != Ok("true")
    {
        return Err("explicit staging wallet provisioner activation is required");
    }
    match args.as_slice() {
        [command] if command == "tick" => {
            let result = configured_tick(pool, config).await?;
            println!("{}", json!({"wallet_provisioner":result}));
            Ok(())
        }
        [command] if command == "scale-tick" => {
            let mut cursor = scale::Cursor::default();
            let result = scale::configured_tick(pool, config, &mut cursor).await?;
            println!("{}", result);
            Ok(())
        }
        [command] if command == "scale-serve" => {
            let mut cursor = scale::Cursor::default();
            loop {
                match scale::configured_tick(pool, config, &mut cursor).await {
                    Ok(status) => tracing::info!(wallet_scale_provisioner = %status),
                    Err(reason) => tracing::warn!(wallet_scale_provisioner = "held", reason),
                }
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            }
        }
        [command] if command == "serve" => loop {
            match configured_tick(pool, config).await {
                Ok(status) => tracing::info!(wallet_provisioner = status),
                // Errors are static. Never emit provider bodies, SQL or secrets.
                Err(code) => tracing::warn!(wallet_provisioner = "held", reason = code),
            }
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        },
        _ => Err("wallet provisioner command must be tick, serve, scale-tick or scale-serve"),
    }
}

#[cfg(test)]
pub(super) async fn exercise_isolated(
    pool: &PgPool,
    config: &Config,
    workspace: Uuid,
    reader: &Turnkey,
    writer: &Turnkey,
    parent_id: Uuid,
    reader_user_id: Uuid,
    service_user_id: Uuid,
    configure_policies: impl FnOnce(Value),
) -> Run<()> {
    let (issued_at, expires_at): (String, String) = db::query_as(
        r#"SELECT to_char((clock_timestamp()-interval '5 seconds') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"'),
                   to_char((clock_timestamp()+interval '5 minutes') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"')"#,
    )
    .fetch_one(pool)
    .await
    .map_err(|_| "isolated clock unavailable")?;
    let approval = Approval {
        id: Uuid::new_v4(),
        parent_id,
        reader_user_id,
        service_user_id,
        create_policy_id: Uuid::new_v4(),
        deny_policy_id: Uuid::new_v4(),
        issued_at,
        expires_at,
        maximum_creations: 1,
        workspaces: vec![workspace],
        legacy_clearance_scope_id: None,
    };
    approval.validate()?;
    let consensus = format!(
        "approvers.any(user, user.id == '{}')",
        approval.service_user_id
    );
    configure_policies(json!({"policies":[
        {"policyId":approval.create_policy_id,"effect":"EFFECT_ALLOW","consensus":consensus,
         "condition":format!("activity.type == '{CREATE}'"),
         "time":format!("time.now >= Timestamp('{}') && time.now < Timestamp('{}')",approval.issued_at,approval.expires_at)},
        {"policyId":approval.deny_policy_id,"effect":"EFFECT_DENY","consensus":consensus,
         "condition":format!("activity.type != '{CREATE}'")}
    ]}));
    let sha = crypto::hash("isolated one-creation provisioning allowance");
    let original = || async {
        db::query_as::<_, Enrollment>(CANDIDATE)
            .bind(&approval.workspaces)
            .bind(approval.legacy_clearance_scope_id)
            .bind(approval.parent_id)
            .bind(&approval.expires_at)
            .fetch_one(pool)
            .await
            .map_err(|_| "isolated original enrollment unavailable")
    };
    let (first, second) = (original().await?, original().await?);
    let (left, right) = tokio::join!(
        process_candidate(pool, config, &approval, &sha, reader, writer, first),
        process_candidate(pool, config, &approval, &sha, reader, writer, second)
    );
    assert!(
        matches!(left, Ok("connected")) && right.is_err()
            || matches!(right, Ok("connected")) && left.is_err(),
        "isolated concurrent provisioning result: {left:?}, {right:?}"
    );
    assert_eq!(
        tick(pool, config, &approval, &sha, reader).await?,
        "no_eligible_request"
    );
    Ok(())
}
