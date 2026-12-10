-- Local proposal. Old guard, approvals, preparations and results stay intact.
-- Preparations are NOT provider creation attempts. One global reservation
-- remains enforced by turnkey_native_one_consumed_attempt across every window.
CREATE TABLE turnkey_native_setup_sessions (
 id uuid PRIMARY KEY,
 attempt_id uuid NOT NULL UNIQUE REFERENCES turnkey_oneoff_creations(id),
 founder_decision_sha256 text NOT NULL CHECK(founder_decision_sha256 ~ '^[a-f0-9]{64}$'),
 reviewed_policy_sha256 text NOT NULL CHECK(reviewed_policy_sha256 ~ '^[a-f0-9]{64}$'),
 maximum_preparations smallint NOT NULL CHECK(maximum_preparations BETWEEN 1 AND 3),
 issued_epoch bigint NOT NULL,
 expires_epoch bigint NOT NULL CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=1800),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE turnkey_native_setup_preparations (
 id uuid PRIMARY KEY,
 session_id uuid NOT NULL REFERENCES turnkey_native_setup_sessions(id),
 ordinal smallint NOT NULL CHECK(ordinal BETWEEN 1 AND 3),
 window_id uuid NOT NULL UNIQUE,
 disposition_id uuid NOT NULL UNIQUE,
 issued_epoch bigint NOT NULL,
 expires_epoch bigint NOT NULL CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(session_id,ordinal)
);
ALTER TABLE turnkey_device_request_dispositions ADD COLUMN setup_session_id uuid REFERENCES turnkey_native_setup_sessions(id);
ALTER TABLE turnkey_native_device_windows ADD COLUMN setup_session_id uuid REFERENCES turnkey_native_setup_sessions(id);

CREATE FUNCTION turnkey_native_setup_session_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE g turnkey_oneoff_creations; w turnkey_native_device_windows; stamp bigint;
BEGIN
 IF TG_OP<>'INSERT' THEN RAISE EXCEPTION 'setup sessions are append only';END IF;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=NEW.attempt_id FOR UPDATE;
 SELECT * INTO STRICT w FROM turnkey_native_device_windows WHERE id='f304f991-ba19-400b-85e6-334f6a06808c';
 stamp=floor(extract(epoch FROM clock_timestamp()));
 IF g.id<>'314db30e-3943-47f9-9409-8db7f479451b'
 OR g.state<>'unknown' OR g.closed_at IS NULL OR g.dispatch_attempts<>1 OR g.provider_activity IS NOT NULL OR g.provider_child IS NOT NULL
 OR w.attempt_id<>g.id OR w.enrollment_id<>'9742feda-e642-423e-b492-e6fbecb075f3'
 OR w.organization_id<>'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8' OR w.owner_id<>'163af4f1-ed18-4aad-ba8f-a791e2464c2e'
 OR w.provider_parent<>'60d45888-5f74-48f4-bfcf-104c6ff09050'
 OR NEW.founder_decision_sha256=w.founder_decision_sha256
 OR NEW.reviewed_policy_sha256=(SELECT reviewed_policy_sha256 FROM turnkey_device_request_dispositions WHERE id=w.disposition_id)
 OR NEW.issued_epoch>stamp OR stamp-NEW.issued_epoch>30 OR NEW.expires_epoch<=stamp+360
 OR (SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id=g.id)<>2
 OR EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE attempt_id=g.id AND
   (state<>'expired' OR closed_at IS NULL OR dispatch_attempts<>0 OR reserved_at IS NOT NULL OR dispatch_started_at IS NOT NULL OR provider_activity IS NOT NULL))
 OR EXISTS(SELECT 1 FROM turnkey_native_provider_replies p JOIN turnkey_native_device_windows n ON n.id=p.window_id WHERE n.attempt_id=g.id)
 OR EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE attempt_id=g.id)
 OR EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=g.organization_id)
 THEN RAISE EXCEPTION 'a new bounded session requires both original preparations closed and never reserved';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_setup_session_bound BEFORE INSERT OR UPDATE OR DELETE ON turnkey_native_setup_sessions
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_setup_session_guard();

