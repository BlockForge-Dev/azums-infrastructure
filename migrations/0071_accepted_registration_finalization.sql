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


CREATE OR REPLACE FUNCTION guard_turnkey_continuation_intent() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a turnkey_continuation_approvals; g turnkey_oneoff_creations;
BEGIN
 SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE id=NEW.continuation_id;
 PERFORM 1 FROM organizations WHERE id=a.organization_id FOR UPDATE;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=a.predecessor_id;
 IF a.candidate_id<>NEW.candidate_id OR (NOT NEW.accepted_registration_finalization AND NEW.expires_epoch>a.expires_epoch)
    OR NEW.founder_approval_sha256=a.founder_approval_sha256 OR NEW.issued_epoch<a.issued_epoch
    OR NEW.issued_epoch>floor(extract(epoch FROM clock_timestamp()))
    OR NEW.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))
    OR EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE id=a.candidate_id)
    OR NOT turnkey_continuation_proof_matches(g,NEW.evidence_document::jsonb,a.proof_kind,a.provider_activity)
    OR NOT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.organization_id=a.organization_id
       AND e.manual_attempt_id=a.candidate_id AND e.created_by=a.owner_id
       AND e.manual_parent=a.provider_parent AND e.manual_scope_sha256=a.manual_scope_sha256
       AND e.dispatch_attempts=0 AND e.attestation_sha256=NEW.registration_sha256
       AND ((NOT NEW.accepted_registration_finalization AND e.state='awaiting_manual_approval' AND e.expires_at>clock_timestamp())
         OR (NEW.accepted_registration_finalization AND e.state IN ('awaiting_manual_approval','expired')
           AND e.expires_at<=to_timestamp(NEW.issued_epoch) AND e.provider_suborganization IS NULL
           AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL AND e.provider_activity IS NULL
           AND turnkey_finalization_intent_matches(e,NEW))))
 THEN RAISE EXCEPTION 'fresh exact customer intent approval and reconciliation required'; END IF;
 RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION guard_turnkey_oneoff_insertion() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE previous_count bigint; a turnkey_continuation_approvals; i turnkey_continuation_intents; predecessor turnkey_oneoff_creations;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT count(*) INTO previous_count FROM turnkey_oneoff_creations WHERE organization_id=NEW.organization_id;
 IF previous_count=0 THEN RETURN NEW; END IF;
 IF previous_count<>1 THEN RAISE EXCEPTION 'one reviewed continuation only'; END IF;
 SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE candidate_id=NEW.id AND organization_id=NEW.organization_id;
 SELECT * INTO STRICT i FROM turnkey_continuation_intents WHERE candidate_id=NEW.id AND continuation_id=a.id;
 SELECT * INTO STRICT predecessor FROM turnkey_oneoff_creations WHERE id=a.predecessor_id;
 IF NEW.owner_id<>a.owner_id OR NEW.provider_parent<>a.provider_parent
    OR NEW.intent_sha256<>i.intent_sha256 OR NEW.before_sha256<>predecessor.before_sha256
    OR NEW.intent_sha256<>encode(sha256(convert_to(NEW.intent_document,'UTF8')),'hex')
    OR NEW.provider_root IS DISTINCT FROM predecessor.provider_root
    OR NEW.state<>'prepared' OR NEW.dispatch_attempts<>0 OR NEW.closed_at IS NOT NULL
    OR NEW.armed_at<to_timestamp(i.issued_epoch)
    OR NEW.expires_at<=clock_timestamp()
    OR NEW.expires_at>LEAST(to_timestamp(CASE WHEN i.accepted_registration_finalization THEN i.expires_epoch ELSE a.expires_epoch END),to_timestamp(i.expires_epoch),NEW.armed_at+interval '15 minutes')
    OR NOT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.manual_attempt_id=NEW.id
      AND e.organization_id=NEW.organization_id AND e.created_by=NEW.owner_id
      AND e.manual_parent=NEW.provider_parent AND e.attestation_sha256=i.registration_sha256
      AND e.manual_scope_sha256=a.manual_scope_sha256 AND e.dispatch_attempts=0
      AND ((NOT i.accepted_registration_finalization AND e.state='awaiting_manual_approval' AND e.expires_at>=NEW.expires_at)
        OR (i.accepted_registration_finalization AND e.state IN ('awaiting_manual_approval','expired')
          AND e.provider_suborganization IS NULL AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL
          AND e.provider_activity IS NULL AND turnkey_finalization_intent_matches(e,i))))
    OR NOT turnkey_continuation_proof_matches(predecessor,i.evidence_document::jsonb,a.proof_kind,a.provider_activity)
 THEN RAISE EXCEPTION 'only the exact unconsumed customer continuation may be armed'; END IF;
 RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION turnkey_continuation_dispatch_allowed(candidate uuid)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT turnkey_preparation_candidate_usable(candidate) AND
 (turnkey_continuation_dispatch_allowed_before_replacement(candidate) OR EXISTS(
  SELECT 1 FROM turnkey_continuation_intents i JOIN turnkey_oneoff_creations g ON g.id=i.candidate_id
  JOIN native_wallet_enrollments e ON e.manual_attempt_id=g.id AND e.organization_id=g.organization_id AND e.created_by=g.owner_id
  WHERE i.candidate_id=candidate AND i.intent_sha256=g.intent_sha256 AND e.manual_parent=g.provider_parent
   AND turnkey_finalization_registration_ready(e) AND turnkey_finalization_intent_matches(e,i)
   AND g.armed_at>=to_timestamp(i.issued_epoch) AND g.expires_at<=to_timestamp(i.expires_epoch)
   AND g.expires_at>clock_timestamp()
   AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions r WHERE r.organization_id=g.organization_id)
   AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts w WHERE w.organization_id=g.organization_id)));
