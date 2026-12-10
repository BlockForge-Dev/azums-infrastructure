-- Local proposal only. Preserve the consumed original guard, dates and key.
-- One additional, separately reviewed window for the exact retained request.
CREATE TABLE turnkey_device_request_dispositions (
 id uuid PRIMARY KEY,
 attempt_id uuid NOT NULL UNIQUE REFERENCES turnkey_oneoff_creations(id),
 organization_id uuid NOT NULL REFERENCES organizations(id),
 owner_id uuid NOT NULL REFERENCES iam_users(id),
 provider_parent uuid NOT NULL,
 original_intent_sha256 text NOT NULL CHECK(original_intent_sha256 ~ '^[a-f0-9]{64}$'),
 dispatcher_source_sha256 text NOT NULL CHECK(dispatcher_source_sha256 ~ '^[a-f0-9]{64}$'),
 original_request_upper_bound_ms bigint NOT NULL,
 evidence_document text NOT NULL,
 evidence_sha256 text NOT NULL CHECK(evidence_sha256 ~ '^[a-f0-9]{64}$'),
 founder_decision_sha256 text NOT NULL CHECK(founder_decision_sha256 ~ '^[a-f0-9]{64}$'),
 reviewed_policy_sha256 text NOT NULL CHECK(reviewed_policy_sha256 ~ '^[a-f0-9]{64}$'),
 observed_epoch bigint NOT NULL,
 provider_epoch bigint NOT NULL,
 issued_epoch bigint NOT NULL,
 expires_epoch bigint NOT NULL CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE FUNCTION turnkey_device_disposition_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE g turnkey_oneoff_creations; e native_wallet_enrollments; p jsonb; stamp bigint;
BEGIN
 IF TG_OP<>'INSERT' THEN RAISE EXCEPTION 'device request disposition is append only'; END IF;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=NEW.attempt_id FOR UPDATE;
 SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE manual_attempt_id=g.id AND organization_id=g.organization_id;
 stamp=floor(extract(epoch FROM clock_timestamp()));p=NEW.evidence_document::jsonb;
 IF g.id<>'314db30e-3943-47f9-9409-8db7f479451b' OR e.id<>'9742feda-e642-423e-b492-e6fbecb075f3'
 OR g.organization_id<>'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8' OR g.owner_id<>'163af4f1-ed18-4aad-ba8f-a791e2464c2e'
 OR g.provider_parent<>'60d45888-5f74-48f4-bfcf-104c6ff09050'
 OR g.state<>'unknown' OR g.dispatch_attempts<>1 OR g.closed_at IS NULL OR g.provider_activity IS NOT NULL
 OR g.provider_child IS NOT NULL OR NOT turnkey_accepted_registration(e)
 OR e.state NOT IN ('awaiting_manual_approval','expired') OR e.provider_suborganization IS NOT NULL
 OR NEW.organization_id<>g.organization_id OR NEW.owner_id<>g.owner_id OR NEW.provider_parent<>g.provider_parent
 OR NEW.original_intent_sha256<>g.intent_sha256 OR g.intent_sha256<>'98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'
 OR NEW.dispatcher_source_sha256<>'d2c956eac68080fd717b5d1707647f567d48590e818eb0d34832584e89967061'
 OR NEW.original_request_upper_bound_ms<>floor(extract(epoch FROM g.expires_at)*1000)::bigint
 OR NEW.provider_epoch*1000<=NEW.original_request_upper_bound_ms+3900000
 OR stamp*1000<=NEW.original_request_upper_bound_ms+3900000
 OR abs(NEW.provider_epoch-stamp)>300 OR NEW.observed_epoch>stamp OR stamp-NEW.observed_epoch>60
 OR NEW.issued_epoch>stamp OR NEW.expires_epoch<=stamp OR NEW.issued_epoch<NEW.observed_epoch
 OR encode(sha256(convert_to(NEW.evidence_document,'UTF8')),'hex')<>NEW.evidence_sha256
 OR (p->>'attempt_id') IS DISTINCT FROM g.id::text OR (p->>'intent_sha256') IS DISTINCT FROM g.intent_sha256
 OR (p->>'original_request_upper_bound_ms')::bigint IS DISTINCT FROM NEW.original_request_upper_bound_ms
 OR (p->>'observed_epoch')::bigint IS DISTINCT FROM NEW.observed_epoch
 OR (p->>'provider_epoch')::bigint IS DISTINCT FROM NEW.provider_epoch
 OR (p->>'complete_activity_inventory')::boolean IS DISTINCT FROM true
 OR (p->>'complete_child_inventory')::boolean IS DISTINCT FROM true
 OR (p->>'includes_parent_inception_activity')::boolean IS DISTINCT FROM true
 OR (p->>'all_activity_states_checked')::boolean IS DISTINCT FROM true
 OR (p->>'dispatcher_source_sha256') IS DISTINCT FROM NEW.dispatcher_source_sha256
 OR (p->>'matching_activity_count')::bigint IS DISTINCT FROM 0
 OR (p->>'credential_binding_count')::bigint IS DISTINCT FROM 0
 OR p->'before_child_ids' IS DISTINCT FROM g.before_child_ids
 OR p->'after_child_ids' IS DISTINCT FROM g.before_child_ids
 OR EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=g.organization_id)
 OR EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=g.organization_id)
 THEN RAISE EXCEPTION 'exact closed original window and fresh complete provider evidence required';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_device_disposition_bound BEFORE INSERT OR UPDATE OR DELETE ON turnkey_device_request_dispositions
 FOR EACH ROW EXECUTE FUNCTION turnkey_device_disposition_guard();

