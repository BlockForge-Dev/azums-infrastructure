-- Case-bound replacement for preparation which never admitted an enrollment.
-- Old approvals, unknown guard, proof documents and counters remain immutable.
CREATE TABLE turnkey_preparation_abandonments (
 id uuid PRIMARY KEY,
 prior_approval_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(id)
  CHECK(prior_approval_id='9b09c17c-2917-4a42-9f94-0e66b80e374a'),
 prior_candidate_id uuid NOT NULL UNIQUE
  CHECK(prior_candidate_id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'),
 organization_id uuid NOT NULL UNIQUE REFERENCES organizations(id)
  CHECK(organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'),
 replacement_approval_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(id)
  DEFERRABLE INITIALLY DEFERRED,
 replacement_candidate_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(candidate_id)
  DEFERRABLE INITIALLY DEFERRED,
 founder_approval_sha256 text NOT NULL CHECK(founder_approval_sha256 ~ '^[a-f0-9]{64}$'),
 prior_approval_sha256 text NOT NULL CHECK(prior_approval_sha256 ~ '^[a-f0-9]{64}$'),
 original_guard_sha256 text NOT NULL CHECK(original_guard_sha256 ~ '^[a-f0-9]{64}$'),
 closure_document text NOT NULL,
 closure_sha256 text NOT NULL CHECK(closure_sha256=encode(sha256(convert_to(closure_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(replacement_approval_id NOT IN (prior_approval_id,prior_candidate_id,'f1577464-b68b-43c1-abc2-da162d1b7f17','00000000-0000-0000-0000-000000000000')),
 CHECK(replacement_candidate_id NOT IN (prior_approval_id,prior_candidate_id,replacement_approval_id,'f1577464-b68b-43c1-abc2-da162d1b7f17','00000000-0000-0000-0000-000000000000')),
 CHECK(id NOT IN (prior_approval_id,prior_candidate_id,replacement_approval_id,replacement_candidate_id,'f1577464-b68b-43c1-abc2-da162d1b7f17','00000000-0000-0000-0000-000000000000')),
 CHECK(replacement_approval_id<>replacement_candidate_id)
);
REVOKE ALL ON turnkey_preparation_abandonments FROM PUBLIC;
CREATE TRIGGER turnkey_preparation_abandonment_retained BEFORE UPDATE OR DELETE
 ON turnkey_preparation_abandonments FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();

CREATE FUNCTION turnkey_unused_preparation(a turnkey_continuation_approvals)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT a.id='9b09c17c-2917-4a42-9f94-0e66b80e374a'
  AND a.candidate_id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'
  AND a.predecessor_id='f1577464-b68b-43c1-abc2-da162d1b7f17'
  AND a.owner_id='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
  AND a.provider_parent='60d45888-5f74-48f4-bfcf-104c6ff09050'
  AND a.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))
  AND NOT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE manual_attempt_id=a.candidate_id)
  AND NOT EXISTS(SELECT 1 FROM turnkey_continuation_intents WHERE candidate_id=a.candidate_id)
  AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE id=a.candidate_id)
  AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=a.organization_id)
  AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=a.organization_id);
$$;

CREATE FUNCTION guard_turnkey_preparation_abandonment() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a turnkey_continuation_approvals; g turnkey_oneoff_creations; p jsonb; epoch bigint;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE id=NEW.prior_approval_id;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=a.predecessor_id FOR UPDATE;
 p:=NEW.closure_document::jsonb; epoch:=floor(extract(epoch FROM clock_timestamp()));
 IF NOT turnkey_unused_preparation(a) OR NEW.organization_id<>a.organization_id
  OR NEW.prior_candidate_id<>a.candidate_id
  OR NEW.founder_approval_sha256=a.founder_approval_sha256
  OR NEW.prior_approval_sha256<>encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex')
  OR NEW.original_guard_sha256<>encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex')
  OR p->>'candidate_id' IS DISTINCT FROM a.candidate_id::text
  OR p->>'status' IS DISTINCT FROM 'PASS_ENROLLMENT_SCOPE_REMOVED'
  OR p->'workers_paused' IS DISTINCT FROM 'true'::jsonb
  OR p->'scope_removed' IS DISTINCT FROM 'true'::jsonb
  OR p->'provider_requests' IS DISTINCT FROM '0'::jsonb
  OR p->'new_creation_authorized' IS DISTINCT FROM 'false'::jsonb
  OR (p->>'observed_epoch') IS NULL
  OR (p->>'observed_epoch')::bigint>epoch OR (p->>'observed_epoch')::bigint<epoch-60
  OR coalesce(p->>'receipt_sha256','') !~ '^[a-f0-9]{64}$'
  OR EXISTS(SELECT 1 FROM turnkey_continuation_approvals x WHERE x.organization_id=a.organization_id AND x.id<>a.id)
 THEN RAISE EXCEPTION 'expired unused preparation and fresh exact closure evidence required'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_preparation_abandonment_bound BEFORE INSERT ON turnkey_preparation_abandonments
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_preparation_abandonment();

