//! A fresh creation window for one already accepted, undispatched registration.
//! No provider request, signing method, credential replacement or audit export.
use super::*;

pub(super) const CANDIDATE: &str = "314db30e-3943-47f9-9409-8db7f479451b";
pub(super) const ENROLLMENT: &str = "9742feda-e642-423e-b492-e6fbecb075f3";
pub(super) const CONTINUATION: &str = "e49d57b6-a3e0-4fba-b438-fbbdabf17b81";
pub(super) const INTENT: &str = "98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d";

fn exact(a: &IntentApproval, original_expiry: u64, epoch: u64) -> bool {
    a.accepted_registration_finalization
        && a.candidate_id.to_string() == CANDIDATE
        && a.continuation_id.to_string() == CONTINUATION
        && a.intent_sha256 == INTENT
        && original_expiry <= epoch
        && a.issued_epoch >= original_expiry
        && a.issued_epoch <= epoch
        && a.expires_epoch > epoch
        && a.expires_epoch > a.issued_epoch
        && a.expires_epoch - a.issued_epoch <= 900
}

pub(super) async fn validate(
    pool: &PgPool,
    config: &Config,
    a: &IntentApproval,
    original_expiry: u64,
) -> std::result::Result<(), &'static str> {
    if config.environment != "staging"
        || std::env::var("AZUMS_ACCEPTED_PASSKEY_FINALIZATION_ENABLED").as_deref() != Ok("true")
        || !exact(a, original_expiry, now())
    {
        return Err("fresh separately scoped accepted-registration authorization required");
    }
    // Only an aggregate predicate leaves PostgreSQL. Audit and credential rows
    // remain on the server. The SQL trigger repeats these checks under lock.
    let valid: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.id=$1 AND e.manual_attempt_id=$2 AND e.attestation_sha256=$3 AND e.state IN ('awaiting_manual_approval','expired') AND e.provider_suborganization IS NULL AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL AND e.provider_activity IS NULL AND e.expires_at<=to_timestamp($4::bigint) AND turnkey_accepted_registration(e) AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations g WHERE g.id=e.manual_attempt_id) AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions r WHERE r.organization_id=e.organization_id) AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts w WHERE w.organization_id=e.organization_id))")
        .bind(Uuid::parse_str(ENROLLMENT).map_err(|_| "fixed registration invalid")?)
        .bind(a.candidate_id).bind(&a.registration_sha256).bind(a.issued_epoch as i64)
        .fetch_one(pool).await.map_err(|_| "accepted registration verification unavailable")?;
    if !valid {
        return Err("original timely accepted registration or undispatched state unavailable");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> IntentApproval {
        serde_json::from_value(json!({"continuation_id":CONTINUATION,"candidate_id":CANDIDATE,
            "intent_sha256":INTENT,"registration_sha256":"a".repeat(64),"founder_approval_sha256":"b".repeat(64),
            "issued_epoch":1000,"expires_epoch":1900,"accepted_registration_finalization":true}))
            .unwrap_or_else(|_| panic!("isolated finalization request"))
    }

    #[test]
    fn separate_window_is_exact_and_bounded_without_rewriting_old_expiry() {
        assert!(exact(&request(), 999, 1000));
        assert!(!exact(&request(), 1001, 1000));
        assert!(!exact(&request(), 999, 1900));
    }

    #[test]
    fn changed_target_unreviewed_kind_and_extended_window_are_rejected() {
        let mut a = request();
        a.candidate_id = Uuid::new_v4();
        assert!(!exact(&a, 999, 1000));
        a = request();
        a.accepted_registration_finalization = false;
        assert!(!exact(&a, 999, 1000));
        a = request();
        a.expires_epoch = 1901;
        assert!(!exact(&a, 999, 1000));
        a = request();
        a.intent_sha256 = "c".repeat(64);
        assert!(!exact(&a, 999, 1000));
    }

    #[test]
    fn legacy_exact_intent_never_opt_in_implicitly() {
        let a: IntentApproval = serde_json::from_value(json!({"continuation_id":CONTINUATION,"candidate_id":CANDIDATE,
            "intent_sha256":INTENT,"registration_sha256":"a".repeat(64),"founder_approval_sha256":"b".repeat(64),
            "issued_epoch":1000,"expires_epoch":1900})).unwrap_or_else(|_| panic!("legacy input"));
        assert!(!a.accepted_registration_finalization);
    }
}
