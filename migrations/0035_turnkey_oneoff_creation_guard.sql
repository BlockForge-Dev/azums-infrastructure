-- Operator-only evidence and a single dispatch fence. No provider credential,
-- policy grant, customer signing authority or financial mutation is added.
CREATE TABLE turnkey_oneoff_creations (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL UNIQUE REFERENCES organizations(id),
 owner_id uuid NOT NULL REFERENCES iam_users(id),
 environment text NOT NULL DEFAULT 'staging' CHECK(environment='staging'),
 provider_parent uuid NOT NULL,
 activity_type text NOT NULL CHECK(activity_type='ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'),
 child_name text NOT NULL UNIQUE,
 intent_document text NOT NULL,
 intent_sha256 text NOT NULL CHECK(intent_sha256 ~ '^[a-f0-9]{64}$'),
 before_child_ids jsonb NOT NULL CHECK(jsonb_typeof(before_child_ids)='array'),
 before_sha256 text NOT NULL CHECK(before_sha256 ~ '^[a-f0-9]{64}$'),
 armed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 expires_at timestamptz NOT NULL,
 state text NOT NULL DEFAULT 'prepared' CHECK(state IN ('prepared','reserved','unknown','completed','failed','expired')),
 dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts BETWEEN 0 AND 1),
 reserved_at timestamptz,
 closed_at timestamptz,
 provider_activity uuid UNIQUE,
 provider_child uuid UNIQUE,
 result_sha256 text CHECK(result_sha256 ~ '^[a-f0-9]{64}$'),
 closure_sha256 text CHECK(closure_sha256 ~ '^[a-f0-9]{64}$'),
 CHECK(expires_at>armed_at AND expires_at<=armed_at+interval '15 minutes'),
 CHECK((dispatch_attempts=1)=(reserved_at IS NOT NULL)),
 CHECK(state NOT IN ('completed','failed','unknown') OR dispatch_attempts=1),
 CHECK(state<>'completed' OR (provider_activity IS NOT NULL AND provider_child IS NOT NULL AND result_sha256 IS NOT NULL AND closure_sha256 IS NOT NULL AND closed_at IS NOT NULL)),
 CHECK(state IN ('prepared','reserved') OR closed_at IS NOT NULL)
);
CREATE TABLE turnkey_oneoff_events (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 attempt_id uuid NOT NULL REFERENCES turnkey_oneoff_creations(id),
 event text NOT NULL CHECK(event IN ('armed','reserved','unknown','completed','failed','expired')),
 evidence_sha256 text NOT NULL CHECK(evidence_sha256 ~ '^[a-f0-9]{64}$'),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE FUNCTION guard_turnkey_oneoff_update() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'one-off evidence cannot be deleted'; END IF;
 IF NEW.id IS DISTINCT FROM OLD.id OR NEW.organization_id IS DISTINCT FROM OLD.organization_id
 OR NEW.owner_id IS DISTINCT FROM OLD.owner_id OR NEW.environment IS DISTINCT FROM OLD.environment
 OR NEW.provider_parent IS DISTINCT FROM OLD.provider_parent OR NEW.activity_type IS DISTINCT FROM OLD.activity_type
 OR NEW.child_name IS DISTINCT FROM OLD.child_name OR NEW.intent_document IS DISTINCT FROM OLD.intent_document
 OR NEW.intent_sha256 IS DISTINCT FROM OLD.intent_sha256 OR NEW.before_child_ids IS DISTINCT FROM OLD.before_child_ids
 OR NEW.before_sha256 IS DISTINCT FROM OLD.before_sha256 OR NEW.armed_at IS DISTINCT FROM OLD.armed_at
 OR NEW.expires_at IS DISTINCT FROM OLD.expires_at THEN RAISE EXCEPTION 'one-off authority is immutable'; END IF;
 IF OLD.state NOT IN ('prepared','reserved') THEN RAISE EXCEPTION 'closed attempt cannot reopen'; END IF;
 IF OLD.state='prepared' AND NOT (
   (NEW.state='reserved' AND OLD.dispatch_attempts=0 AND NEW.dispatch_attempts=1 AND NEW.reserved_at IS NOT NULL AND clock_timestamp()>=OLD.armed_at AND clock_timestamp()<OLD.expires_at)
   OR (NEW.state='expired' AND NEW.dispatch_attempts=0 AND NEW.reserved_at IS NULL)
 ) THEN RAISE EXCEPTION 'one original reservation only'; END IF;
 IF OLD.state='reserved' AND (
   NEW.state NOT IN ('unknown','completed','failed','expired') OR NEW.dispatch_attempts<>1
   OR NEW.reserved_at IS DISTINCT FROM OLD.reserved_at
 ) THEN RAISE EXCEPTION 'reserved attempt must close without retry'; END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER turnkey_oneoff_immutable BEFORE UPDATE OR DELETE ON turnkey_oneoff_creations FOR EACH ROW EXECUTE FUNCTION guard_turnkey_oneoff_update();
CREATE FUNCTION guard_turnkey_oneoff_event() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'one-off event evidence is append-only'; END $$;
CREATE TRIGGER turnkey_oneoff_events_immutable BEFORE UPDATE OR DELETE ON turnkey_oneoff_events FOR EACH ROW EXECUTE FUNCTION guard_turnkey_oneoff_event();
