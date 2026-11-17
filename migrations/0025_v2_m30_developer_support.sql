-- Tenant-owned support metadata only. No staff impersonation or financial authority.
CREATE TABLE support_requests (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 subject_kind text NOT NULL CHECK(subject_kind IN ('wallet','order','payout','sweep','invoice','recovery')),subject_id uuid NOT NULL,
 category text NOT NULL CHECK(category IN ('integration','unknown_status','billing_question','evidence_mismatch','other')),
 description text NOT NULL CHECK(length(description) BETWEEN 1 AND 240),
 original_snapshot text NOT NULL,original_sha256 text NOT NULL,idempotency_hash text NOT NULL,input_sha256 text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 state text NOT NULL DEFAULT 'OPEN' CHECK(state IN ('OPEN','WAITING_CUSTOMER','CLOSED')),revision bigint NOT NULL DEFAULT 0,
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash)
);
CREATE TABLE support_grants (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,case_id uuid NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),expires_at timestamptz NOT NULL,
 revoked_at timestamptz,package_document text NOT NULL,package_sha256 text NOT NULL,request_id uuid NOT NULL,
 FOREIGN KEY(organization_id,case_id) REFERENCES support_requests(organization_id,id),UNIQUE(organization_id,id),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '1 hour')
);
CREATE TABLE support_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,case_id uuid NOT NULL,event_type text NOT NULL,
 actor_id uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,document text NOT NULL,document_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),FOREIGN KEY(organization_id,case_id) REFERENCES support_requests(organization_id,id)
);
CREATE FUNCTION support_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' OR TG_TABLE_NAME='support_events' THEN RAISE EXCEPTION 'support evidence retained'; END IF;
 IF TG_TABLE_NAME='support_requests' THEN
  IF (to_jsonb(NEW)-ARRAY['state','revision']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision']) OR NEW.revision<>OLD.revision+1 OR OLD.state='CLOSED' THEN RAISE EXCEPTION 'support identity and original snapshot retained; next revision required'; END IF;
 ELSE
  IF (to_jsonb(NEW)-'revoked_at') IS DISTINCT FROM (to_jsonb(OLD)-'revoked_at') OR OLD.revoked_at IS NOT NULL OR NEW.revoked_at IS NULL THEN RAISE EXCEPTION 'consent scope immutable; revocation is terminal'; END IF;
 END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER support_request_retention BEFORE UPDATE OR DELETE ON support_requests FOR EACH ROW EXECUTE FUNCTION support_retention_guard();
CREATE TRIGGER support_grant_retention BEFORE UPDATE OR DELETE ON support_grants FOR EACH ROW EXECUTE FUNCTION support_retention_guard();
CREATE TRIGGER support_event_retention BEFORE UPDATE OR DELETE ON support_events FOR EACH ROW EXECUTE FUNCTION support_retention_guard();