-- One initial approval plus at most one exact replacement, never an open retry chain.
ALTER TABLE turnkey_continuation_approvals DROP CONSTRAINT turnkey_continuation_approvals_predecessor_id_key;
ALTER TABLE turnkey_continuation_approvals DROP CONSTRAINT turnkey_continuation_approvals_organization_id_key;
CREATE UNIQUE INDEX turnkey_continuation_one_replacement_predecessor ON turnkey_continuation_approvals(predecessor_id)
 WHERE id<>'9b09c17c-2917-4a42-9f94-0e66b80e374a';
CREATE UNIQUE INDEX turnkey_continuation_one_replacement_org ON turnkey_continuation_approvals(organization_id)
 WHERE id<>'9b09c17c-2917-4a42-9f94-0e66b80e374a';

CREATE OR REPLACE FUNCTION guard_turnkey_continuation_approval() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE g turnkey_oneoff_creations; a turnkey_continuation_approvals; b turnkey_preparation_abandonments;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=NEW.predecessor_id FOR UPDATE;
 IF EXISTS(SELECT 1 FROM turnkey_continuation_approvals WHERE organization_id=NEW.organization_id) THEN
  SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE id='9b09c17c-2917-4a42-9f94-0e66b80e374a';
  SELECT * INTO STRICT b FROM turnkey_preparation_abandonments WHERE prior_approval_id=a.id;
  IF NOT turnkey_unused_preparation(a) OR b.replacement_approval_id<>NEW.id
   OR b.replacement_candidate_id<>NEW.candidate_id OR b.organization_id<>NEW.organization_id
   OR a.predecessor_id<>NEW.predecessor_id OR a.owner_id<>NEW.owner_id
   OR a.provider_parent<>NEW.provider_parent OR a.original_intent_sha256<>NEW.original_intent_sha256
   OR NEW.founder_approval_sha256<>b.founder_approval_sha256
   OR NEW.founder_approval_sha256=a.founder_approval_sha256
   OR NEW.manual_scope_sha256=a.manual_scope_sha256 OR NEW.issued_epoch<a.expires_epoch
   OR EXISTS(SELECT 1 FROM turnkey_continuation_approvals x WHERE x.organization_id=a.organization_id AND x.id<>a.id)
  THEN RAISE EXCEPTION 'only one exact separately approved unused-preparation replacement'; END IF;
 END IF;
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

CREATE FUNCTION guard_turnkey_replacement_commit() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM turnkey_continuation_approvals a WHERE a.id=NEW.replacement_approval_id
  AND a.candidate_id=NEW.replacement_candidate_id AND a.organization_id=NEW.organization_id
  AND a.founder_approval_sha256=NEW.founder_approval_sha256)
 THEN RAISE EXCEPTION 'abandonment and exact replacement approval must commit atomically'; END IF;
 RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER turnkey_preparation_replacement_commit AFTER INSERT ON turnkey_preparation_abandonments
 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_turnkey_replacement_commit();

CREATE FUNCTION turnkey_preparation_candidate_usable(candidate uuid) RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT NOT EXISTS(SELECT 1 FROM turnkey_preparation_abandonments WHERE prior_candidate_id=candidate);
$$;
ALTER FUNCTION turnkey_continuation_enrollment_allowed(uuid,uuid,uuid,uuid,uuid,text)
 RENAME TO turnkey_continuation_enrollment_allowed_before_replacement;
CREATE FUNCTION turnkey_continuation_enrollment_allowed(continuation uuid,candidate uuid,org uuid,target_owner uuid,parent uuid,scope_sha text)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT turnkey_preparation_candidate_usable(candidate)
 AND turnkey_continuation_enrollment_allowed_before_replacement(continuation,candidate,org,target_owner,parent,scope_sha);
$$;
ALTER FUNCTION turnkey_continuation_dispatch_allowed(uuid) RENAME TO turnkey_continuation_dispatch_allowed_before_replacement;
CREATE FUNCTION turnkey_continuation_dispatch_allowed(candidate uuid) RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT turnkey_preparation_candidate_usable(candidate) AND turnkey_continuation_dispatch_allowed_before_replacement(candidate);
$$;
CREATE FUNCTION guard_turnkey_abandoned_candidate() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE candidate uuid; org uuid;
BEGIN
 IF TG_TABLE_NAME='native_wallet_enrollments' THEN candidate:=NEW.manual_attempt_id; org:=NEW.organization_id;
 ELSIF TG_TABLE_NAME='turnkey_continuation_intents' THEN
  candidate:=NEW.candidate_id; SELECT organization_id INTO STRICT org FROM turnkey_continuation_approvals WHERE id=NEW.continuation_id;
 ELSE candidate:=NEW.id; org:=NEW.organization_id; END IF;
 IF candidate IS NOT NULL THEN
  PERFORM 1 FROM organizations WHERE id=org FOR UPDATE;
  IF NOT turnkey_preparation_candidate_usable(candidate) THEN RAISE EXCEPTION 'abandoned preparation cannot admit enrollment, intent or creation'; END IF;
 END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_no_abandoned_enrollment BEFORE INSERT ON native_wallet_enrollments
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_abandoned_candidate();
CREATE TRIGGER turnkey_no_abandoned_intent BEFORE INSERT ON turnkey_continuation_intents
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_abandoned_candidate();
CREATE TRIGGER turnkey_no_abandoned_creation BEFORE INSERT ON turnkey_oneoff_creations
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_abandoned_candidate();
