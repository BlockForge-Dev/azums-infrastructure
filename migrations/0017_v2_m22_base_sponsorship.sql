-- Explicit fixture eligibility, never a deployed or certified smart account.
CREATE TABLE base_sponsor_accounts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,wallet_id uuid NOT NULL,binding_id uuid NOT NULL,binding_revision bigint NOT NULL,
 account_model text NOT NULL CHECK(account_model='fixture_erc4337_v0_7_transfer_only'),document text NOT NULL,document_sha256 text NOT NULL,
 active boolean NOT NULL DEFAULT true,revision bigint NOT NULL DEFAULT 1,created_by uuid NOT NULL REFERENCES iam_users(id),
 updated_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,wallet_id),FOREIGN KEY(organization_id,wallet_id) REFERENCES customer_wallets(organization_id,id)
);
CREATE FUNCTION base_account_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'fixture account evidence retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['active','revision','updated_by','updated_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['active','revision','updated_by','updated_at']) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'account identity immutable'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER base_account_guard BEFORE UPDATE OR DELETE ON base_sponsor_accounts FOR EACH ROW EXECUTE FUNCTION base_account_guard();
-- Separate modeled company fee obligations. No native ETH balance or transfer claim.
CREATE TABLE base_sponsor_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),halted boolean NOT NULL DEFAULT true,revision bigint NOT NULL DEFAULT 1,
 updated_by uuid NOT NULL REFERENCES iam_users(id),updated_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE base_sponsor_policies (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),revision bigint NOT NULL CHECK(revision>0),
 document text NOT NULL,document_sha256 text NOT NULL,expires_at bigint NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,revision)
);
CREATE TABLE base_sponsor_requests (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,quote_scenario text NOT NULL CHECK(quote_scenario IN ('standard','fee_spike','paymaster_rejected','validation_reentry','unsupported_call','quote_unavailable')),
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
CREATE TABLE base_sponsor_reservations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,request_id uuid NOT NULL,account_id uuid NOT NULL,account_revision bigint NOT NULL,account_sha256 text NOT NULL,policy_id uuid NOT NULL,policy_revision bigint NOT NULL,policy_sha256 text NOT NULL,
 control_revision bigint NOT NULL,fee_payer_public_key text NOT NULL,grant_payload text NOT NULL,grant_sha256 text NOT NULL,budget_day bigint NOT NULL,expires_at bigint NOT NULL,
 fee_ceiling_wei bigint NOT NULL CHECK(fee_ceiling_wei BETWEEN 42000000000000 AND 1000000000000000000),
 modeled_fee_spent_wei bigint NOT NULL DEFAULT 0 CHECK(modeled_fee_spent_wei BETWEEN 0 AND fee_ceiling_wei),
 state text NOT NULL DEFAULT 'reserved' CHECK(state IN ('reserved','consumed','spent_fixture','released')),revision bigint NOT NULL DEFAULT 1,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id),
 FOREIGN KEY(organization_id,account_id) REFERENCES base_sponsor_accounts(organization_id,id),FOREIGN KEY(organization_id,request_id) REFERENCES base_sponsor_requests(organization_id,id),FOREIGN KEY(organization_id,policy_id) REFERENCES base_sponsor_policies(organization_id,id),
 CHECK(state='spent_fixture' OR modeled_fee_spent_wei=0)
);
CREATE INDEX base_sponsor_budget_usage ON base_sponsor_reservations(organization_id,budget_day);
CREATE TABLE base_sponsor_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,reservation_id uuid NOT NULL,revision bigint NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,reservation_id,revision),FOREIGN KEY(organization_id,reservation_id) REFERENCES base_sponsor_reservations(organization_id,id)
);
CREATE FUNCTION base_sponsor_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'sponsor evidence retained'; END IF;
 IF TG_TABLE_NAME='base_sponsor_controls' THEN
  IF NEW.organization_id<>OLD.organization_id OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'sponsor control revision required'; END IF;
 ELSIF TG_TABLE_NAME='base_sponsor_reservations' THEN
  IF (to_jsonb(NEW)-ARRAY['state','revision','modeled_fee_spent_wei','updated_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision','modeled_fee_spent_wei','updated_at']) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'sponsor liability immutable'; END IF;
  IF NOT ((OLD.state='reserved' AND NEW.state='consumed' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='queued_fixture' AND dispatch_attempts=0))
   OR (OLD.state='reserved' AND NEW.state='released' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='expired_fixture' AND dispatch_attempts=0 AND signed_envelope IS NULL))
   OR (OLD.state='consumed' AND NEW.state='spent_fixture' AND NEW.modeled_fee_spent_wei=42000000000000 AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state IN ('chain_finalized_fixture','failed_confirmed_fixture') AND dispatch_attempts=1))
   OR (OLD.state='spent_fixture' AND NEW.state='consumed' AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=OLD.organization_id AND id=OLD.payout_id AND state='action_required_fixture' AND dispatch_attempts=1))) THEN RAISE EXCEPTION 'sponsor transition requires canonical payout evidence'; END IF;
 ELSE RAISE EXCEPTION 'sponsor history immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER base_sponsor_control_guard BEFORE UPDATE OR DELETE ON base_sponsor_controls FOR EACH ROW EXECUTE FUNCTION base_sponsor_retention_guard();
CREATE TRIGGER base_sponsor_policy_guard BEFORE UPDATE OR DELETE ON base_sponsor_policies FOR EACH ROW EXECUTE FUNCTION base_sponsor_retention_guard();
CREATE TRIGGER base_sponsor_request_guard BEFORE UPDATE OR DELETE ON base_sponsor_requests FOR EACH ROW EXECUTE FUNCTION base_sponsor_retention_guard();
CREATE TRIGGER base_sponsor_reservation_guard BEFORE UPDATE OR DELETE ON base_sponsor_reservations FOR EACH ROW EXECUTE FUNCTION base_sponsor_retention_guard();
CREATE TRIGGER base_sponsor_event_guard BEFORE UPDATE OR DELETE ON base_sponsor_events FOR EACH ROW EXECUTE FUNCTION base_sponsor_retention_guard();