CREATE FUNCTION turnkey_native_setup_preparation_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s turnkey_native_setup_sessions; p turnkey_native_setup_preparations; g turnkey_oneoff_creations; n integer; stamp bigint;
BEGIN
 IF TG_OP<>'INSERT' THEN RAISE EXCEPTION 'setup preparations are append only';END IF;
 SELECT * INTO STRICT s FROM turnkey_native_setup_sessions WHERE id=NEW.session_id;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=s.attempt_id FOR UPDATE;
 stamp=floor(extract(epoch FROM clock_timestamp()));
 SELECT count(*) INTO n FROM turnkey_native_setup_preparations WHERE session_id=s.id;
 IF NEW.ordinal<>n+1 OR NEW.ordinal>s.maximum_preparations
 OR NEW.issued_epoch<s.issued_epoch OR NEW.issued_epoch>stamp OR stamp-NEW.issued_epoch>30
 OR NEW.expires_epoch>s.expires_epoch OR NEW.expires_epoch<=stamp+360
 OR g.state<>'unknown' OR g.closed_at IS NULL OR g.dispatch_attempts<>1 OR g.provider_activity IS NOT NULL OR g.provider_child IS NOT NULL
 OR EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE attempt_id=g.id AND
   (dispatch_attempts<>0 OR reserved_at IS NOT NULL OR dispatch_started_at IS NOT NULL OR provider_activity IS NOT NULL))
 OR EXISTS(SELECT 1 FROM turnkey_native_provider_replies r JOIN turnkey_native_device_windows w ON w.id=r.window_id WHERE w.attempt_id=g.id)
 OR EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE attempt_id=g.id)
 THEN RAISE EXCEPTION 'bounded unused preparation admission failed; consumed or uncertain results cannot retry';END IF;
 FOR p IN SELECT * FROM turnkey_native_setup_preparations WHERE session_id=s.id LOOP
   IF EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE id=p.window_id) THEN
     IF NOT EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE id=p.window_id AND state='expired' AND closed_at IS NOT NULL
       AND dispatch_attempts=0 AND reserved_at IS NULL AND dispatch_started_at IS NULL AND provider_activity IS NULL)
     THEN RAISE EXCEPTION 'an existing preparation must be conclusively closed unused';END IF;
   ELSIF p.expires_epoch>stamp OR EXISTS(SELECT 1 FROM turnkey_device_request_dispositions WHERE id=p.disposition_id) THEN
     RAISE EXCEPTION 'incomplete preparation stays held until expiry with no partial disposition';
   END IF;
 END LOOP;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_setup_preparation_bound BEFORE INSERT OR UPDATE OR DELETE ON turnkey_native_setup_preparations
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_setup_preparation_guard();

-- Existing NULL historical columns preserve their original authority. New
-- mappings are filled by a guarded BEFORE INSERT, never trusted from callers.
DROP INDEX turnkey_device_disposition_original_slot;
CREATE UNIQUE INDEX turnkey_device_disposition_original_slot ON turnkey_device_request_dispositions(attempt_id)
 WHERE id<>'2f9b4852-0156-4c24-b3a0-b773225341e8' AND setup_session_id IS NULL;
DROP INDEX turnkey_native_window_original_slot;
CREATE UNIQUE INDEX turnkey_native_window_original_slot ON turnkey_native_device_windows(attempt_id)
 WHERE id<>'f304f991-ba19-400b-85e6-334f6a06808c' AND setup_session_id IS NULL;

