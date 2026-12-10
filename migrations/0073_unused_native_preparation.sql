-- Local proposal. One replacement of the exact never-reserved preparation.
-- Original rows, timestamps, counters, registration and unknown history remain.
CREATE TABLE turnkey_native_unused_preparation_reviews (
 id uuid PRIMARY KEY CHECK(id='49c1060f-197f-4b65-8f83-f47453be49a1'),
 attempt_id uuid NOT NULL UNIQUE REFERENCES turnkey_oneoff_creations(id),
 previous_window_id uuid NOT NULL UNIQUE REFERENCES turnkey_native_device_windows(id),
 replacement_window_id uuid NOT NULL UNIQUE,
 replacement_disposition_id uuid NOT NULL UNIQUE,
 founder_decision_sha256 text NOT NULL CHECK(founder_decision_sha256 ~ '^[a-f0-9]{64}$'),
 reviewed_policy_sha256 text NOT NULL CHECK(reviewed_policy_sha256 ~ '^[a-f0-9]{64}$'),
 issued_epoch bigint NOT NULL,
 expires_epoch bigint NOT NULL CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=900),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE FUNCTION turnkey_native_unused_preparation_review_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w turnkey_native_device_windows; g turnkey_oneoff_creations; stamp bigint;
BEGIN
 IF TG_OP<>'INSERT' THEN RAISE EXCEPTION 'unused preparation reviews are append only';END IF;
 SELECT * INTO STRICT g FROM turnkey_oneoff_creations WHERE id=NEW.attempt_id FOR UPDATE;
 SELECT * INTO STRICT w FROM turnkey_native_device_windows WHERE id=NEW.previous_window_id;
 stamp=floor(extract(epoch FROM clock_timestamp()));
 IF NEW.attempt_id<>'314db30e-3943-47f9-9409-8db7f479451b'
 OR NEW.previous_window_id<>'e285f262-5e19-464c-a2d4-526b01feec1c'
 OR NEW.replacement_window_id<>'f304f991-ba19-400b-85e6-334f6a06808c'
 OR NEW.replacement_disposition_id<>'2f9b4852-0156-4c24-b3a0-b773225341e8'
 OR w.attempt_id<>g.id OR w.disposition_id<>'fc85b43d-2f09-41c6-81a1-3f32c36a43ca'
 OR w.enrollment_id<>'9742feda-e642-423e-b492-e6fbecb075f3'
 OR w.organization_id<>'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
 OR w.owner_id<>'163af4f1-ed18-4aad-ba8f-a791e2464c2e'
 OR w.provider_parent<>'60d45888-5f74-48f4-bfcf-104c6ff09050'
 OR NEW.founder_decision_sha256=w.founder_decision_sha256
 OR NEW.reviewed_policy_sha256=(SELECT reviewed_policy_sha256 FROM turnkey_device_request_dispositions WHERE id=w.disposition_id)
 OR w.state<>'expired' OR w.closed_at IS NULL OR w.dispatch_attempts<>0
 OR w.reserved_at IS NOT NULL OR w.dispatch_started_at IS NOT NULL OR w.provider_activity IS NOT NULL
 OR w.expires_epoch>stamp OR g.state<>'unknown' OR g.closed_at IS NULL OR g.dispatch_attempts<>1
 OR g.provider_activity IS NOT NULL OR g.provider_child IS NOT NULL
 OR NEW.issued_epoch>stamp OR stamp-NEW.issued_epoch>30 OR NEW.expires_epoch<=stamp+360
 OR (SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id=g.id)<>1
 OR (SELECT count(*) FROM turnkey_device_request_dispositions WHERE attempt_id=g.id)<>1
 OR EXISTS(SELECT 1 FROM turnkey_native_provider_replies WHERE window_id=w.id)
 OR EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE attempt_id=g.id)
 OR EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=g.organization_id)
 THEN RAISE EXCEPTION 'only the exact closed never-reserved preparation may be replaced once';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_unused_review_bound BEFORE INSERT OR UPDATE OR DELETE ON turnkey_native_unused_preparation_reviews
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_unused_preparation_review_guard();

-- Keep one ordinary slot and exactly one named, separately reviewed replacement.
-- The reservation index enforces ONE financial attempt across both slots.
ALTER TABLE turnkey_device_request_dispositions DROP CONSTRAINT turnkey_device_request_dispositions_attempt_id_key;
CREATE UNIQUE INDEX turnkey_device_disposition_original_slot ON turnkey_device_request_dispositions(attempt_id)
 WHERE id<>'2f9b4852-0156-4c24-b3a0-b773225341e8';
