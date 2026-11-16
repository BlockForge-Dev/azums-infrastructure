-- Local risk fixtures only. No vendor certification or legal clearance.
CREATE TABLE fixture_risk_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),
 enabled boolean NOT NULL, halted boolean NOT NULL, revision bigint NOT NULL CHECK(revision>0),
 max_age_seconds bigint NOT NULL CHECK(max_age_seconds BETWEEN 10 AND 86400),
 allowed_country_codes text[] NOT NULL CHECK(cardinality(allowed_country_codes) BETWEEN 1 AND 50)
);
CREATE TABLE fixture_risk_cases (
 sequence bigserial UNIQUE NOT NULL,id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 subject_type text NOT NULL CHECK(subject_type IN ('merchant','signer','wallet','recipient')),
 subject_ref text NOT NULL CHECK(length(subject_ref) BETWEEN 1 AND 80),network_id text NOT NULL,
 context text NOT NULL,scenario text NOT NULL,
 outcome text NOT NULL CHECK(outcome IN ('clear_fixture','review','blocked','unavailable')),
 evidence text NOT NULL,evidence_sha256 text NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),
 request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id)
);
CREATE INDEX fixture_risk_latest ON fixture_risk_cases(organization_id,subject_type,subject_ref,network_id,sequence DESC);
CREATE TABLE fixture_risk_reviews (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,case_id uuid NOT NULL,
 disposition text NOT NULL CHECK(disposition IN ('clear_fixture','hold')),reason_code text NOT NULL CHECK(reason_code IN ('fixture_false_positive','fixture_hold')),
 reviewed_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,case_id),FOREIGN KEY(organization_id,case_id) REFERENCES fixture_risk_cases(organization_id,id)
);
CREATE TABLE fixture_risk_authorizations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,
 template_sha256 text NOT NULL,snapshot text NOT NULL,snapshot_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
CREATE FUNCTION fixture_risk_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_TABLE_NAME='fixture_risk_controls' AND TG_OP='UPDATE' THEN
  IF NEW.organization_id<>OLD.organization_id OR NEW.revision<>OLD.revision+1 OR (OLD.enabled AND NOT NEW.enabled) THEN RAISE EXCEPTION 'risk control downgrade or revision invalid'; END IF;
  RETURN NEW;
 END IF;
 RAISE EXCEPTION 'risk evidence retained and immutable';
END; $$;
CREATE TRIGGER fixture_risk_controls_guard BEFORE UPDATE OR DELETE ON fixture_risk_controls FOR EACH ROW EXECUTE FUNCTION fixture_risk_guard();
CREATE TRIGGER fixture_risk_cases_guard BEFORE UPDATE OR DELETE ON fixture_risk_cases FOR EACH ROW EXECUTE FUNCTION fixture_risk_guard();
CREATE TRIGGER fixture_risk_reviews_guard BEFORE UPDATE OR DELETE ON fixture_risk_reviews FOR EACH ROW EXECUTE FUNCTION fixture_risk_guard();
CREATE TRIGGER fixture_risk_authorizations_guard BEFORE UPDATE OR DELETE ON fixture_risk_authorizations FOR EACH ROW EXECUTE FUNCTION fixture_risk_guard();
