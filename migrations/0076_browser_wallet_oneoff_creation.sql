-- Separate customer browser registration from device-approved provider creation.
-- Historical passkey/platform rows continue through the unchanged original guard.
ALTER TABLE native_wallet_enrollments ADD COLUMN browser_provisioning_method text NOT NULL DEFAULT 'platform_approval'
 CHECK(browser_provisioning_method IN ('platform_approval','manual_oneoff'));
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_browser_manual_method
 CHECK(browser_provisioning_method<>'manual_oneoff' OR (authorization_method='browser_key' AND manual_attempt_id IS NULL AND manual_parent IS NULL AND manual_scope_sha256 IS NULL AND approval_id IS NULL AND dispatch_attempts=0));
ALTER TABLE native_wallet_enrollments DROP CONSTRAINT native_manual_credential_ready;
ALTER TABLE native_wallet_enrollments ADD CONSTRAINT native_manual_credential_ready CHECK(
 state<>'awaiting_manual_approval' OR ((manual_attempt_id IS NOT NULL OR browser_provisioning_method='manual_oneoff') AND credential_id IS NOT NULL AND attestation_sha256 IS NOT NULL AND attestation_cipher IS NOT NULL));

CREATE TABLE native_browser_oneoff_scopes (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id),
 enrollment_id uuid NOT NULL REFERENCES native_wallet_enrollments(id),owner_id uuid NOT NULL REFERENCES iam_users(id),
 provider_parent uuid NOT NULL,provider_root uuid NOT NULL,
 public_key_sha256 text NOT NULL CHECK(public_key_sha256 ~ '^[a-f0-9]{64}$'),
 registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[a-f0-9]{64}$'),
 root_credential_sha256 text NOT NULL CHECK(root_credential_sha256 ~ '^[a-f0-9]{64}$'),
 founder_decision_sha256 text NOT NULL CHECK(founder_decision_sha256 ~ '^[a-f0-9]{64}$'),
 reviewed_policy_sha256 text NOT NULL CHECK(reviewed_policy_sha256 ~ '^[a-f0-9]{64}$'),
 transport_evidence_sha256 text NOT NULL CHECK(transport_evidence_sha256 ~ '^[a-f0-9]{64}$'),
 request_document text NOT NULL CHECK(octet_length(request_document) BETWEEN 2 AND 32768),
 request_sha256 text NOT NULL CHECK(request_sha256=encode(sha256(convert_to(request_document,'UTF8')),'hex')),
 intent_document text NOT NULL,
 intent_sha256 text NOT NULL CHECK(intent_sha256=encode(sha256(convert_to(intent_document,'UTF8')),'hex')),
 before_child_ids jsonb NOT NULL CHECK(jsonb_typeof(before_child_ids)='array'),
 clearance_document text NOT NULL,clearance_sha256 text NOT NULL CHECK(clearance_sha256=encode(sha256(convert_to(clearance_document,'UTF8')),'hex')),
 issued_epoch bigint NOT NULL,expires_epoch bigint NOT NULL CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900),
 state text NOT NULL DEFAULT 'prepared' CHECK(state IN ('prepared','submitting','unknown','completed','expired')),
 dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts IN (0,1)),
 dispatch_started_at timestamptz,closed_at timestamptz,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK((dispatch_attempts=0 AND state IN ('prepared','expired') AND dispatch_started_at IS NULL) OR (dispatch_attempts=1 AND state IN ('submitting','unknown','completed') AND dispatch_started_at IS NOT NULL)),
 CHECK((state IN ('prepared','submitting') AND closed_at IS NULL) OR (state IN ('unknown','completed','expired') AND closed_at IS NOT NULL)),
 UNIQUE(organization_id,enrollment_id,id)
);
CREATE UNIQUE INDEX native_browser_one_creation_per_enrollment ON native_browser_oneoff_scopes(enrollment_id) WHERE dispatch_attempts=1;
CREATE UNIQUE INDEX native_browser_one_creation_per_workspace ON native_browser_oneoff_scopes(organization_id) WHERE dispatch_attempts=1;
CREATE TABLE native_browser_oneoff_replies (
 scope_id uuid PRIMARY KEY REFERENCES native_browser_oneoff_scopes(id),provider_activity uuid,
 http_status integer NOT NULL CHECK(http_status BETWEEN 100 AND 599),response_sha256 text NOT NULL CHECK(response_sha256 ~ '^[a-f0-9]{64}$'),
 provider_error_code bigint,recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE native_browser_oneoff_resolutions (
 scope_id uuid PRIMARY KEY,organization_id uuid NOT NULL,enrollment_id uuid NOT NULL,
 provider_parent uuid NOT NULL,provider_activity uuid NOT NULL UNIQUE,provider_child uuid NOT NULL UNIQUE,
 provider_wallet uuid NOT NULL UNIQUE,customer_root uuid NOT NULL,
 evidence_document text NOT NULL,evidence_sha256 text NOT NULL CHECK(evidence_sha256=encode(sha256(convert_to(evidence_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,enrollment_id,scope_id) REFERENCES native_browser_oneoff_scopes(organization_id,enrollment_id,id)
);
CREATE FUNCTION native_browser_scope_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE e native_wallet_enrollments;k native_browser_wallet_registrations;stamp bigint;body jsonb;proof jsonb;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'browser creation history is retained'; END IF;
 IF TG_OP='INSERT' THEN
  SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=NEW.enrollment_id FOR UPDATE;
  SELECT * INTO STRICT k FROM native_browser_wallet_registrations WHERE enrollment_id=e.id AND organization_id=e.organization_id;
  stamp=floor(extract(epoch FROM clock_timestamp()));body=NEW.request_document::jsonb;proof=NEW.clearance_document::jsonb;
  IF e.authorization_method<>'browser_key' OR e.browser_provisioning_method<>'manual_oneoff' OR e.state<>'awaiting_manual_approval'
   OR e.organization_id<>NEW.organization_id OR e.created_by<>NEW.owner_id OR k.created_by<>NEW.owner_id
   OR k.public_key<>e.browser_public_key OR k.public_key_sha256<>NEW.public_key_sha256 OR k.registration_sha256<>NEW.registration_sha256
   OR e.attestation_sha256<>NEW.registration_sha256 OR e.dispatch_attempts<>0 OR e.approval_id IS NOT NULL
   OR NEW.provider_parent<>'60d45888-5f74-48f4-bfcf-104c6ff09050' OR NEW.provider_root<>'97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
   OR NEW.issued_epoch>stamp OR stamp-NEW.issued_epoch>60 OR NEW.expires_epoch<=stamp+120
   OR NEW.state<>'prepared' OR NEW.dispatch_attempts<>0 OR NEW.closed_at IS NOT NULL OR NEW.dispatch_started_at IS NOT NULL
   OR body->>'type' IS DISTINCT FROM 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8' OR body->>'organizationId' IS DISTINCT FROM NEW.provider_parent::text
   OR (body->>'timestampMs')::bigint IS DISTINCT FROM NEW.issued_epoch*1000
   OR body->'parameters' IS DISTINCT FROM NEW.intent_document::jsonb
   OR body#>>'{parameters,rootUsers,0,apiKeys,0,publicKey}' IS DISTINCT FROM e.credential_id
   OR proof->>'provider_parent' IS DISTINCT FROM NEW.provider_parent::text OR proof->>'observed_epoch' IS NULL OR (proof->>'observed_epoch')::bigint>stamp OR stamp-(proof->>'observed_epoch')::bigint>60
   OR proof->'all_original_cases_reconciled' IS DISTINCT FROM 'true'::jsonb OR proof->'complete_activity_inventory' IS DISTINCT FROM 'true'::jsonb OR proof->'complete_child_inventory' IS DISTINCT FROM 'true'::jsonb
   OR proof->'before_child_ids' IS DISTINCT FROM NEW.before_child_ids
   OR EXISTS(SELECT 1 FROM native_wallet_accounts a WHERE a.organization_id=NEW.organization_id)
   OR EXISTS(SELECT 1 FROM native_browser_oneoff_scopes s WHERE s.organization_id=NEW.organization_id AND NOT(s.state='expired' AND s.dispatch_attempts=0 AND s.closed_at IS NOT NULL))
   OR NOT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id JOIN organizations o ON o.id=m.organization_id WHERE m.organization_id=e.organization_id AND m.user_id=e.created_by AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL AND o.status='active')
  THEN RAISE EXCEPTION 'fresh exact customer-bound one-off creation scope required';END IF;
  RETURN NEW;
 END IF;
 IF (to_jsonb(NEW)-ARRAY['state','dispatch_attempts','dispatch_started_at','closed_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','dispatch_attempts','dispatch_started_at','closed_at'])
 THEN RAISE EXCEPTION 'frozen browser creation scope is immutable';END IF;
 IF NOT(NEW.state=OLD.state OR OLD.state='prepared' AND NEW.state IN('submitting','expired') OR OLD.state='submitting' AND NEW.state IN('unknown','completed') OR OLD.state='unknown' AND NEW.state='completed')
 THEN RAISE EXCEPTION 'browser creation cannot reopen';END IF;
 IF OLD.dispatch_attempts=1 AND NEW.dispatch_attempts<>1 THEN RAISE EXCEPTION 'browser creation cannot retry';END IF;
 IF OLD.dispatch_started_at IS NOT NULL AND NEW.dispatch_started_at IS DISTINCT FROM OLD.dispatch_started_at OR OLD.closed_at IS NOT NULL AND NEW.closed_at IS DISTINCT FROM OLD.closed_at THEN RAISE EXCEPTION 'original browser dispatch and closure timestamps are retained';END IF;
 IF NEW.state='submitting' AND OLD.state='prepared' THEN
  IF NEW.dispatch_attempts<>1 OR NEW.dispatch_started_at IS NULL OR NEW.expires_epoch<=floor(extract(epoch FROM clock_timestamp()))+60
   OR NOT EXISTS(SELECT 1 FROM native_wallet_enrollments en JOIN native_browser_wallet_registrations reg ON reg.organization_id=en.organization_id AND reg.enrollment_id=en.id JOIN iam_memberships m ON m.organization_id=en.organization_id AND m.user_id=en.created_by JOIN iam_users u ON u.id=en.created_by JOIN organizations o ON o.id=en.organization_id WHERE en.id=NEW.enrollment_id AND en.organization_id=NEW.organization_id AND en.created_by=NEW.owner_id AND en.state='awaiting_manual_approval' AND en.browser_provisioning_method='manual_oneoff' AND reg.public_key_sha256=NEW.public_key_sha256 AND reg.registration_sha256=NEW.registration_sha256 AND en.browser_public_key=reg.public_key AND en.attestation_sha256=reg.registration_sha256 AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL AND o.status='active')
   OR NOT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds' AND observed_at<=clock_timestamp())
  THEN RAISE EXCEPTION 'one durable dispatch and fresh independent watchdog required';END IF;
 END IF;
 IF NEW.state='completed' AND NOT EXISTS(SELECT 1 FROM native_browser_oneoff_resolutions r WHERE r.scope_id=NEW.id)
 THEN RAISE EXCEPTION 'verified browser provider resolution required';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_scope_context BEFORE INSERT OR UPDATE OR DELETE ON native_browser_oneoff_scopes FOR EACH ROW EXECUTE FUNCTION native_browser_scope_guard();
CREATE TRIGGER native_browser_scope_no_truncate BEFORE TRUNCATE ON native_browser_oneoff_scopes FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_browser_resolution_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s native_browser_oneoff_scopes;p jsonb;
BEGIN
 SELECT * INTO STRICT s FROM native_browser_oneoff_scopes WHERE id=NEW.scope_id FOR UPDATE;p=NEW.evidence_document::jsonb;
 IF s.dispatch_attempts<>1 OR s.state NOT IN('submitting','unknown') OR s.provider_parent<>NEW.provider_parent
 OR p->>'scope_id' IS DISTINCT FROM s.id::text OR p->>'enrollment_id' IS DISTINCT FROM s.enrollment_id::text
 OR p->>'request_sha256' IS DISTINCT FROM s.request_sha256 OR p->>'public_key_sha256' IS DISTINCT FROM s.public_key_sha256
 OR p->>'provider_child' IS DISTINCT FROM NEW.provider_child::text OR p->>'provider_wallet' IS DISTINCT FROM NEW.provider_wallet::text
 OR p->>'customer_root' IS DISTINCT FROM NEW.customer_root::text OR p->>'provider_activity' IS DISTINCT FROM NEW.provider_activity::text
 OR p->'customer_exclusive_root_verified' IS DISTINCT FROM 'true'::jsonb OR p->'native_parent_approval_verified' IS DISTINCT FROM 'true'::jsonb
 OR p->'exactly_one_child_added' IS DISTINCT FROM 'true'::jsonb OR p->'old_case_clearance_retained' IS DISTINCT FROM 'true'::jsonb
 THEN RAISE EXCEPTION 'exact independently verified browser creation resolution required';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_resolution_bound BEFORE INSERT ON native_browser_oneoff_resolutions FOR EACH ROW EXECUTE FUNCTION native_browser_resolution_guard();
CREATE TRIGGER native_browser_resolution_immutable BEFORE UPDATE OR DELETE ON native_browser_oneoff_resolutions FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_browser_reply_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_browser_oneoff_scopes s WHERE s.id=NEW.scope_id AND s.dispatch_attempts=1 AND s.state IN('submitting','unknown','completed')) THEN RAISE EXCEPTION 'only a consumed original scope can retain a provider reply';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_reply_bound BEFORE INSERT ON native_browser_oneoff_replies FOR EACH ROW EXECUTE FUNCTION native_browser_reply_guard();
CREATE TRIGGER native_browser_reply_immutable BEFORE UPDATE OR DELETE ON native_browser_oneoff_replies FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_browser_resolution_no_truncate BEFORE TRUNCATE ON native_browser_oneoff_resolutions FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_browser_reply_no_truncate BEFORE TRUNCATE ON native_browser_oneoff_replies FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();

-- Keep native_enrollment_guard byte-for-byte intact for all historical rows.
DROP TRIGGER native_enrollment_context ON native_wallet_enrollments;
CREATE TRIGGER native_enrollment_context BEFORE UPDATE OR DELETE ON native_wallet_enrollments FOR EACH ROW
 WHEN(OLD.browser_provisioning_method='platform_approval') EXECUTE FUNCTION native_enrollment_guard();
CREATE FUNCTION native_browser_manual_enrollment_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'browser enrollment history is retained';END IF;
 IF (to_jsonb(NEW)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at']) IS DISTINCT FROM
 (to_jsonb(OLD)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original manual browser context is immutable';END IF;
 FOREACH k IN ARRAY ARRAY['credential_id','attestation_sha256','attestation_cipher','provider_suborganization','provider_wallet','provider_customer_root','provider_activity'] LOOP
  IF to_jsonb(OLD)->k<>'null'::jsonb AND to_jsonb(NEW)->k IS DISTINCT FROM to_jsonb(OLD)->k THEN RAISE EXCEPTION 'customer browser identity cannot be replaced';END IF;
 END LOOP;
 IF NOT(NEW.state=OLD.state OR OLD.state='awaiting_credential' AND NEW.state IN('awaiting_manual_approval','expired','cancelled_authorization') OR OLD.state='awaiting_manual_approval' AND NEW.state IN('connected','quarantined','cancelled_authorization') OR OLD.state='connected' AND NEW.state='quarantined')
 THEN RAISE EXCEPTION 'manual browser enrollment transition forbidden';END IF;
 IF NEW.state='connected' AND NOT EXISTS(SELECT 1 FROM native_browser_oneoff_resolutions r JOIN native_browser_oneoff_scopes s ON s.id=r.scope_id WHERE r.organization_id=NEW.organization_id AND r.enrollment_id=NEW.id AND s.owner_id=NEW.created_by AND s.public_key_sha256=encode(sha256(convert_to(NEW.browser_public_key,'UTF8')),'hex') AND s.registration_sha256=NEW.attestation_sha256 AND r.provider_child=NEW.provider_suborganization AND r.provider_wallet=NEW.provider_wallet AND r.customer_root=NEW.provider_customer_root AND r.provider_activity=NEW.provider_activity)
 THEN RAISE EXCEPTION 'verified original browser provider result required';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_enrollment_context BEFORE UPDATE OR DELETE ON native_wallet_enrollments FOR EACH ROW
 WHEN(OLD.browser_provisioning_method='manual_oneoff') EXECUTE FUNCTION native_browser_manual_enrollment_guard();
REVOKE ALL ON native_browser_oneoff_scopes,native_browser_oneoff_replies,native_browser_oneoff_resolutions FROM PUBLIC;
