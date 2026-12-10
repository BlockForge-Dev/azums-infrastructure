-- An exact original request may be reconciled without a rejection activity
-- only with an audited timestamp bound and complete current provider coverage.
-- This is NOT a generic absence-only retry and never edits the old guard.
CREATE FUNCTION turnkey_checked_provider_http_epoch(raw text) RETURNS bigint
 LANGUAGE plpgsql SET TimeZone='UTC' AS $$
DECLARE stamp timestamptz;
BEGIN
 IF raw IS NULL OR raw !~ '^(Mon|Tue|Wed|Thu|Fri|Sat|Sun), [0-9]{2} (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) 20[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2} GMT$'
 THEN RETURN NULL; END IF;
 stamp:=to_timestamp(raw,'Dy, DD Mon YYYY HH24:MI:SS "GMT"');
 IF to_char(stamp,'Dy, DD Mon YYYY HH24:MI:SS "GMT"')<>raw THEN RETURN NULL; END IF;
 RETURN floor(extract(epoch FROM stamp))::bigint;
EXCEPTION WHEN datetime_field_overflow OR invalid_datetime_format OR numeric_value_out_of_range THEN RETURN NULL;
END $$;

CREATE TABLE turnkey_original_case_dispositions (
 id uuid PRIMARY KEY,
 attempt_id uuid NOT NULL UNIQUE REFERENCES turnkey_oneoff_creations(id)
   CHECK(attempt_id='f1577464-b68b-43c1-abc2-da162d1b7f17'),
 organization_id uuid NOT NULL UNIQUE REFERENCES organizations(id)
   CHECK(organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'),
 owner_id uuid NOT NULL REFERENCES iam_users(id)
   CHECK(owner_id='163af4f1-ed18-4aad-ba8f-a791e2464c2e'),
 provider_parent uuid NOT NULL CHECK(provider_parent='60d45888-5f74-48f4-bfcf-104c6ff09050'),
 disposition text NOT NULL CHECK(disposition='bounded_original_request_not_accepted'),
 original_intent_sha256 text NOT NULL
   CHECK(original_intent_sha256='72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7'),
 dispatcher_audit_document text NOT NULL,
 dispatcher_audit_sha256 text NOT NULL
   CHECK(dispatcher_audit_sha256='319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf'
     AND dispatcher_audit_sha256=encode(sha256(convert_to(dispatcher_audit_document,'UTF8')),'hex')),
 founder_approval_sha256 text NOT NULL CHECK(founder_approval_sha256 ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 acknowledges_provider_and_dispatcher_contract boolean NOT NULL CHECK(acknowledges_provider_and_dispatcher_contract),
 evidence_document text NOT NULL,
 evidence_sha256 text NOT NULL CHECK(evidence_sha256=encode(sha256(convert_to(evidence_document,'UTF8')),'hex')),
 issued_epoch bigint NOT NULL CHECK(issued_epoch>0), expires_epoch bigint NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900)
);
REVOKE ALL ON turnkey_original_case_dispositions FROM PUBLIC;
CREATE TRIGGER turnkey_original_disposition_retained BEFORE UPDATE OR DELETE ON turnkey_original_case_dispositions
 FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();

CREATE FUNCTION turnkey_closed_original_snapshot_matches(g turnkey_oneoff_creations,p jsonb)
 RETURNS boolean LANGUAGE plpgsql AS $$
DECLARE observed bigint; provider_epoch bigint; bound_ms bigint;
BEGIN
 observed:=(p->>'observed_epoch')::bigint;
 provider_epoch:=turnkey_checked_provider_http_epoch(p->>'provider_date_header');
 bound_ms:=floor(extract(epoch FROM g.expires_at)*1000)::bigint;
 RETURN COALESCE(
  g.id='f1577464-b68b-43c1-abc2-da162d1b7f17'
  AND g.organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
  AND g.owner_id='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
  AND g.provider_parent='60d45888-5f74-48f4-bfcf-104c6ff09050'
  AND g.provider_root='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
  AND g.state='unknown' AND g.dispatch_attempts=1 AND g.closed_at IS NOT NULL
  AND g.provider_activity IS NULL AND g.provider_child IS NULL
  AND g.intent_sha256='72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7'
  AND g.intent_sha256=encode(sha256(convert_to(g.intent_document,'UTF8')),'hex')
  AND p->>'predecessor_id'=g.id::text AND p->>'provider_parent'=g.provider_parent::text
  AND p->>'original_intent_sha256'=g.intent_sha256
  AND p->'complete_activity_inventory'='true'::jsonb
  AND p->'complete_child_inventory'='true'::jsonb
  AND p->'credential_lookup_empty'='true'::jsonb
  AND p->'all_activity_states_checked'='true'::jsonb
  AND p->'includes_parent_inception_activity'='true'::jsonb
  AND p->'matching_creation_count'='0'::jsonb
  AND p->'original_dispatch_not_reserved'='false'::jsonb
  AND p->'activity_id'='null'::jsonb
  AND p->>'activity_status'='no_accepted_original_activity'
  AND p->'activity_has_no_result'='true'::jsonb
  AND p->>'before_sha256'=g.before_sha256 AND p->>'after_sha256'=g.before_sha256
  AND p->>'dispatcher_audit_sha256'='319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf'
  AND (p->>'request_timestamp_upper_bound_ms')::bigint=bound_ms
  AND observed BETWEEN floor(extract(epoch FROM clock_timestamp()))-60 AND floor(extract(epoch FROM clock_timestamp()))
  AND provider_epoch IS NOT NULL
  AND (p->>'provider_clock_epoch')::bigint=provider_epoch
  AND abs(provider_epoch-floor(extract(epoch FROM clock_timestamp())))<=300
  AND provider_epoch*1000>bound_ms+3900000
  AND extract(epoch FROM clock_timestamp())*1000>bound_ms+3900000
  AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=g.organization_id)
  AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=g.organization_id),false);
EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN RETURN false;
END $$;

CREATE FUNCTION guard_turnkey_original_disposition() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE g turnkey_oneoff_creations; a jsonb;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=NEW.attempt_id FOR UPDATE;
 a:=NEW.dispatcher_audit_document::jsonb;
 IF g.organization_id<>NEW.organization_id OR g.owner_id<>NEW.owner_id
  OR g.provider_parent<>NEW.provider_parent OR g.intent_sha256<>NEW.original_intent_sha256
  OR a->>'attempt_id'<>g.id::text OR a->>'intent_sha256'<>g.intent_sha256
  OR (a->>'request_timestamp_upper_bound_ms')::bigint<>floor(extract(epoch FROM g.expires_at)*1000)::bigint
  OR NEW.issued_epoch>floor(extract(epoch FROM clock_timestamp()))
  OR NEW.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))
  OR NEW.evidence_document::jsonb->>'original_case_disposition_id' IS DISTINCT FROM NEW.id::text
  OR NEW.evidence_document::jsonb->>'disposition_approval_sha256' IS DISTINCT FROM NEW.founder_approval_sha256
  OR EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE organization_id=g.organization_id AND id<>g.id)
  OR NOT EXISTS(SELECT 1 FROM organizations o JOIN iam_memberships m ON m.organization_id=o.id
     JOIN iam_users u ON u.id=m.user_id WHERE o.id=NEW.organization_id AND o.status='active'
     AND m.user_id=NEW.owner_id AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL)
  OR NOT turnkey_closed_original_snapshot_matches(g,NEW.evidence_document::jsonb)
 THEN RAISE EXCEPTION 'exact reviewed dispatcher bound, owner decision and current complete provider evidence required'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_original_disposition_bound BEFORE INSERT ON turnkey_original_case_dispositions
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_original_disposition();

CREATE FUNCTION turnkey_reviewed_original_matches(g turnkey_oneoff_creations,p jsonb,activity_id uuid)
 RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT activity_id IS NULL AND turnkey_closed_original_snapshot_matches(g,p)
  AND EXISTS(SELECT 1 FROM turnkey_original_case_dispositions r
    WHERE r.attempt_id=g.id AND r.organization_id=g.organization_id AND r.owner_id=g.owner_id
     AND r.provider_parent=g.provider_parent AND r.original_intent_sha256=g.intent_sha256
     AND r.id::text=p->>'original_case_disposition_id'
     AND r.founder_approval_sha256=p->>'disposition_approval_sha256'
     AND r.dispatcher_audit_sha256=p->>'dispatcher_audit_sha256');
$$;

ALTER TABLE turnkey_continuation_approvals DROP CONSTRAINT turnkey_continuation_approvals_proof_kind_check;
ALTER TABLE turnkey_continuation_approvals ADD CONSTRAINT turnkey_continuation_approvals_proof_kind_check
 CHECK(proof_kind IN ('expired_without_reservation','provider_rejected_before_execution','bounded_original_request_not_accepted'));

CREATE FUNCTION guard_separate_original_review_consent() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_TABLE_NAME='turnkey_continuation_approvals' THEN
  IF NEW.proof_kind='bounded_original_request_not_accepted' AND EXISTS(
    SELECT 1 FROM turnkey_original_case_dispositions WHERE attempt_id=NEW.predecessor_id
     AND founder_approval_sha256=NEW.founder_approval_sha256)
  THEN RAISE EXCEPTION 'original disposition review is not continuation consent'; END IF;
 ELSE
  IF EXISTS(SELECT 1 FROM turnkey_continuation_approvals a JOIN turnkey_original_case_dispositions r ON r.attempt_id=a.predecessor_id
    WHERE a.id=NEW.continuation_id AND r.founder_approval_sha256=NEW.founder_approval_sha256)
  THEN RAISE EXCEPTION 'original disposition review is not exact creation intent consent'; END IF;
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_continuation_separate_disposition_consent BEFORE INSERT ON turnkey_continuation_approvals
 FOR EACH ROW EXECUTE FUNCTION guard_separate_original_review_consent();
CREATE TRIGGER turnkey_intent_separate_disposition_consent BEFORE INSERT ON turnkey_continuation_intents
 FOR EACH ROW EXECUTE FUNCTION guard_separate_original_review_consent();

-- Preserve both previous proof cases, adding only the reviewed bounded case.
CREATE OR REPLACE FUNCTION turnkey_continuation_proof_matches(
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
 IF kind='bounded_original_request_not_accepted' THEN
  RETURN turnkey_reviewed_original_matches(g,p,activity_id);
 ELSIF kind='expired_without_reservation' THEN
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
