-- Approved RSG-01 scope: explicit staff restrictions, never signing authority.
-- No user is granted permission and no organization is restricted by migration.
ALTER TABLE iam_sessions ADD COLUMN staff_mfa_verified_at timestamptz;
ALTER TABLE iam_sessions ADD CONSTRAINT staff_mfa_time_bound CHECK(staff_mfa_verified_at IS NULL OR (audience='staff' AND mfa_verified));
CREATE TABLE iam_staff_restriction_grants (
 id uuid PRIMARY KEY,user_id uuid NOT NULL REFERENCES iam_users(id),granted boolean NOT NULL,
 operator_reference text NOT NULL CHECK(length(operator_reference) BETWEEN 8 AND 120),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX staff_restriction_grant_current ON iam_staff_restriction_grants(user_id,recorded_at DESC,id DESC);
CREATE TRIGGER staff_restriction_grant_retained BEFORE UPDATE OR DELETE ON iam_staff_restriction_grants FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE organization_restriction_history (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),
 revision bigint NOT NULL CHECK(revision>0),previous_revision bigint NOT NULL CHECK(previous_revision=revision-1),
 previous_state text NOT NULL CHECK(previous_state IN ('active','under_review','restricted','suspended','reinstated')),
 state text NOT NULL CHECK(state IN ('active','under_review','restricted','suspended','reinstated')),
 reason text NOT NULL CHECK(length(reason) BETWEEN 20 AND 2000),
 case_reference text NOT NULL CHECK(length(case_reference) BETWEEN 8 AND 120),
 created_by uuid NOT NULL REFERENCES iam_users(id),staff_session_id uuid NOT NULL,
 idempotency_hash text NOT NULL CHECK(idempotency_hash ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 result_document text NOT NULL CHECK(jsonb_typeof(result_document::jsonb)='object'),
 result_sha256 text NOT NULL CHECK(result_sha256 ~ '^[a-f0-9]{64}$'),
 CHECK(result_sha256=encode(sha256(convert_to(result_document,'UTF8')),'hex')),
 request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,revision),UNIQUE(organization_id,created_by,idempotency_hash)
);
CREATE TRIGGER organization_restriction_retained BEFORE UPDATE OR DELETE ON organization_restriction_history FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE INDEX organization_restriction_current ON organization_restriction_history(organization_id,revision DESC);
CREATE FUNCTION organization_restriction_commit_evidence() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE latest text; status text;
BEGIN
 IF (encode(sha256(convert_to(NEW.result_document,'UTF8')),'hex')=NEW.result_sha256
 AND (NEW.result_document::jsonb->>'id')=NEW.id::text
 AND (NEW.result_document::jsonb->>'organization_id')=NEW.organization_id::text
 AND (NEW.result_document::jsonb->>'revision')=NEW.revision::text
 AND (NEW.result_document::jsonb->>'state')=NEW.state
 AND NEW.result_document::jsonb->'accepted'='true'::jsonb
 AND NEW.result_document::jsonb->'customer_signing_authority_granted'='false'::jsonb
 AND NEW.result_document::jsonb->'real_money_enabled'='false'::jsonb
 AND EXISTS(SELECT 1 FROM iam_audit a WHERE a.organization_id=NEW.organization_id AND a.actor_id=NEW.created_by AND a.object_id=NEW.id AND a.request_id=NEW.request_id AND a.action='staff.organization_restriction_changed')) IS NOT TRUE
 THEN RAISE EXCEPTION 'restriction result and attributed audit must commit together';END IF;
 SELECT h.state INTO latest FROM organization_restriction_history h WHERE h.organization_id=NEW.organization_id ORDER BY h.revision DESC LIMIT 1;
 SELECT o.status INTO status FROM organizations o WHERE o.id=NEW.organization_id;
 IF status<>(CASE WHEN latest IN ('active','reinstated') THEN 'active' ELSE 'suspended' END)
 THEN RAISE EXCEPTION 'restriction and operational status must commit together';END IF;
 RETURN NULL;
END;$$;
CREATE CONSTRAINT TRIGGER organization_restriction_commit_evidence AFTER INSERT ON organization_restriction_history DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION organization_restriction_commit_evidence();
CREATE VIEW organization_financial_admission AS
 SELECT o.id,(o.status='active' AND COALESCE((SELECT h.state IN ('active','reinstated') FROM organization_restriction_history h WHERE h.organization_id=o.id ORDER BY h.revision DESC LIMIT 1),true)) AS allowed
 FROM organizations o;
