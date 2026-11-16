-- Administrative recovery cases over retained fixtures. Never a funds ledger.
CREATE TABLE recovery_cases (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 subject_kind text NOT NULL CHECK(subject_kind IN ('payout','sweep','cctp','receipt','webhook','solana_stream','base_stream','obligation')),subject_id uuid NOT NULL,
 reason text NOT NULL,idempotency_hash text NOT NULL,input_sha256 text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),assigned_to uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),state text NOT NULL DEFAULT 'OPEN' CHECK(state IN ('OPEN','ESCALATED','RESOLVED_FIXTURE')),
 revision bigint NOT NULL DEFAULT 0,initial_snapshot text NOT NULL,initial_sha256 text NOT NULL,
 latest_snapshot text NOT NULL,latest_sha256 text NOT NULL,resolution text,
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash)
);
CREATE TABLE recovery_case_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,case_id uuid NOT NULL,revision bigint NOT NULL,
 event_type text NOT NULL,actor_id uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,
 payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,case_id,revision),FOREIGN KEY(organization_id,case_id) REFERENCES recovery_cases(organization_id,id)
);
CREATE FUNCTION recovery_case_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' OR TG_TABLE_NAME='recovery_case_events' THEN RAISE EXCEPTION 'recovery evidence retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','revision','assigned_to','latest_snapshot','latest_sha256','resolution']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision','assigned_to','latest_snapshot','latest_sha256','resolution']) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'recovery identity/original evidence immutable; next revision required'; END IF;
 IF OLD.state='RESOLVED_FIXTURE' AND (NEW.state<>OLD.state OR NEW.resolution IS DISTINCT FROM OLD.resolution) THEN RAISE EXCEPTION 'case resolution retained; open a new case for later evidence'; END IF;
 IF (NEW.state='RESOLVED_FIXTURE')<>(NEW.resolution IS NOT NULL) THEN RAISE EXCEPTION 'case resolution state mismatch'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER recovery_case_retention BEFORE UPDATE OR DELETE ON recovery_cases FOR EACH ROW EXECUTE FUNCTION recovery_case_guard();
CREATE TRIGGER recovery_event_retention BEFORE UPDATE OR DELETE ON recovery_case_events FOR EACH ROW EXECUTE FUNCTION recovery_case_guard();