CREATE TABLE turnkey_native_device_windows (
 id uuid PRIMARY KEY,
 attempt_id uuid NOT NULL UNIQUE REFERENCES turnkey_oneoff_creations(id),
 disposition_id uuid NOT NULL UNIQUE REFERENCES turnkey_device_request_dispositions(id),
 enrollment_id uuid NOT NULL REFERENCES native_wallet_enrollments(id),
 organization_id uuid NOT NULL REFERENCES organizations(id),
 owner_id uuid NOT NULL REFERENCES iam_users(id),
 provider_parent uuid NOT NULL,
 native_origin text NOT NULL CHECK(native_origin='https://app.turnkey.com'),
 intent_sha256 text NOT NULL CHECK(intent_sha256 ~ '^[a-f0-9]{64}$'),
 registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[a-f0-9]{64}$'),
 root_credential_sha256 text NOT NULL CHECK(root_credential_sha256 ~ '^[a-f0-9]{64}$'),
 transport_evidence_sha256 text NOT NULL CHECK(transport_evidence_sha256 ~ '^[a-f0-9]{64}$'),
 founder_decision_sha256 text NOT NULL CHECK(founder_decision_sha256 ~ '^[a-f0-9]{64}$'),
 request_document text NOT NULL,
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 issued_epoch bigint NOT NULL,
 expires_epoch bigint NOT NULL CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900),
 state text NOT NULL DEFAULT 'prepared' CHECK(state IN ('prepared','reserved','submitting','unknown','completed','expired')),
 dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts IN (0,1)),
 reserved_at timestamptz,
 dispatch_started_at timestamptz,
 provider_activity uuid,
 closed_at timestamptz,
 closure_sha256 text CHECK(closure_sha256 ~ '^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK((dispatch_attempts=0 AND state IN ('prepared','expired') AND reserved_at IS NULL AND dispatch_started_at IS NULL)
    OR (dispatch_attempts=1 AND state IN ('reserved','submitting','unknown','completed') AND reserved_at IS NOT NULL)),
 CHECK((state IN ('prepared','reserved','submitting') AND closed_at IS NULL AND closure_sha256 IS NULL)
    OR (state IN ('expired','unknown','completed') AND closed_at IS NOT NULL AND closure_sha256 IS NOT NULL))
);
ALTER TABLE turnkey_oneoff_resolutions ADD COLUMN device_window_id uuid UNIQUE REFERENCES turnkey_native_device_windows(id);
CREATE TABLE turnkey_native_provider_replies (
 window_id uuid PRIMARY KEY REFERENCES turnkey_native_device_windows(id),
 provider_activity uuid,
 http_status integer NOT NULL CHECK(http_status>=100 AND http_status<=599),
 response_sha256 text NOT NULL CHECK(response_sha256 ~ '^[a-f0-9]{64}$'),
 provider_error_code bigint,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE FUNCTION turnkey_native_reply_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP<>'INSERT' THEN RAISE EXCEPTION 'native provider replies are append only';END IF;
 IF NOT EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE id=NEW.window_id AND state IN ('submitting','unknown') AND dispatch_attempts=1 AND dispatch_started_at IS NOT NULL)
 THEN RAISE EXCEPTION 'reply requires the original durably dispatched request';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_reply_bound BEFORE INSERT OR UPDATE OR DELETE ON turnkey_native_provider_replies
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_reply_guard();
CREATE FUNCTION turnkey_native_device_window_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE d turnkey_device_request_dispositions; g turnkey_oneoff_creations; e native_wallet_enrollments; p jsonb; stamp bigint;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native device windows are retained'; END IF;
 stamp=floor(extract(epoch FROM clock_timestamp()));
 IF TG_OP='INSERT' THEN
  SELECT * INTO STRICT d FROM turnkey_device_request_dispositions WHERE id=NEW.disposition_id FOR UPDATE;
  SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=d.attempt_id FOR UPDATE;
  SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=NEW.enrollment_id;
  p=NEW.request_document::jsonb;
  IF NEW.id=NEW.attempt_id OR NEW.attempt_id<>d.attempt_id OR e.manual_attempt_id<>g.id
   OR NEW.organization_id<>g.organization_id OR NEW.owner_id<>g.owner_id OR NEW.provider_parent<>g.provider_parent
   OR NEW.intent_sha256<>g.intent_sha256 OR NEW.registration_sha256<>e.attestation_sha256
   OR NEW.founder_decision_sha256<>d.founder_decision_sha256
   OR e.organization_id<>g.organization_id OR e.created_by<>g.owner_id OR e.manual_parent<>g.provider_parent
   OR NOT turnkey_accepted_registration(e) OR g.state<>'unknown' OR g.closed_at IS NULL OR g.dispatch_attempts<>1
   OR NEW.issued_epoch<d.issued_epoch OR NEW.issued_epoch>stamp OR NEW.expires_epoch>d.expires_epoch OR NEW.expires_epoch<=stamp
   OR NEW.state<>'prepared' OR NEW.dispatch_attempts<>0 OR NEW.reserved_at IS NOT NULL OR NEW.dispatch_started_at IS NOT NULL
   OR NEW.provider_activity IS NOT NULL OR NEW.closed_at IS NOT NULL OR NEW.closure_sha256 IS NOT NULL
   OR encode(sha256(convert_to(NEW.request_document,'UTF8')),'hex')<>NEW.request_sha256
   OR (SELECT count(*) FROM jsonb_object_keys(p))<>4 OR (p->>'type') IS DISTINCT FROM 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'
   OR (p->>'organizationId') IS DISTINCT FROM g.provider_parent::text
   OR p->'parameters' IS DISTINCT FROM g.intent_document::jsonb
   OR jsonb_typeof(p->'timestampMs') IS DISTINCT FROM 'string' OR ((p->>'timestampMs') ~ '^[0-9]{13}$') IS DISTINCT FROM true
   OR (p->>'timestampMs')::bigint<NEW.issued_epoch*1000 OR (p->>'timestampMs')::bigint>NEW.issued_epoch*1000+999
   OR EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE organization_id=g.organization_id)
   OR EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=g.organization_id)
  THEN RAISE EXCEPTION 'exact retained intent and fresh independently approved native window required'; END IF;
  RETURN NEW;
 END IF;
 IF (to_jsonb(NEW)-ARRAY['state','dispatch_attempts','reserved_at','dispatch_started_at','provider_activity','closed_at','closure_sha256'])
  IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','dispatch_attempts','reserved_at','dispatch_started_at','provider_activity','closed_at','closure_sha256'])
 THEN RAISE EXCEPTION 'native device scope is immutable'; END IF;
 IF OLD.closed_at IS NOT NULL THEN RAISE EXCEPTION 'closed native device window is immutable'; END IF;
 IF NEW.state IN ('reserved','submitting') AND NOT EXISTS(SELECT 1 FROM native_wallet_enrollments ne JOIN iam_memberships m ON m.organization_id=ne.organization_id AND m.user_id=ne.created_by JOIN iam_users u ON u.id=m.user_id JOIN organizations o ON o.id=ne.organization_id WHERE ne.id=OLD.enrollment_id AND turnkey_accepted_registration(ne) AND ne.state IN ('expired','awaiting_manual_approval') AND ne.provider_suborganization IS NULL AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL AND o.status='active') THEN RAISE EXCEPTION 'accepted key and current authorized MFA owner required'; END IF;
 IF OLD.state='prepared' AND NEW.state='reserved' THEN
  IF OLD.dispatch_attempts<>0 OR NEW.dispatch_attempts<>1 OR NEW.reserved_at IS NULL
   OR NEW.reserved_at<to_timestamp(OLD.issued_epoch) OR NEW.reserved_at>=to_timestamp(OLD.expires_epoch)
   OR NEW.reserved_at>clock_timestamp() OR NEW.reserved_at<clock_timestamp()-interval '5 seconds'
   OR NEW.dispatch_started_at IS NOT NULL OR NEW.provider_activity IS NOT NULL OR stamp+360>=OLD.expires_epoch
   OR NOT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds' AND observed_at<=clock_timestamp())
  THEN RAISE EXCEPTION 'single live reservation and independent watchdog required';END IF;
 ELSIF OLD.state='reserved' AND NEW.state='submitting' THEN
  IF NEW.dispatch_attempts<>1 OR NEW.reserved_at IS DISTINCT FROM OLD.reserved_at OR OLD.dispatch_started_at IS NOT NULL
   OR NEW.dispatch_started_at IS NULL OR NEW.provider_activity IS NOT NULL OR stamp+360>=OLD.expires_epoch
   OR NEW.dispatch_started_at<OLD.reserved_at OR NEW.dispatch_started_at>=to_timestamp(OLD.expires_epoch)
   OR NEW.dispatch_started_at>clock_timestamp() OR NEW.dispatch_started_at<clock_timestamp()-interval '5 seconds'
   OR NOT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds' AND observed_at<=clock_timestamp())
  THEN RAISE EXCEPTION 'one exact current dispatch required';END IF;
 ELSIF NEW.state IN ('unknown','expired','completed') THEN
  IF NEW.dispatch_attempts<>OLD.dispatch_attempts OR NEW.reserved_at IS DISTINCT FROM OLD.reserved_at
   OR NEW.dispatch_started_at IS DISTINCT FROM OLD.dispatch_started_at
   OR NEW.closed_at IS NULL OR NEW.closure_sha256 IS NULL
   OR (NEW.state='expired' AND OLD.dispatch_attempts<>0)
   OR (NEW.state IN ('unknown','completed') AND OLD.dispatch_attempts<>1)
   OR NEW.closed_at>clock_timestamp() OR NEW.closed_at<OLD.created_at
   OR (NEW.state='completed' AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE device_window_id=OLD.id AND provider_activity=NEW.provider_activity))
   OR (NEW.state<>'completed' AND NEW.provider_activity IS DISTINCT FROM OLD.provider_activity)
  THEN RAISE EXCEPTION 'terminal closure cannot reset counters or invent provider acceptance';END IF;
 ELSE RAISE EXCEPTION 'native device transition is not allowed'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_device_window_bound BEFORE INSERT OR UPDATE OR DELETE ON turnkey_native_device_windows
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_device_window_guard();
CREATE FUNCTION turnkey_device_resolution_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w turnkey_native_device_windows;
BEGIN
 IF NEW.device_window_id IS NULL THEN
  IF EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE attempt_id=NEW.attempt_id) THEN RAISE EXCEPTION 'consumed native window must be bound explicitly';END IF;
  RETURN NEW; END IF;
 SELECT * INTO STRICT w FROM turnkey_native_device_windows WHERE id=NEW.device_window_id FOR UPDATE;
 IF w.attempt_id<>NEW.attempt_id OR w.enrollment_id<>NEW.enrollment_id OR w.organization_id<>NEW.organization_id
  OR w.dispatch_attempts<>1 OR w.dispatch_started_at IS NULL OR w.state NOT IN ('submitting','unknown')
  OR w.provider_activity IS NOT NULL AND w.provider_activity<>NEW.provider_activity
  OR EXISTS(SELECT 1 FROM turnkey_native_provider_replies p WHERE p.window_id=w.id AND p.provider_activity IS NOT NULL AND p.provider_activity<>NEW.provider_activity)
 THEN RAISE EXCEPTION 'resolution requires the original consumed native device window';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_device_resolution_bound BEFORE INSERT ON turnkey_oneoff_resolutions
 FOR EACH ROW EXECUTE FUNCTION turnkey_device_resolution_guard();

REVOKE ALL ON turnkey_device_request_dispositions,turnkey_native_device_windows,turnkey_native_provider_replies FROM PUBLIC;
