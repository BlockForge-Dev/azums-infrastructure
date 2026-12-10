//! Private, evidence-gated continuation. No provider submit or signing method.
//! A missing activity is NOT proof of no effect for a consumed reservation.
use super::*;
use azums_providers::turnkey::Turnkey;
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    id: Uuid,
    predecessor_id: Uuid,
    candidate_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    provider_parent: Uuid,
    issued_epoch: u64,
    expires_epoch: u64,
    founder_approval_sha256: String,
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
impl Approval {
    fn scope(&self) -> super::manual_wallets::Scope {
        super::manual_wallets::Scope {
            attempt_id: self.candidate_id,
            organization_id: self.organization_id,
            owner_id: self.owner_id,
            provider_parent: self.provider_parent,
            issued_epoch: self.issued_epoch,
            expires_epoch: self.expires_epoch,
            continuation_id: Some(self.id),
        }
    }
    fn validate(&self, epoch: u64) -> std::result::Result<(), &'static str> {
        self.scope()
            .validate("staging", "https://staging.getazums.com", epoch)?;
        if self.predecessor_id.is_nil()
            || self.predecessor_id == self.candidate_id
            || self.id == self.predecessor_id
            || !digest(&self.founder_approval_sha256)
        {
            return Err("exact fresh founder continuation approval required");
        }
        Ok(())
    }
}
struct Original {
    id: Uuid,
    org: Uuid,
    owner: Uuid,
    parent: Uuid,
    state: String,
    dispatches: i32,
    closed: bool,
    intent: Value,
    intent_sha: String,
    before: Vec<Uuid>,
    before_sha: String,
    activity: Option<Uuid>,
    armed_ms: i64,
    expires_ms: i64,
    root: Uuid,
}
async fn original(pool: &PgPool, id: Uuid) -> std::result::Result<Original, &'static str> {
    let row=db::query("SELECT *,closed_at IS NOT NULL AS closed,floor(extract(epoch FROM armed_at)*1000)::bigint AS armed_ms,floor(extract(epoch FROM expires_at)*1000)::bigint AS expires_ms,before_child_ids::text AS before_document FROM turnkey_oneoff_creations WHERE id=$1")
        .bind(id).fetch_one(pool).await.map_err(|_|"original guard unavailable")?;
    let text: String = row
        .try_get("intent_document")
        .map_err(|_| "original intent unavailable")?;
    let before: String = row
        .try_get("before_document")
        .map_err(|_| "original child snapshot unavailable")?;
    Ok(Original {
        id,
        org: row
            .try_get("organization_id")
            .map_err(|_| "original tenant unavailable")?,
        owner: row
            .try_get("owner_id")
            .map_err(|_| "original owner unavailable")?,
        parent: row
            .try_get("provider_parent")
            .map_err(|_| "original parent unavailable")?,
        state: row
            .try_get("state")
            .map_err(|_| "original state unavailable")?,
        dispatches: row
            .try_get("dispatch_attempts")
            .map_err(|_| "original reservation unavailable")?,
        closed: row
            .try_get("closed")
            .map_err(|_| "original closure unavailable")?,
        intent: serde_json::from_str(&text).map_err(|_| "original intent invalid")?,
        intent_sha: row
            .try_get("intent_sha256")
            .map_err(|_| "original digest unavailable")?,
        before: serde_json::from_str(&before).map_err(|_| "original snapshot invalid")?,
        before_sha: row
            .try_get("before_sha256")
            .map_err(|_| "original snapshot digest unavailable")?,
        activity: row
            .try_get("provider_activity")
            .map_err(|_| "original activity unavailable")?,
        armed_ms: row
            .try_get("armed_ms")
            .map_err(|_| "original start unavailable")?,
        expires_ms: row
            .try_get("expires_ms")
            .map_err(|_| "original expiry unavailable")?,
        root: row
            .try_get("provider_root")
            .map_err(|_| "original device owner unavailable")?,
    })
}
struct Proof {
    kind: &'static str,
    activity: Option<Uuid>,
    document: String,
}
fn timestamp_ms(value: &Value) -> Option<i64> {
    let seconds = value
        .pointer("/createdAt/seconds")?
        .as_str()?
        .parse::<i64>()
        .ok()?;
    let nanos = value.pointer("/createdAt/nanos")?;
    let nanos = nanos.as_u64().or_else(|| nanos.as_str()?.parse().ok())?;
    if seconds < 0 || nanos >= 1_000_000_000 {
        return None;
    }
    seconds
        .checked_mul(1000)?
        .checked_add((nanos / 1_000_000) as i64)
}
fn verified_inventory<'a>(
    g: &Original,
    activities: &'a [Value],
    children: &[Uuid],
    credential_empty: bool,
    complete: bool,
    epoch: u64,
) -> std::result::Result<Vec<&'a Value>, &'static str> {
    let before: std::collections::BTreeSet<_> = g.before.iter().copied().collect();
    let after: std::collections::BTreeSet<_> = children.iter().copied().collect();
    let name = g.intent["subOrganizationName"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("original child name missing")?;
    if !complete
        || activities.len() >= 100
        || children.len() >= 100
        || !credential_empty
        || !g.closed
        || !matches!(g.state.as_str(), "expired" | "unknown" | "failed")
        || epoch.saturating_mul(1000) < g.expires_ms as u64
        || crypto::hash(&g.intent.to_string()) != g.intent_sha
        || crypto::hash(&serde_json::to_string(&g.before).map_err(|_| "snapshot encoding failed")?)
            != g.before_sha
        || before.len() != g.before.len()
        || after.len() != children.len()
        || before != after
    {
        return Err("fresh complete original no-effect evidence required; continuation blocked");
    }
    let matching: Vec<_> = activities
        .iter()
        .filter(|a| {
            a.get("intent")
                .and_then(Value::as_object)
                .is_some_and(|intents| intents.values().any(|v| v["subOrganizationName"] == name))
                || g.activity.is_some_and(|id| a["id"] == id.to_string())
        })
        .collect();
    Ok(matching)
}
fn judge(
    g: &Original,
    activities: &[Value],
    children: &[Uuid],
    credential_empty: bool,
    complete: bool,
    epoch: u64,
) -> std::result::Result<Proof, &'static str> {
    let matching = verified_inventory(g, activities, children, credential_empty, complete, epoch)?;
    let (kind, activity) = if g.dispatches == 0
        && g.state == "expired"
        && matching.is_empty()
        && g.activity.is_none()
    {
        ("expired_without_reservation", None)
    } else if g.dispatches == 1 && matching.len() == 1 {
        let a = matching[0];
        let id = a["id"]
            .as_str()
            .and_then(|v| Uuid::parse_str(v).ok())
            .ok_or("original provider activity missing")?;
        let created = timestamp_ms(a).ok_or("original activity timestamp missing")?;
        if a["organizationId"] != g.parent.to_string()
            || a["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
            || a["status"] != "ACTIVITY_STATUS_REJECTED"
            || a.pointer("/intent/createSubOrganizationIntentV8") != Some(&g.intent)
            || !a
                .get("result")
                .is_none_or(|r| r.is_null() || r.as_object().is_some_and(serde_json::Map::is_empty))
            || created < g.armed_ms
            || created >= g.expires_ms
            || g.activity.is_some_and(|old| old != id)
        {
            return Err(
                "unknown, pending, failed or conflicting effects cannot authorize another attempt",
            );
        }
        ("provider_rejected_before_execution", Some(id))
    } else {
        return Err("absence alone cannot resolve a consumed reservation");
    };
    let document=json!({"predecessor_id":g.id,"provider_parent":g.parent,"original_intent_sha256":g.intent_sha,"observed_epoch":epoch,"complete_activity_inventory":true,"complete_child_inventory":true,"credential_lookup_empty":true,"before_sha256":g.before_sha,"after_sha256":g.before_sha,"matching_creation_count":matching.len(),"original_dispatch_not_reserved":g.dispatches==0,"activity_id":activity,"activity_status":if activity.is_some(){"ACTIVITY_STATUS_REJECTED"}else{"not_submitted"},"activity_exact_intent_and_window":activity.is_some(),"activity_has_no_result":true}).to_string();
    Ok(Proof {
        kind,
        activity,
        document,
    })
}
async fn observe(
    pool: &PgPool,
    provider: &Turnkey,
    g: &Original,
    disposition: Option<&request_window::Disposition>,
) -> std::result::Result<Proof, &'static str> {
    let epoch = now();
    tokio::time::timeout(Duration::from_secs(20), async {
        if provider.organization != g.parent {
            return Err("original parent mismatch");
        }
        provider.validate_platform_identity().await?;
        let config = provider.configs(g.parent).await?;
        if config.pointer("/configs/quorum/userIds") != Some(&json!([g.root]))
            || config.pointer("/configs/quorum/threshold") != Some(&json!(1))
        {
            return Err("original provider device owner changed");
        }
        let policies = provider.policies().await?;
        if policies["policies"]
            .as_array()
            .is_none_or(|v| v.iter().any(|p| p["effect"] == "EFFECT_ALLOW"))
        {
            return Err("delegated provider authority remains unresolved");
        }
        let (activities, children) = provider.continuation_inventory().await?;
        let credential = g
            .intent
            .pointer("/rootUsers/0/authenticators/0/attestation/credentialId")
            .and_then(Value::as_str)
            .ok_or("original credential binding missing")?;
        let matches = provider.find_customer_credential(credential).await?;
        let empty = matches["organizationIds"]
            .as_array()
            .is_some_and(Vec::is_empty);
        let proof = match judge(g, &activities, &children, empty, true, epoch) {
            Ok(proof) => proof,
            Err(original_error) => {
                let Some(disposition) = disposition else {
                    return Err(original_error);
                };
                let (identity, date) = provider.platform_clock_observation().await?;
                if identity["organizationId"] != g.parent.to_string()
                    || identity["userId"] == g.root.to_string()
                {
                    return Err("provider clock reader differs from reviewed platform identity");
                }
                let provider_epoch: Option<i64> =
                    db::query_scalar("SELECT turnkey_checked_provider_http_epoch($1)")
                        .bind(&date)
                        .fetch_one(pool)
                        .await
                        .map_err(|_| "provider clock validation unavailable")?;
                request_window::proof(
                    g,
                    &activities,
                    &children,
                    empty,
                    disposition,
                    (
                        &date,
                        provider_epoch.ok_or("provider clock header invalid")?,
                    ),
                    epoch,
                )?
            }
        };
        if let Some(id) = proof.activity {
            let readback = provider.read_activity(id).await?;
            // A conflicting direct result invalidates the whole inventory.
            let fresh = judge(
                g,
                &[readback["activity"].clone()],
                &children,
                empty,
                true,
                epoch,
            )?;
            if fresh.document != proof.document {
                return Err("original activity readback changed");
            }
        }
        Ok(proof)
    })
    .await
    .map_err(|_| "provider reconciliation incomplete; no continuation")?
}
fn enabled(config: &Config) -> std::result::Result<(), &'static str> {
    if config.environment != "staging"
        || config.browser_origin != "https://staging.getazums.com"
        || std::env::var("AZUMS_ONEOFF_CONTINUATION_RECONCILIATION_ENABLED").as_deref()
            != Ok("true")
    {
        return Err("separately approved continuation reconciliation is not activated");
    }
    Ok(())
}
fn document<T: serde::de::DeserializeOwned>(path: &Path) -> std::result::Result<T, &'static str> {
    let raw = std::fs::read(path).map_err(|_| "private founder approval unavailable")?;
    if raw.len() > 8192 {
        return Err("bounded private founder approval required");
    }
    serde_json::from_slice(&raw).map_err(|_| "invalid private founder approval")
}
pub(super) async fn authorize(
    pool: &PgPool,
    config: &Config,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    enabled(config)?;
    let a: Approval = document(path)?;
    a.validate(now())?;
    let request_sha =
        crypto::hash(&serde_json::to_string(&a).map_err(|_| "approval encoding failed")?);
    if let Some(old) = db::query_scalar::<_, String>(
        "SELECT request_sha256 FROM turnkey_continuation_approvals WHERE id=$1",
    )
    .bind(a.id)
    .fetch_optional(pool)
    .await
    .map_err(|_| "continuation read unavailable")?
    {
        if old != request_sha {
            return Err("original approval cannot be changed");
        }
        println!(
            "{}",
            json!({"continuation_id":a.id,"retained_authorization":true,"new_dispatch_authorized_by_this_output":false})
        );
        return Ok(());
    }
    let g = original(pool, a.predecessor_id).await?;
    if (g.org, g.owner, g.parent) != (a.organization_id, a.owner_id, a.provider_parent) {
        return Err("original customer target changed");
    }
    let file = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
        .map_err(|_| "read-only provider identity unavailable")?;
    let provider = Turnkey::load("staging", Path::new(&file))?;
    let disposition = request_window::retained(pool, &g).await?;
    if disposition
        .as_ref()
        .is_some_and(|r| r.founder_sha == a.founder_approval_sha256)
    {
        return Err("original disposition review is not continuation consent");
    }
    let proof = observe(pool, &provider, &g, disposition.as_ref()).await?;
    let scope_sha =
        crypto::hash(&serde_json::to_string(&a.scope()).map_err(|_| "scope encoding failed")?);
    db::query("INSERT INTO turnkey_continuation_approvals(id,predecessor_id,candidate_id,organization_id,owner_id,provider_parent,original_intent_sha256,manual_scope_sha256,founder_approval_sha256,request_sha256,proof_kind,provider_activity,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)")
        .bind(a.id).bind(a.predecessor_id).bind(a.candidate_id).bind(a.organization_id).bind(a.owner_id).bind(a.provider_parent).bind(g.intent_sha).bind(scope_sha).bind(a.founder_approval_sha256).bind(request_sha).bind(proof.kind).bind(proof.activity).bind(&proof.document).bind(crypto::hash(&proof.document)).bind(a.issued_epoch as i64).bind(a.expires_epoch as i64).execute(pool).await.map_err(|_|"continuation rejected; preserve original history and reconcile")?;
    println!(
        "{}",
        json!({"continuation_id":a.id,"candidate_id":a.candidate_id,"eligibility_recorded":true,"creation_armed":false,"provider_request_submitted":false,"wallet_created":false})
    );
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntentApproval {
    continuation_id: Uuid,
    candidate_id: Uuid,
    intent_sha256: String,
    registration_sha256: String,
    founder_approval_sha256: String,
    issued_epoch: u64,
    expires_epoch: u64,
    #[serde(default)]
    accepted_registration_finalization: bool,
}
pub(super) struct PreparedIntent {
    a: IntentApproval,
    proof: Proof,
}
impl PreparedIntent {
    pub(super) fn expires_epoch(&self) -> i64 {
        self.a.expires_epoch as i64
    }
    pub(super) async fn persist(
        &self,
        conn: &mut PgConnection,
    ) -> std::result::Result<(), &'static str> {
        db::query("INSERT INTO turnkey_continuation_intents(candidate_id,continuation_id,intent_sha256,registration_sha256,founder_approval_sha256,evidence_document,evidence_sha256,issued_epoch,expires_epoch,accepted_registration_finalization) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(self.a.candidate_id).bind(self.a.continuation_id).bind(&self.a.intent_sha256).bind(&self.a.registration_sha256).bind(&self.a.founder_approval_sha256).bind(&self.proof.document).bind(crypto::hash(&self.proof.document)).bind(self.a.issued_epoch as i64).bind(self.a.expires_epoch as i64).bind(self.a.accepted_registration_finalization).execute(conn).await.map_err(|_|"exact fresh intent approval unavailable")?;
        Ok(())
    }
}
pub(super) struct PendingIntent {
    a: IntentApproval,
    predecessor: Uuid,
}
impl PendingIntent {
    pub(super) async fn reconcile(
        self,
        pool: &PgPool,
        provider: &Turnkey,
    ) -> std::result::Result<PreparedIntent, &'static str> {
        let g = original(pool, self.predecessor).await?;
        Ok(PreparedIntent {
            a: self.a,
            proof: observe(
                pool,
                provider,
                &g,
                request_window::retained(pool, &g).await?.as_ref(),
            )
            .await?,
        })
    }
}
pub(super) async fn preflight_intent(
    pool: &PgPool,
    config: &Config,
    candidate: Uuid,
    sha: &str,
    registration_sha: &str,
) -> std::result::Result<Option<PendingIntent>, &'static str> {
    let row:Option<(Uuid,Uuid,String,i64,i64)>=db::query_as("SELECT id,predecessor_id,founder_approval_sha256,expires_epoch,issued_epoch FROM turnkey_continuation_approvals WHERE candidate_id=$1").bind(candidate).fetch_optional(pool).await.map_err(|_|"continuation lookup unavailable")?;
    let Some((id, predecessor, previous_approval, expires, issued)) = row else {
        return Ok(None);
    };
    enabled(config)?;
    let file = std::env::var("AZUMS_ONEOFF_CONTINUATION_INTENT_APPROVAL_FILE")
        .map_err(|_| "fresh exact creation intent approval is required")?;
    let a: IntentApproval = document(Path::new(&file))?;
    if a.continuation_id != id
        || a.candidate_id != candidate
        || a.intent_sha256 != sha
        || a.registration_sha256 != registration_sha
        || !digest(&a.founder_approval_sha256)
        || a.founder_approval_sha256 == previous_approval
        || a.issued_epoch > now()
        || a.issued_epoch < issued as u64
        || a.expires_epoch <= now()
        || a.expires_epoch <= a.issued_epoch
        || a.expires_epoch - a.issued_epoch > 900
        || (!a.accepted_registration_finalization && a.expires_epoch > expires as u64)
    {
        return Err("fresh exact founder intent approval required; no arming");
    }
    if a.accepted_registration_finalization {
        finalization::validate(pool, config, &a, expires as u64).await?;
    }
    let reused:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM turnkey_original_case_dispositions WHERE attempt_id=$1 AND founder_approval_sha256=$2)").bind(predecessor).bind(&a.founder_approval_sha256).fetch_one(pool).await.map_err(|_|"original review binding unavailable")?;
    if reused {
        return Err("original disposition review is not exact creation consent");
    }
    Ok(Some(PendingIntent { a, predecessor }))
}

#[cfg(test)]
mod tests;

mod finalization;
mod preparation_replacement;
pub(super) async fn replace_preparation(
    pool: &PgPool,
    config: &Config,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    preparation_replacement::authorize(pool, config, path).await
}

mod request_window;
pub(super) async fn review_original(
    pool: &PgPool,
    config: &Config,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    request_window::authorize(pool, config, path).await
}

mod registration_reopen;
pub(super) async fn reopen_registration(
    pool: &PgPool,
    config: &Config,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    registration_reopen::authorize(pool, config, path).await
}
