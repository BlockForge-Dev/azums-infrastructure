//! Private, case-bound expired unsigned registration restart; no provider submit method.
use super::*;

const PRIOR: &str = "966e19b6-b420-4176-8bb7-eec2c8409635";
const CANDIDATE: &str = "17ef648e-f797-4556-b96f-25e988862b78";
const ORIGINAL: &str = "f1577464-b68b-43c1-abc2-da162d1b7f17";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Closure {
    status: String,
    candidate_id: Uuid,
    scope_removed: bool,
    workers_paused: bool,
    provider_requests: u32,
    new_creation_authorized: bool,
    observed_epoch: u64,
    receipt_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Replacement {
    restart_id: Uuid,
    prior_approval_id: Uuid,
    approval: Approval,
    closure: Closure,
}

impl Replacement {
    fn validate(&self, epoch: u64) -> std::result::Result<(), &'static str> {
        self.approval.validate(epoch)?;
        let previous = [
            self.prior_approval_id,
            self.closure.candidate_id,
            self.approval.predecessor_id,
        ];
        if self.prior_approval_id.to_string() != PRIOR
            || self.approval.predecessor_id.to_string() != ORIGINAL
            || self.closure.candidate_id.to_string() != CANDIDATE
            || previous.contains(&self.approval.candidate_id)
            || previous.contains(&self.approval.id)
            || self.restart_id.is_nil()
            || [
                self.prior_approval_id,
                self.approval.id,
                self.approval.candidate_id,
                self.approval.predecessor_id,
                self.closure.candidate_id,
            ]
            .contains(&self.restart_id)
            || self.closure.status != "PASS_ENROLLMENT_SCOPE_REMOVED"
            || !self.closure.scope_removed
            || !self.closure.workers_paused
            || self.closure.provider_requests != 0
            || self.closure.new_creation_authorized
            || self.closure.observed_epoch > epoch
            || epoch.saturating_sub(self.closure.observed_epoch) > 60
            || !digest(&self.closure.receipt_sha256)
        {
            return Err("exact unused preparation and fresh reviewed closure required");
        }
        Ok(())
    }
}