$$;

CREATE OR REPLACE FUNCTION turnkey_oneoff_resolution_binding() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM 1 FROM turnkey_oneoff_creations WHERE id=NEW.attempt_id FOR UPDATE;
 IF NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations g JOIN native_wallet_enrollments e
   ON e.manual_attempt_id=g.id AND e.organization_id=g.organization_id AND e.created_by=g.owner_id AND e.manual_parent=g.provider_parent
   WHERE g.id=NEW.attempt_id AND g.organization_id=NEW.organization_id AND g.dispatch_attempts=1
    AND g.state IN ('reserved','unknown') AND e.id=NEW.enrollment_id
    AND (e.state='awaiting_manual_approval' OR (e.state='expired' AND EXISTS(
      SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=g.id AND i.intent_sha256=g.intent_sha256
       AND turnkey_finalization_intent_matches(e,i) AND g.armed_at>=to_timestamp(i.issued_epoch)
       AND g.expires_at<=to_timestamp(i.expires_epoch) AND g.reserved_at>=g.armed_at AND g.reserved_at<g.expires_at))))
 THEN RAISE EXCEPTION 'resolution must bind the original consumed customer handoff'; END IF;
 RETURN NEW;
END; $$;

CREATE OR REPLACE FUNCTION native_enrollment_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native enrollment history is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','approval_id','dispatch_attempts','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','approval_id','dispatch_attempts','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original native enrollment context is immutable'; END IF;
 FOREACH k IN ARRAY ARRAY['credential_id','attestation_sha256','attestation_cipher','approval_id','provider_suborganization','provider_wallet','provider_customer_root','provider_activity'] LOOP
  IF to_jsonb(OLD)->k <> 'null'::jsonb AND (to_jsonb(NEW)->k) IS DISTINCT FROM (to_jsonb(OLD)->k)
  THEN RAISE EXCEPTION 'native provider or customer identity cannot be replaced'; END IF;
 END LOOP;
 IF NEW.manual_attempt_id IS NOT NULL AND (NEW.dispatch_attempts<>0 OR NEW.approval_id IS NOT NULL OR NEW.state IN ('dispatching','unknown_outcome'))
 THEN RAISE EXCEPTION 'manual handoff cannot use application provisioning'; END IF;
 IF NEW.manual_attempt_id IS NULL AND NEW.state='awaiting_manual_approval'
 THEN RAISE EXCEPTION 'manual handoff requires an immutable original attempt'; END IF;
 IF NEW.dispatch_attempts<OLD.dispatch_attempts OR NEW.dispatch_attempts>OLD.dispatch_attempts+1
 THEN RAISE EXCEPTION 'native creation dispatch cannot be reset'; END IF;
 IF NOT (NEW.state=OLD.state OR
   OLD.state='awaiting_credential' AND NEW.state IN ('dispatching','awaiting_manual_approval','expired','cancelled_authorization') OR
   OLD.state='awaiting_manual_approval' AND NEW.state IN ('connected','quarantined','expired','cancelled_authorization') OR
   OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','connected','quarantined') OR
   OLD.state='unknown_outcome' AND NEW.state IN ('connected','quarantined') OR
   OLD.state='connected' AND NEW.state='quarantined' OR
   OLD.state='expired' AND NEW.state='connected' AND turnkey_finalization_resolution_ready(OLD))
 THEN RAISE EXCEPTION 'native enrollment transition forbidden'; END IF;
 IF NEW.manual_attempt_id IS NOT NULL AND NEW.state='connected' AND NOT EXISTS(
   SELECT 1 FROM turnkey_oneoff_resolutions r WHERE r.attempt_id=NEW.manual_attempt_id
    AND r.organization_id=NEW.organization_id AND r.enrollment_id=NEW.id
    AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet
    AND r.provider_activity=NEW.provider_activity)
 THEN RAISE EXCEPTION 'verified original manual resolution required'; END IF;
 IF OLD.dispatch_attempts=1 AND NEW.dispatch_attempts<>1 THEN RAISE EXCEPTION 'native creation is never retried'; END IF;
 RETURN NEW;
END; $$;
