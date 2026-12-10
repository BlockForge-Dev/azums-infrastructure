-- A reviewed continuation is a new attempt, never an edit/reset of an old one.
-- No provider policy, key, submit endpoint, signing or funds authority is added.
CREATE TABLE turnkey_continuation_approvals (
 id uuid PRIMARY KEY,
 predecessor_id uuid NOT NULL UNIQUE REFERENCES turnkey_oneoff_creations(id),
 candidate_id uuid NOT NULL UNIQUE CHECK(candidate_id<>predecessor_id),
 organization_id uuid NOT NULL UNIQUE REFERENCES organizations(id)
   CHECK(organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'),
 owner_id uuid NOT NULL REFERENCES iam_users(id)
   CHECK(owner_id='163af4f1-ed18-4aad-ba8f-a791e2464c2e'),
 provider_parent uuid NOT NULL CHECK(provider_parent='60d45888-5f74-48f4-bfcf-104c6ff09050'),
 original_intent_sha256 text NOT NULL CHECK(original_intent_sha256 ~ '^[a-f0-9]{64}$'),
 manual_scope_sha256 text NOT NULL CHECK(manual_scope_sha256 ~ '^[a-f0-9]{64}$'),
 founder_approval_sha256 text NOT NULL CHECK(founder_approval_sha256 ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 proof_kind text NOT NULL CHECK(proof_kind IN ('expired_without_reservation','provider_rejected_before_execution')),
 provider_activity uuid,
 evidence_document text NOT NULL,
 evidence_sha256 text NOT NULL CHECK(evidence_sha256=encode(sha256(convert_to(evidence_document,'UTF8')),'hex')),
 issued_epoch bigint NOT NULL CHECK(issued_epoch>0),
 expires_epoch bigint NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900),
 CHECK((proof_kind='provider_rejected_before_execution')=(provider_activity IS NOT NULL))
);
CREATE TABLE turnkey_continuation_intents (
 candidate_id uuid PRIMARY KEY REFERENCES turnkey_continuation_approvals(candidate_id),
 continuation_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(id),
 intent_sha256 text NOT NULL CHECK(intent_sha256 ~ '^[a-f0-9]{64}$'),
 registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[a-f0-9]{64}$'),
 founder_approval_sha256 text NOT NULL CHECK(founder_approval_sha256 ~ '^[a-f0-9]{64}$'),
 evidence_document text NOT NULL,
 evidence_sha256 text NOT NULL CHECK(evidence_sha256=encode(sha256(convert_to(evidence_document,'UTF8')),'hex')),
 issued_epoch bigint NOT NULL CHECK(issued_epoch>0), expires_epoch bigint NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900)
);
REVOKE ALL ON turnkey_continuation_approvals,turnkey_continuation_intents FROM PUBLIC;
CREATE TRIGGER turnkey_continuation_approval_retained BEFORE UPDATE OR DELETE ON turnkey_continuation_approvals
 FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();
CREATE TRIGGER turnkey_continuation_intent_retained BEFORE UPDATE OR DELETE ON turnkey_continuation_intents
 FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();

