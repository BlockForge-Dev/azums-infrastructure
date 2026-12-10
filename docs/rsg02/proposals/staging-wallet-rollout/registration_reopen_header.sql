-- One case-bound restart of an expired unsigned registration; no financial retry.
CREATE TABLE turnkey_registration_reopens (
 id uuid PRIMARY KEY,
 prior_approval_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(id)
  CHECK(prior_approval_id='966e19b6-b420-4176-8bb7-eec2c8409635'),
 prior_candidate_id uuid NOT NULL UNIQUE CHECK(prior_candidate_id='17ef648e-f797-4556-b96f-25e988862b78'),
 prior_enrollment_id uuid NOT NULL UNIQUE REFERENCES native_wallet_enrollments(id)
  CHECK(prior_enrollment_id='c0337663-6346-4a2d-8739-2fe73091302d'),
 organization_id uuid NOT NULL UNIQUE REFERENCES organizations(id)
  CHECK(organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'),
 replacement_approval_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(id) DEFERRABLE INITIALLY DEFERRED,
 replacement_candidate_id uuid NOT NULL UNIQUE REFERENCES turnkey_continuation_approvals(candidate_id) DEFERRABLE INITIALLY DEFERRED,
 founder_approval_sha256 text NOT NULL CHECK(founder_approval_sha256 ~ '^[a-f0-9]{64}$'),
 prior_approval_sha256 text NOT NULL CHECK(prior_approval_sha256 ~ '^[a-f0-9]{64}$'),
 prior_enrollment_sha256 text NOT NULL CHECK(prior_enrollment_sha256 ~ '^[a-f0-9]{64}$'),
 original_guard_sha256 text NOT NULL CHECK(original_guard_sha256 ~ '^[a-f0-9]{64}$'),
 closure_document text NOT NULL,
 closure_sha256 text NOT NULL CHECK(closure_sha256=encode(sha256(convert_to(closure_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(replacement_candidate_id NOT IN(prior_approval_id,prior_candidate_id,prior_enrollment_id,replacement_approval_id,id,'00000000-0000-0000-0000-000000000000')),
 CHECK(replacement_approval_id NOT IN(prior_approval_id,prior_candidate_id,prior_enrollment_id,id,'00000000-0000-0000-0000-000000000000'))
);
REVOKE ALL ON turnkey_registration_reopens FROM PUBLIC;
CREATE TRIGGER turnkey_registration_reopen_retained BEFORE UPDATE OR DELETE ON turnkey_registration_reopens
 FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();

CREATE FUNCTION turnkey_unsigned_registration_expired(a turnkey_continuation_approvals,e native_wallet_enrollments)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT a.id='966e19b6-b420-4176-8bb7-eec2c8409635'
 AND a.candidate_id='17ef648e-f797-4556-b96f-25e988862b78'
 AND a.predecessor_id='f1577464-b68b-43c1-abc2-da162d1b7f17'
 AND a.organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
 AND a.owner_id='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
 AND a.provider_parent='60d45888-5f74-48f4-bfcf-104c6ff09050'
 AND a.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))
 AND e.id='c0337663-6346-4a2d-8739-2fe73091302d'
 AND e.manual_attempt_id=a.candidate_id AND e.organization_id=a.organization_id
 AND e.created_by=a.owner_id AND e.manual_parent=a.provider_parent
 AND e.manual_scope_sha256=a.manual_scope_sha256
 AND e.environment='staging' AND e.expected_origin='https://staging.getazums.com'
 AND e.state='expired' AND e.expires_at<=clock_timestamp() AND e.dispatch_attempts=0
 AND e.credential_id IS NULL AND e.attestation_sha256 IS NULL AND e.attestation_cipher IS NULL
 AND e.approval_id IS NULL AND e.provider_suborganization IS NULL AND e.provider_wallet IS NULL
 AND e.provider_customer_root IS NULL AND e.provider_activity IS NULL
 AND NOT EXISTS(SELECT 1 FROM turnkey_continuation_intents WHERE candidate_id=a.candidate_id)
 AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE organization_id=a.organization_id AND id<>a.predecessor_id)
 AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=a.organization_id)
 AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=a.organization_id);
$$;

CREATE FUNCTION guard_turnkey_registration_reopen() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a turnkey_continuation_approvals; e native_wallet_enrollments; g turnkey_oneoff_creations; p jsonb; epoch bigint;
BEGIN
 PERFORM 1 FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE id=NEW.prior_approval_id;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=NEW.prior_enrollment_id;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=a.predecessor_id FOR UPDATE;
 p:=NEW.closure_document::jsonb;epoch:=floor(extract(epoch FROM clock_timestamp()));
 IF NOT turnkey_unsigned_registration_expired(a,e)
 OR NEW.organization_id<>a.organization_id OR NEW.prior_candidate_id<>a.candidate_id
 OR NEW.founder_approval_sha256=a.founder_approval_sha256
 OR NEW.prior_approval_sha256<>encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex')
 OR NEW.prior_enrollment_sha256<>encode(sha256(convert_to(to_jsonb(e)::text,'UTF8')),'hex')
 OR NEW.original_guard_sha256<>encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex')
 OR p->>'candidate_id' IS DISTINCT FROM a.candidate_id::text
 OR p->>'status' IS DISTINCT FROM 'PASS_ENROLLMENT_SCOPE_REMOVED'
 OR p->'scope_removed' IS DISTINCT FROM 'true'::jsonb
 OR p->'workers_paused' IS DISTINCT FROM 'true'::jsonb
 OR p->'provider_requests' IS DISTINCT FROM '0'::jsonb
 OR p->'new_creation_authorized' IS DISTINCT FROM 'false'::jsonb
 OR (p->>'observed_epoch') IS NULL OR (p->>'observed_epoch')::bigint>epoch
 OR (p->>'observed_epoch')::bigint<epoch-60
 OR coalesce(p->>'receipt_sha256','') !~ '^[a-f0-9]{64}$'
 OR EXISTS(SELECT 1 FROM turnkey_continuation_approvals x WHERE x.organization_id=a.organization_id
  AND x.id NOT IN('9b09c17c-2917-4a42-9f94-0e66b80e374a',a.id))
 THEN RAISE EXCEPTION 'only the exact expired unsigned registration may restart'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_registration_reopen_bound BEFORE INSERT ON turnkey_registration_reopens
 FOR EACH ROW EXECUTE FUNCTION guard_turnkey_registration_reopen();

-- Retain initial approval and the first replacement, admitting at most one restart.
DROP INDEX turnkey_continuation_one_replacement_predecessor;
DROP INDEX turnkey_continuation_one_replacement_org;
CREATE UNIQUE INDEX turnkey_continuation_one_registration_restart_predecessor ON turnkey_continuation_approvals(predecessor_id)
 WHERE id NOT IN('9b09c17c-2917-4a42-9f94-0e66b80e374a','966e19b6-b420-4176-8bb7-eec2c8409635');
CREATE UNIQUE INDEX turnkey_continuation_one_registration_restart_org ON turnkey_continuation_approvals(organization_id)
 WHERE id NOT IN('9b09c17c-2917-4a42-9f94-0e66b80e374a','966e19b6-b420-4176-8bb7-eec2c8409635');
