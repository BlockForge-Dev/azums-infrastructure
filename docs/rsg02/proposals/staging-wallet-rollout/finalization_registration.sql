-- A previously accepted registration is not a fresh, unapproved credential.
-- This helper validates identity and the original timely acceptance event only.
-- It does not authorize a provider request, reset a guard or extend an old date.
ALTER TABLE turnkey_continuation_intents ADD COLUMN accepted_registration_finalization boolean NOT NULL DEFAULT false;

CREATE FUNCTION turnkey_accepted_registration(e native_wallet_enrollments)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT e.id='9742feda-e642-423e-b492-e6fbecb075f3'
 AND e.organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
 AND e.created_by='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
 AND e.manual_attempt_id='314db30e-3943-47f9-9409-8db7f479451b'
 AND e.manual_parent='60d45888-5f74-48f4-bfcf-104c6ff09050'
 AND e.environment='staging' AND e.expected_origin='https://staging.getazums.com'
 AND e.credential_id IS NOT NULL AND e.attestation_sha256 IS NOT NULL AND e.attestation_cipher IS NOT NULL
 AND e.dispatch_attempts=0 AND e.approval_id IS NULL
 AND EXISTS(SELECT 1 FROM iam_audit a WHERE a.organization_id=e.organization_id
   AND a.actor_id=e.created_by AND a.object_id=e.id AND a.action='wallet.manual_passkey_ready'
   AND a.created_at>=e.created_at AND a.created_at<=e.expires_at);
$$;

CREATE FUNCTION turnkey_finalization_intent_matches(e native_wallet_enrollments,i turnkey_continuation_intents)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT i.accepted_registration_finalization
 AND i.candidate_id=e.manual_attempt_id
 AND i.continuation_id='e49d57b6-a3e0-4fba-b438-fbbdabf17b81'
 AND i.intent_sha256='98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'
 AND i.registration_sha256=e.attestation_sha256
 AND i.expires_epoch>i.issued_epoch AND i.expires_epoch-i.issued_epoch<=900
 AND turnkey_accepted_registration(e)
 AND EXISTS(SELECT 1 FROM turnkey_continuation_approvals a WHERE a.id=i.continuation_id
   AND a.candidate_id=i.candidate_id AND a.organization_id=e.organization_id AND a.owner_id=e.created_by
   AND a.provider_parent=e.manual_parent AND a.manual_scope_sha256=e.manual_scope_sha256
   AND i.issued_epoch>=a.expires_epoch AND i.issued_epoch>=floor(extract(epoch FROM e.expires_at))
   AND a.founder_approval_sha256<>i.founder_approval_sha256);
$$;

-- Server-side, non-sensitive authorization predicate; audit rows never leave SQL.
CREATE FUNCTION turnkey_finalization_registration_ready(e native_wallet_enrollments)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT e.state IN ('awaiting_manual_approval','expired') AND e.provider_suborganization IS NULL
 AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL AND e.provider_activity IS NULL
 AND EXISTS(SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=e.manual_attempt_id
   AND turnkey_finalization_intent_matches(e,i)
   AND i.issued_epoch<=floor(extract(epoch FROM clock_timestamp()))
   AND i.expires_epoch>floor(extract(epoch FROM clock_timestamp())));
$$;

-- Positive original provider evidence may be reconciled after the window ends.
-- This never permits another dispatch or replaces the original unknown record.
CREATE FUNCTION turnkey_finalization_resolution_ready(e native_wallet_enrollments)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT EXISTS(SELECT 1 FROM turnkey_continuation_intents i
   JOIN turnkey_oneoff_creations g ON g.id=i.candidate_id
   JOIN turnkey_oneoff_resolutions r ON r.attempt_id=g.id AND r.enrollment_id=e.id
   WHERE i.candidate_id=e.manual_attempt_id AND turnkey_finalization_intent_matches(e,i)
   AND g.dispatch_attempts=1 AND g.intent_sha256=i.intent_sha256
   AND g.organization_id=e.organization_id AND g.owner_id=e.created_by AND g.provider_parent=e.manual_parent
   AND g.armed_at>=to_timestamp(i.issued_epoch) AND g.expires_at<=to_timestamp(i.expires_epoch)
   AND g.reserved_at>=g.armed_at AND g.reserved_at<g.expires_at
   AND r.organization_id=e.organization_id);
$$;