-- Absence alone never resolves a reserved/unknown request. In that case a
-- matching, terminal REJECTED activity (not FAILED/PENDING) is also mandatory.
-- Rust obtains authenticated provider evidence; this metadata guard binds it
-- to its original record. Database owner/superuser compromise is out of scope.
CREATE FUNCTION turnkey_continuation_proof_matches(
 g turnkey_oneoff_creations, p jsonb, kind text, activity_id uuid
) RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE observed bigint;
BEGIN
 observed := (p->>'observed_epoch')::bigint;
 IF g.closed_at IS NULL OR g.state NOT IN ('expired','unknown','failed')
    OR clock_timestamp()<g.expires_at
    OR p->>'predecessor_id' IS DISTINCT FROM g.id::text
    OR p->>'provider_parent' IS DISTINCT FROM g.provider_parent::text
    OR p->>'original_intent_sha256' IS DISTINCT FROM g.intent_sha256
    OR p->'complete_activity_inventory' IS DISTINCT FROM 'true'::jsonb
    OR p->'complete_child_inventory' IS DISTINCT FROM 'true'::jsonb
    OR p->'credential_lookup_empty' IS DISTINCT FROM 'true'::jsonb
    OR p->>'before_sha256' IS DISTINCT FROM g.before_sha256
    OR p->>'after_sha256' IS DISTINCT FROM g.before_sha256
    OR observed IS NULL OR observed>floor(extract(epoch FROM clock_timestamp()))
    OR observed<floor(extract(epoch FROM clock_timestamp()))-60
    OR g.provider_child IS NOT NULL
    OR EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=g.organization_id)
    OR EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=g.organization_id)
 THEN RETURN false; END IF;
 IF kind='expired_without_reservation' THEN
  RETURN COALESCE(g.state='expired' AND g.dispatch_attempts=0 AND activity_id IS NULL
    AND g.provider_activity IS NULL
    AND p->'matching_creation_count'='0'::jsonb
    AND p->'original_dispatch_not_reserved'='true'::jsonb
    AND p->'activity_id'='null'::jsonb AND p->>'activity_status'='not_submitted'
    AND p->'activity_has_no_result'='true'::jsonb,false);
 ELSIF kind='provider_rejected_before_execution' THEN
  RETURN COALESCE(g.dispatch_attempts=1 AND activity_id IS NOT NULL
    AND (g.provider_activity IS NULL OR g.provider_activity=activity_id)
    AND p->'matching_creation_count'='1'::jsonb
    AND p->'original_dispatch_not_reserved'='false'::jsonb
    AND p->>'activity_id'=activity_id::text
    AND p->>'activity_status'='ACTIVITY_STATUS_REJECTED'
    AND p->'activity_exact_intent_and_window'='true'::jsonb
    AND p->'activity_has_no_result'='true'::jsonb,false);
 END IF;
 RETURN false;
EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN RETURN false;
END $$;

CREATE FUNCTION guard_turnkey_continuation_approval() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE g turnkey_oneoff_creations;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=NEW.predecessor_id FOR UPDATE;
 IF g.organization_id<>NEW.organization_id OR g.owner_id<>NEW.owner_id
    OR g.provider_parent<>NEW.provider_parent OR g.intent_sha256<>NEW.original_intent_sha256
    OR g.provider_root IS NULL
    OR NEW.issued_epoch>floor(extract(epoch FROM clock_timestamp()))
    OR NEW.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))
    OR EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE organization_id=g.organization_id AND id<>g.id)
    OR EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE manual_attempt_id=NEW.candidate_id)
    OR NOT EXISTS(SELECT 1 FROM organizations o JOIN iam_memberships m ON m.organization_id=o.id
       JOIN iam_users u ON u.id=m.user_id WHERE o.id=NEW.organization_id AND o.status='active'
       AND m.user_id=NEW.owner_id AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL)
    OR NOT turnkey_continuation_proof_matches(g,NEW.evidence_document::jsonb,NEW.proof_kind,NEW.provider_activity)
 THEN RAISE EXCEPTION 'fresh conclusive original reconciliation and exact reviewed continuation required'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_continuation_approval_bound BEFORE INSERT ON turnkey_continuation_approvals
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_continuation_approval();

CREATE FUNCTION guard_turnkey_continuation_intent() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a turnkey_continuation_approvals; g turnkey_oneoff_creations;
BEGIN
 SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE id=NEW.continuation_id;
 PERFORM 1 FROM organizations WHERE id=a.organization_id FOR UPDATE;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=a.predecessor_id;
 IF a.candidate_id<>NEW.candidate_id OR NEW.expires_epoch>a.expires_epoch
    OR NEW.founder_approval_sha256=a.founder_approval_sha256 OR NEW.issued_epoch<a.issued_epoch
    OR NEW.issued_epoch>floor(extract(epoch FROM clock_timestamp()))
    OR NEW.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))
    OR EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE id=a.candidate_id)
    OR NOT turnkey_continuation_proof_matches(g,NEW.evidence_document::jsonb,a.proof_kind,a.provider_activity)
    OR NOT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.organization_id=a.organization_id
       AND e.manual_attempt_id=a.candidate_id AND e.created_by=a.owner_id
       AND e.manual_parent=a.provider_parent AND e.manual_scope_sha256=a.manual_scope_sha256
       AND e.state='awaiting_manual_approval' AND e.dispatch_attempts=0
       AND e.attestation_sha256=NEW.registration_sha256 AND e.expires_at>clock_timestamp())
 THEN RAISE EXCEPTION 'fresh exact customer intent approval and reconciliation required'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_continuation_intent_bound BEFORE INSERT ON turnkey_continuation_intents
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_continuation_intent();