pub(super) async fn authorize(
    pool: &PgPool,
    config: &Config,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    enabled(config)?;
    // A distinct gate prevents enabling this repair with the old operator flag.
    if std::env::var("AZUMS_UNSIGNED_REGISTRATION_REOPEN_ENABLED").as_deref() != Ok("true") {
        return Err("separately reviewed preparation replacement is not activated");
    }
    let request: Replacement = document(path)?;
    request.validate(now())?;
    let a = &request.approval;
    let unused: bool = db::query_scalar("SELECT coalesce((SELECT turnkey_unsigned_registration_expired(a,e) FROM turnkey_continuation_approvals a JOIN native_wallet_enrollments e ON e.id='c0337663-6346-4a2d-8739-2fe73091302d' WHERE a.id=$1),false) AND NOT EXISTS(SELECT 1 FROM turnkey_registration_reopens)")
        .bind(request.prior_approval_id).fetch_one(pool).await.map_err(|_|"preparation evidence unavailable")?;
    if !unused {
        return Err("prior preparation is used, unexpired or already replaced; no retry");
    }
    // Genuine fresh observation uses the existing bounded read-only Turnkey path.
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
        return Err("original disposition review is not replacement consent");
    }
    let proof = observe(pool, &provider, &g, disposition.as_ref()).await?;
    let encoded = serde_json::to_string(a).map_err(|_| "approval encoding unavailable")?;
    let scope = serde_json::to_string(&a.scope()).map_err(|_| "scope encoding unavailable")?;
    let closure =
        serde_json::to_string(&request.closure).map_err(|_| "closure encoding unavailable")?;
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "replacement transaction unavailable")?;
    db::query("SET LOCAL lock_timeout='2s'")
        .execute(&mut *tx)
        .await
        .map_err(|_| "bounded locking unavailable")?;
    db::query("SET LOCAL statement_timeout='5s'")
        .execute(&mut *tx)
        .await
        .map_err(|_| "bounded statement unavailable")?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(a.organization_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "replacement tenant lock unavailable")?;
    let old_sha: String = db::query_scalar("SELECT encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex') FROM turnkey_continuation_approvals a WHERE id=$1")
        .bind(request.prior_approval_id).fetch_one(&mut *tx).await.map_err(|_|"prior approval unavailable")?;
    let guard_sha: String = db::query_scalar("SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id=$1 FOR UPDATE")
        .bind(a.predecessor_id).fetch_one(&mut *tx).await.map_err(|_|"original retained guard unavailable")?;
    let enrollment_sha: String = db::query_scalar("SELECT encode(sha256(convert_to(to_jsonb(e)::text,'UTF8')),'hex') FROM native_wallet_enrollments e WHERE id='c0337663-6346-4a2d-8739-2fe73091302d'")
        .fetch_one(&mut *tx).await.map_err(|_|"original unsigned enrollment unavailable")?;
    db::query("INSERT INTO turnkey_registration_reopens(id,prior_approval_id,prior_candidate_id,prior_enrollment_id,organization_id,replacement_approval_id,replacement_candidate_id,founder_approval_sha256,prior_approval_sha256,prior_enrollment_sha256,original_guard_sha256,closure_document,closure_sha256) VALUES($1,$2,$3,'c0337663-6346-4a2d-8739-2fe73091302d',$4,$5,$6,$7,$8,$9,$10,$11,$12)")
        .bind(request.restart_id).bind(request.prior_approval_id).bind(request.closure.candidate_id)
        .bind(a.organization_id).bind(a.id).bind(a.candidate_id).bind(&a.founder_approval_sha256)
        .bind(old_sha).bind(enrollment_sha).bind(guard_sha).bind(&closure).bind(crypto::hash(&closure))
        .execute(&mut *tx).await.map_err(|_|"unused preparation abandonment rejected")?;
    db::query("INSERT INTO turnkey_continuation_approvals(id,predecessor_id,candidate_id,organization_id,owner_id,provider_parent,original_intent_sha256,manual_scope_sha256,founder_approval_sha256,request_sha256,proof_kind,provider_activity,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)")
        .bind(a.id).bind(a.predecessor_id).bind(a.candidate_id).bind(a.organization_id).bind(a.owner_id)
        .bind(a.provider_parent).bind(g.intent_sha).bind(crypto::hash(&scope)).bind(&a.founder_approval_sha256)
        .bind(crypto::hash(&encoded)).bind(proof.kind).bind(proof.activity).bind(&proof.document)
        .bind(crypto::hash(&proof.document)).bind(a.issued_epoch as i64).bind(a.expires_epoch as i64)
        .execute(&mut *tx).await.map_err(|_|"replacement approval rejected; preserve history")?;
    tx.commit()
        .await
        .map_err(|_| "replacement result uncertain; reconcile original IDs without retry")?;
    println!(
        "{}",
        json!({"status":"unsigned_registration_reopened_not_armed","prior_approval_id":request.prior_approval_id,"approval_id":a.id,"candidate_id":a.candidate_id,"creation_armed":false,"provider_request_submitted":false,"wallet_created":false})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn valid() -> Replacement {
        serde_json::from_value(json!({"restart_id":Uuid::from_u128(70),"prior_approval_id":PRIOR,
            "approval":{"id":Uuid::from_u128(71),"predecessor_id":ORIGINAL,"candidate_id":Uuid::from_u128(72),
            "organization_id":"ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8","owner_id":"163af4f1-ed18-4aad-ba8f-a791e2464c2e",
            "provider_parent":"60d45888-5f74-48f4-bfcf-104c6ff09050","issued_epoch":1000,"expires_epoch":1900,"founder_approval_sha256":"a".repeat(64)},
            "closure":{"status":"PASS_ENROLLMENT_SCOPE_REMOVED","candidate_id":CANDIDATE,"scope_removed":true,"workers_paused":true,
            "provider_requests":0,"new_creation_authorized":false,"observed_epoch":1000,"receipt_sha256":"b".repeat(64)}}))
            .unwrap_or_else(|_|panic!("fixture"))
    }
    #[test]
    fn exact_replacement_is_preparation_only() {
        assert!(valid().validate(1000).is_ok());
    }
    #[test]
    fn closure_must_be_fresh_and_nonfinancial() {
        let mut r = valid();
        r.closure.observed_epoch = 939;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.closure.observed_epoch = 1001;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.closure.new_creation_authorized = true;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.closure.provider_requests = 1;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.closure.scope_removed = false;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.closure.workers_paused = false;
        assert!(r.validate(1000).is_err());
    }
    #[test]
    fn wrong_case_or_reused_identifiers_are_rejected() {
        let mut r = valid();
        r.prior_approval_id = Uuid::new_v4();
        assert!(r.validate(1000).is_err());
        r = valid();
        r.approval.predecessor_id = Uuid::new_v4();
        assert!(r.validate(1000).is_err());
        r = valid();
        r.approval.candidate_id = r.closure.candidate_id;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.approval.candidate_id = r.prior_approval_id;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.approval.id = r.closure.candidate_id;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.restart_id = r.approval.id;
        assert!(r.validate(1000).is_err());
        r = valid();
        r.approval.expires_epoch = 1901;
        assert!(r.validate(1000).is_err());
    }
}
