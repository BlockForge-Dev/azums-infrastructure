-- Separate modeled company fee obligations. No native SOL balance or transfer claim.
CREATE TABLE sponsor_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),halted boolean NOT NULL DEFAULT true,revision bigint NOT NULL DEFAULT 1,
 updated_by uuid NOT NULL REFERENCES iam_users(id),updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE sponsor_policies (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),revision bigint NOT NULL CHECK(revision>0),
 document text NOT NULL,document_sha256 text NOT NULL,expires_at bigint NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,revision)
);
CREATE TABLE sponsor_requests (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,quote_scenario text NOT NULL CHECK(quote_scenario IN ('standard','fee_spike','rent_required','quote_unavailable')),
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
CREATE TABLE sponsor_reservations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,request_id uuid NOT NULL,policy_id uuid NOT NULL,policy_revision bigint NOT NULL,policy_sha256 text NOT NULL,
 control_revision bigint NOT NULL,fee_payer_public_key text NOT NULL,grant_payload text NOT NULL,grant_sha256 text NOT NULL,budget_day bigint NOT NULL,expires_at bigint NOT NULL,
 fee_ceiling_lamports bigint NOT NULL CHECK(fee_ceiling_lamports BETWEEN 5000 AND 1000000),rent_ceiling_lamports bigint NOT NULL DEFAULT 0 CHECK(rent_ceiling_lamports=0),
 modeled_fee_spent_lamports bigint NOT NULL DEFAULT 0 CHECK(modeled_fee_spent_lamports BETWEEN 0 AND fee_ceiling_lamports),modeled_rent_spent_lamports bigint NOT NULL DEFAULT 0 CHECK(modeled_rent_spent_lamports=0),
 state text NOT NULL DEFAULT 'reserved' CHECK(state IN ('reserved','consumed','spent_fixture','released')),revision bigint NOT NULL DEFAULT 1,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id),
 FOREIGN KEY(organization_id,request_id) REFERENCES sponsor_requests(organization_id,id),FOREIGN KEY(organization_id,policy_id) REFERENCES sponsor_policies(organization_id,id),
 CHECK(state='spent_fixture' OR modeled_fee_spent_lamports=0)
);
CREATE INDEX sponsor_budget_usage ON sponsor_reservations(organization_id,budget_day);
CREATE TABLE sponsor_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,reservation_id uuid NOT NULL,revision bigint NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,reservation_id,revision),FOREIGN KEY(organization_id,reservation_id) REFERENCES sponsor_reservations(organization_id,id)
);
CREATE FUNCTION sponsor_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'sponsor evidence retained'; END IF;
 IF TG_TABLE_NAME='sponsor_controls' THEN
  IF NEW.organization_id<>OLD.organization_id OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'sponsor control revision required'; END IF;
 ELSIF TG_TABLE_NAME='sponsor_reservations' THEN
  IF (to_jsonb(NEW)-ARRAY['state','revision','modeled_fee_spent_lamports','modeled_rent_spent_lamports','updated_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision','modeled_fee_spent_lamports','modeled_rent_spent_lamports','updated_at']) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'sponsor liability immutable'; END IF;
  IF NOT ((OLD.state='reserved' AND NEW.state='consumed' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='queued_fixture' AND dispatch_attempts=0))
   OR (OLD.state='reserved' AND NEW.state='released' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='expired_fixture' AND dispatch_attempts=0 AND signed_envelope IS NULL))
   OR (OLD.state='consumed' AND NEW.state='spent_fixture' AND NEW.modeled_fee_spent_lamports=5000 AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state IN ('chain_finalized_fixture','failed_confirmed_fixture') AND dispatch_attempts=1))
   OR (OLD.state='spent_fixture' AND NEW.state='consumed' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='action_required_fixture' AND dispatch_attempts=1))) THEN RAISE EXCEPTION 'sponsor transition requires canonical payout evidence'; END IF;
 ELSE RAISE EXCEPTION 'sponsor history immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER sponsor_control_guard BEFORE UPDATE OR DELETE ON sponsor_controls FOR EACH ROW EXECUTE FUNCTION sponsor_retention_guard();
CREATE TRIGGER sponsor_policy_guard BEFORE UPDATE OR DELETE ON sponsor_policies FOR EACH ROW EXECUTE FUNCTION sponsor_retention_guard();
CREATE TRIGGER sponsor_request_guard BEFORE UPDATE OR DELETE ON sponsor_requests FOR EACH ROW EXECUTE FUNCTION sponsor_retention_guard();
CREATE TRIGGER sponsor_reservation_guard BEFORE UPDATE OR DELETE ON sponsor_reservations FOR EACH ROW EXECUTE FUNCTION sponsor_retention_guard();
CREATE TRIGGER sponsor_event_guard BEFORE UPDATE OR DELETE ON sponsor_events FOR EACH ROW EXECUTE FUNCTION sponsor_retention_guard();