CREATE FUNCTION turnkey_native_setup_disposition_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE p turnkey_native_setup_preparations; s turnkey_native_setup_sessions; stamp bigint;
BEGIN
 IF NEW.setup_session_id IS NOT NULL THEN RAISE EXCEPTION 'session binding is assigned by admission only';END IF;
 SELECT * INTO p FROM turnkey_native_setup_preparations WHERE disposition_id=NEW.id;
 IF NOT FOUND THEN RETURN NEW;END IF;
 SELECT * INTO STRICT s FROM turnkey_native_setup_sessions WHERE id=p.session_id;
 PERFORM 1 FROM turnkey_oneoff_creations WHERE id=s.attempt_id FOR UPDATE;
 stamp=floor(extract(epoch FROM clock_timestamp()));
 IF NEW.attempt_id<>s.attempt_id OR NEW.founder_decision_sha256<>s.founder_decision_sha256 OR NEW.reviewed_policy_sha256<>s.reviewed_policy_sha256
 OR NEW.issued_epoch<p.issued_epoch OR NEW.expires_epoch>p.expires_epoch OR p.expires_epoch<=stamp+360
 OR NEW.observed_epoch<p.issued_epoch OR NEW.provider_epoch<NEW.observed_epoch-300
 OR p.ordinal<>(SELECT max(ordinal) FROM turnkey_native_setup_preparations WHERE session_id=s.id)
 OR EXISTS(SELECT 1 FROM turnkey_native_device_windows WHERE attempt_id=s.attempt_id AND dispatch_attempts<>0)
 THEN RAISE EXCEPTION 'fresh exact latest preparation and complete provider evidence required';END IF;
 NEW.setup_session_id=s.id;
 RETURN NEW;
END $$;
CREATE TRIGGER aa_turnkey_native_setup_disposition BEFORE INSERT ON turnkey_device_request_dispositions
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_setup_disposition_guard();

CREATE FUNCTION turnkey_native_setup_window_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE p turnkey_native_setup_preparations; s turnkey_native_setup_sessions; w turnkey_native_device_windows;
BEGIN
 IF NEW.setup_session_id IS NOT NULL THEN RAISE EXCEPTION 'window session binding is assigned by admission only';END IF;
 SELECT * INTO p FROM turnkey_native_setup_preparations WHERE window_id=NEW.id;
 IF NOT FOUND THEN RETURN NEW;END IF;
 SELECT * INTO STRICT s FROM turnkey_native_setup_sessions WHERE id=p.session_id;
 SELECT * INTO STRICT w FROM turnkey_native_device_windows WHERE id='f304f991-ba19-400b-85e6-334f6a06808c';
 IF NEW.disposition_id<>p.disposition_id OR NEW.attempt_id<>s.attempt_id OR NEW.founder_decision_sha256<>s.founder_decision_sha256
 OR NEW.issued_epoch<p.issued_epoch OR NEW.expires_epoch>p.expires_epoch
 OR p.ordinal<>(SELECT max(ordinal) FROM turnkey_native_setup_preparations WHERE session_id=s.id)
 OR NEW.enrollment_id<>w.enrollment_id OR NEW.organization_id<>w.organization_id OR NEW.owner_id<>w.owner_id
 OR NEW.provider_parent<>w.provider_parent OR NEW.native_origin<>w.native_origin OR NEW.intent_sha256<>w.intent_sha256
 OR NEW.registration_sha256<>w.registration_sha256 OR NEW.root_credential_sha256<>w.root_credential_sha256
 OR NEW.transport_evidence_sha256<>w.transport_evidence_sha256
 OR (SELECT setup_session_id FROM turnkey_device_request_dispositions WHERE id=NEW.disposition_id) IS DISTINCT FROM s.id
 THEN RAISE EXCEPTION 'exact retained customer key, intent and current setup mapping required';END IF;
 NEW.setup_session_id=s.id;
 RETURN NEW;
END $$;
CREATE TRIGGER aa_turnkey_native_setup_window BEFORE INSERT ON turnkey_native_device_windows
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_setup_window_guard();
REVOKE ALL ON turnkey_native_setup_sessions,turnkey_native_setup_preparations FROM PUBLIC;