CREATE FUNCTION turnkey_continuation_enrollment_allowed(
 continuation uuid,candidate uuid,org uuid,target_owner uuid,parent uuid,scope_sha text
) RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT EXISTS(SELECT 1 FROM turnkey_continuation_approvals a
   JOIN turnkey_oneoff_creations g ON g.id=a.predecessor_id
   WHERE a.id=continuation AND a.candidate_id=candidate AND a.organization_id=org
    AND a.owner_id=target_owner AND a.provider_parent=parent AND a.manual_scope_sha256=scope_sha
    AND a.issued_epoch<=floor(extract(epoch FROM clock_timestamp()))
    AND a.expires_epoch>floor(extract(epoch FROM clock_timestamp()))
    AND g.closed_at IS NOT NULL AND g.state IN ('expired','unknown','failed')
    AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations x WHERE x.organization_id=org AND x.id<>g.id)
    AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=org)
    AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=org));
$$;

CREATE FUNCTION turnkey_continuation_dispatch_allowed(candidate uuid) RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM turnkey_continuation_approvals WHERE candidate_id=candidate)
 THEN true ELSE EXISTS(
  SELECT 1 FROM turnkey_continuation_approvals a
  JOIN turnkey_continuation_intents i ON i.continuation_id=a.id AND i.candidate_id=a.candidate_id
  JOIN turnkey_oneoff_creations g ON g.id=a.candidate_id
  WHERE a.candidate_id=candidate AND i.intent_sha256=g.intent_sha256
   AND g.organization_id=a.organization_id AND g.owner_id=a.owner_id AND g.provider_parent=a.provider_parent
   AND a.expires_epoch>floor(extract(epoch FROM clock_timestamp()))
   AND i.expires_epoch>floor(extract(epoch FROM clock_timestamp()))
   AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=a.organization_id)
   AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=a.organization_id)
 ) END;
$$;

-- Replace forever-unique workspace attempt storage with serialized admission.
-- The trigger still forbids an unapproved second attempt, including closed ones.
ALTER TABLE turnkey_oneoff_creations DROP CONSTRAINT turnkey_oneoff_creations_organization_id_key;
CREATE UNIQUE INDEX turnkey_oneoff_one_active ON turnkey_oneoff_creations(organization_id)
 WHERE state IN ('prepared','reserved');
CREATE UNIQUE INDEX turnkey_oneoff_one_accepted_resolution ON turnkey_oneoff_resolutions(organization_id);
CREATE FUNCTION guard_turnkey_oneoff_insertion() RETURNS trigger LANGUAGE plpgsql AS $$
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
    OR NEW.expires_at>LEAST(to_timestamp(a.expires_epoch),to_timestamp(i.expires_epoch),NEW.armed_at+interval '15 minutes')
    OR NOT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.manual_attempt_id=NEW.id
      AND e.organization_id=NEW.organization_id AND e.created_by=NEW.owner_id
      AND e.manual_parent=NEW.provider_parent AND e.attestation_sha256=i.registration_sha256
      AND e.manual_scope_sha256=a.manual_scope_sha256 AND e.state='awaiting_manual_approval'
      AND e.dispatch_attempts=0 AND e.expires_at>=NEW.expires_at)
    OR NOT turnkey_continuation_proof_matches(predecessor,i.evidence_document::jsonb,a.proof_kind,a.provider_activity)
 THEN RAISE EXCEPTION 'only the exact unconsumed customer continuation may be armed'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_oneoff_insertion_bound BEFORE INSERT ON turnkey_oneoff_creations
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_oneoff_insertion();