ALTER TABLE turnkey_native_device_windows DROP CONSTRAINT turnkey_native_device_windows_attempt_id_key;
CREATE UNIQUE INDEX turnkey_native_window_original_slot ON turnkey_native_device_windows(attempt_id)
 WHERE id<>'f304f991-ba19-400b-85e6-334f6a06808c';
CREATE UNIQUE INDEX turnkey_native_one_consumed_attempt ON turnkey_native_device_windows(attempt_id)
 WHERE dispatch_attempts=1;

CREATE FUNCTION turnkey_native_unused_disposition_admission() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE r turnkey_native_unused_preparation_reviews; w turnkey_native_device_windows; stamp bigint;
BEGIN
 IF NEW.id<>'2f9b4852-0156-4c24-b3a0-b773225341e8' THEN RETURN NEW;END IF;
 SELECT * INTO STRICT r FROM turnkey_native_unused_preparation_reviews WHERE replacement_disposition_id=NEW.id;
 SELECT * INTO STRICT w FROM turnkey_native_device_windows WHERE id=r.previous_window_id;
 stamp=floor(extract(epoch FROM clock_timestamp()));
 IF NEW.attempt_id<>r.attempt_id OR NEW.founder_decision_sha256<>r.founder_decision_sha256
 OR NEW.reviewed_policy_sha256<>r.reviewed_policy_sha256
 OR NEW.issued_epoch<r.issued_epoch OR NEW.expires_epoch>r.expires_epoch OR r.expires_epoch<=stamp+360
 OR w.state<>'expired' OR w.closed_at IS NULL OR w.dispatch_attempts<>0
 OR w.reserved_at IS NOT NULL OR w.dispatch_started_at IS NOT NULL OR w.provider_activity IS NOT NULL
 OR NEW.provider_epoch<=w.issued_epoch+3901 OR stamp<=w.issued_epoch+3901
 OR EXISTS(SELECT 1 FROM turnkey_native_provider_replies WHERE window_id=w.id)
 THEN RAISE EXCEPTION 'fresh complete evidence must also clear the unused request timestamp';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_unused_disposition_bound BEFORE INSERT ON turnkey_device_request_dispositions
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_unused_disposition_admission();

CREATE FUNCTION turnkey_native_unused_window_admission() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE r turnkey_native_unused_preparation_reviews; w turnkey_native_device_windows;
BEGIN
 IF NEW.id<>'f304f991-ba19-400b-85e6-334f6a06808c' THEN
  IF NEW.disposition_id='2f9b4852-0156-4c24-b3a0-b773225341e8' THEN RAISE EXCEPTION 'replacement disposition has one exact window';END IF;
  RETURN NEW;
 END IF;
 SELECT * INTO STRICT r FROM turnkey_native_unused_preparation_reviews WHERE replacement_window_id=NEW.id;
 SELECT * INTO STRICT w FROM turnkey_native_device_windows WHERE id=r.previous_window_id;
 IF NEW.disposition_id<>r.replacement_disposition_id OR NEW.attempt_id<>r.attempt_id
 OR NEW.founder_decision_sha256<>r.founder_decision_sha256
 OR NEW.issued_epoch<r.issued_epoch OR NEW.expires_epoch>r.expires_epoch
 OR NEW.enrollment_id<>w.enrollment_id OR NEW.organization_id<>w.organization_id OR NEW.owner_id<>w.owner_id
 OR NEW.provider_parent<>w.provider_parent OR NEW.native_origin<>w.native_origin OR NEW.intent_sha256<>w.intent_sha256
 OR NEW.registration_sha256<>w.registration_sha256 OR NEW.root_credential_sha256<>w.root_credential_sha256
 OR NEW.transport_evidence_sha256<>w.transport_evidence_sha256
 OR w.state<>'expired' OR w.closed_at IS NULL OR w.dispatch_attempts<>0
 OR w.reserved_at IS NOT NULL OR w.dispatch_started_at IS NOT NULL OR w.provider_activity IS NOT NULL
 OR EXISTS(SELECT 1 FROM turnkey_native_provider_replies WHERE window_id=w.id)
 THEN RAISE EXCEPTION 'replacement retains the same customer, key, intent and one creation limit';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_native_unused_window_bound BEFORE INSERT ON turnkey_native_device_windows
 FOR EACH ROW EXECUTE FUNCTION turnkey_native_unused_window_admission();
REVOKE ALL ON turnkey_native_unused_preparation_reviews FROM PUBLIC;
