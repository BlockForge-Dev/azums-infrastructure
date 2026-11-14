-- Development policy gates, not certified signer enforcement or real fund accounting.
CREATE TABLE financial_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),enabled boolean NOT NULL DEFAULT false,halted boolean NOT NULL DEFAULT false,
 revision bigint NOT NULL DEFAULT 1,updated_by uuid NOT NULL REFERENCES iam_users(id),updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE financial_policies (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),asset_id text NOT NULL,asset_version text NOT NULL,network_id text NOT NULL,
 revision bigint NOT NULL CHECK(revision>0),document text NOT NULL,document_sha256 text NOT NULL,expires_at bigint NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,asset_id,asset_version,revision)
);
CREATE TABLE financial_authorizations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,policy_id uuid NOT NULL,policy_revision bigint NOT NULL,policy_sha256 text NOT NULL,
 control_revision bigint NOT NULL,asset_id text NOT NULL,asset_version text NOT NULL,network_id text NOT NULL,recipient_reference text NOT NULL,
 amount_raw text NOT NULL CHECK(amount_raw~'^[1-9][0-9]*$' AND length(amount_raw)<=78),budget_day bigint NOT NULL,
 template_sha256 text NOT NULL,expires_at bigint NOT NULL,approved_by uuid NOT NULL REFERENCES iam_users(id),approval_role text NOT NULL,
 state text NOT NULL DEFAULT 'reserved' CHECK(state IN ('reserved','consumed','spent_fixture','released')),revision bigint NOT NULL DEFAULT 1,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,payout_id),
 FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id),FOREIGN KEY(organization_id,policy_id) REFERENCES financial_policies(organization_id,id)
);
CREATE INDEX financial_budget_usage ON financial_authorizations(organization_id,asset_id,asset_version,budget_day);
CREATE TABLE financial_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,authorization_id uuid NOT NULL,revision bigint NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),UNIQUE(organization_id,authorization_id,revision),
 FOREIGN KEY(organization_id,authorization_id) REFERENCES financial_authorizations(organization_id,id)
);
CREATE FUNCTION financial_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'financial evidence retained'; END IF;
 IF TG_TABLE_NAME='financial_controls' THEN
  IF NEW.organization_id<>OLD.organization_id OR NEW.revision<>OLD.revision+1 OR (OLD.enabled AND NOT NEW.enabled) THEN RAISE EXCEPTION 'policy gate cannot be downgraded'; END IF;
 ELSIF TG_TABLE_NAME='financial_authorizations' THEN
  IF (to_jsonb(NEW)-ARRAY['state','revision','updated_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision','updated_at']) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'authorization economics immutable'; END IF;
  IF NOT ((OLD.state='reserved' AND NEW.state='consumed' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='queued_fixture' AND dispatch_attempts=0))
   OR (OLD.state='reserved' AND NEW.state='released' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='expired_fixture' AND dispatch_attempts=0 AND signed_envelope IS NULL))
   OR (OLD.state='consumed' AND NEW.state='spent_fixture' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='chain_finalized_fixture' AND dispatch_attempts=1))
   OR (OLD.state='consumed' AND NEW.state='released' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='failed_confirmed_fixture' AND dispatch_attempts=1))
   OR (OLD.state='spent_fixture' AND NEW.state='consumed' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='action_required_fixture' AND dispatch_attempts=1))) THEN RAISE EXCEPTION 'authorization transition lacks canonical payout evidence'; END IF;
 ELSE RAISE EXCEPTION 'financial history immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER financial_control_guard BEFORE UPDATE OR DELETE ON financial_controls FOR EACH ROW EXECUTE FUNCTION financial_retention_guard();
CREATE TRIGGER financial_policy_guard BEFORE UPDATE OR DELETE ON financial_policies FOR EACH ROW EXECUTE FUNCTION financial_retention_guard();
CREATE TRIGGER financial_authorization_guard BEFORE UPDATE OR DELETE ON financial_authorizations FOR EACH ROW EXECUTE FUNCTION financial_retention_guard();
CREATE TRIGGER financial_event_guard BEFORE UPDATE OR DELETE ON financial_events FOR EACH ROW EXECUTE FUNCTION financial_retention_guard();
