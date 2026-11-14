-- Development payout envelopes only. No native transaction/signature or money movement.
CREATE TABLE payout_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 paused boolean NOT NULL DEFAULT true,revision bigint NOT NULL DEFAULT 1,updated_by uuid NOT NULL REFERENCES iam_users(id),updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE payout_sequences (
 organization_id uuid NOT NULL,wallet_id uuid NOT NULL,next_sequence bigint NOT NULL DEFAULT 0 CHECK(next_sequence>=0),
 PRIMARY KEY(organization_id,wallet_id),FOREIGN KEY(organization_id,wallet_id) REFERENCES customer_wallets(organization_id,id)
);
CREATE TABLE payouts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 merchant_reference text NOT NULL,wallet_id uuid NOT NULL,binding_id uuid NOT NULL,binding_revision bigint NOT NULL,network_id text NOT NULL,
 asset_id text NOT NULL,asset_version text NOT NULL,asset_snapshot jsonb NOT NULL,recipient_reference text NOT NULL,
 amount_raw text NOT NULL CHECK(amount_raw~'^[1-9][0-9]*$'),max_fee_raw text NOT NULL CHECK(max_fee_raw~'^(0|[1-9][0-9]*)$'),scenario text NOT NULL,
 idempotency_hash text NOT NULL,input_digest text NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,
 state text NOT NULL CHECK(state IN ('received_fixture','fee_required_fixture','awaiting_customer_approval','queued_fixture','dispatching_fixture','submitted_fixture','chain_confirmed_fixture','chain_finalized_fixture','unknown_outcome','expired_fixture','failed_confirmed_fixture','action_required_fixture')),
 revision bigint NOT NULL DEFAULT 0,result_code text NOT NULL DEFAULT 'received',reservation_held boolean NOT NULL DEFAULT false,
 approved_by uuid REFERENCES iam_users(id),control_revision bigint,template text,signed_envelope text,signed_sha256 text,fixture_tx_id text,
 evidence text,dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts IN (0,1)),lease_owner uuid,lease_until timestamptz,
 lookup_requested boolean NOT NULL DEFAULT false,next_due_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),UNIQUE(organization_id,merchant_reference),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES customer_wallets(organization_id,id),
 FOREIGN KEY(organization_id,binding_id) REFERENCES signer_bindings(organization_id,id),
 CHECK((signed_envelope IS NULL AND signed_sha256 IS NULL AND fixture_tx_id IS NULL) OR (signed_envelope IS NOT NULL AND signed_sha256 IS NOT NULL AND fixture_tx_id IS NOT NULL)),
 CHECK((asset_snapshot->>'asset_id') IS NOT DISTINCT FROM asset_id),CHECK((asset_snapshot->>'asset_version') IS NOT DISTINCT FROM asset_version),CHECK((asset_snapshot->>'network_id') IS NOT DISTINCT FROM network_id)
);
CREATE UNIQUE INDEX payout_wallet_reservation ON payouts(organization_id,wallet_id) WHERE reservation_held;
CREATE INDEX payout_due ON payouts(next_due_at);
CREATE TABLE payout_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,revision bigint NOT NULL,state text NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),UNIQUE(organization_id,payout_id,revision),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id),
 CHECK((payload::jsonb->'actual_payout_verified') IS NOT DISTINCT FROM 'false'::jsonb),CHECK((payload::jsonb->'financial_credit_created') IS NOT DISTINCT FROM 'false'::jsonb)
);
CREATE TABLE payout_dispatches (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,payout_id uuid NOT NULL,owner uuid NOT NULL,signed_sha256 text NOT NULL,fixture_tx_id text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
CREATE TABLE fixture_payout_chain (
 organization_id uuid NOT NULL,payout_id uuid NOT NULL,environment text NOT NULL CHECK(environment IN ('local','sandbox')),wallet_id uuid NOT NULL,sequence bigint NOT NULL,
 fixture_tx_id text NOT NULL UNIQUE,signed_envelope text NOT NULL,signed_sha256 text NOT NULL,scenario text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(organization_id,payout_id),UNIQUE(organization_id,wallet_id,sequence),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
CREATE FUNCTION payout_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'payout evidence is retained'; END IF;
 IF TG_TABLE_NAME='payout_controls' THEN
  IF (NEW.organization_id,NEW.environment) IS DISTINCT FROM (OLD.organization_id,OLD.environment) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'payout control identity/revision immutable'; END IF;
 ELSIF TG_TABLE_NAME='payout_sequences' THEN
  IF (NEW.organization_id,NEW.wallet_id) IS DISTINCT FROM (OLD.organization_id,OLD.wallet_id) OR NEW.next_sequence<>OLD.next_sequence+1 THEN RAISE EXCEPTION 'fixture sequence must advance once'; END IF;
 ELSIF TG_TABLE_NAME='payouts' THEN
  IF (to_jsonb(NEW)-ARRAY['state','revision','result_code','reservation_held','approved_by','control_revision','template','signed_envelope','signed_sha256','fixture_tx_id','evidence','dispatch_attempts','lease_owner','lease_until','lookup_requested','next_due_at','updated_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision','result_code','reservation_held','approved_by','control_revision','template','signed_envelope','signed_sha256','fixture_tx_id','evidence','dispatch_attempts','lease_owner','lease_until','lookup_requested','next_due_at','updated_at']) THEN RAISE EXCEPTION 'payout economics/identity immutable'; END IF;
  IF OLD.template IS NOT NULL AND (NEW.template,NEW.approved_by,NEW.control_revision) IS DISTINCT FROM (OLD.template,OLD.approved_by,OLD.control_revision) THEN RAISE EXCEPTION 'approved template immutable'; END IF;
  IF OLD.signed_envelope IS NOT NULL AND (NEW.signed_envelope,NEW.signed_sha256,NEW.fixture_tx_id) IS DISTINCT FROM (OLD.signed_envelope,OLD.signed_sha256,OLD.fixture_tx_id) THEN RAISE EXCEPTION 'signed envelope immutable'; END IF;
  IF NEW.dispatch_attempts<OLD.dispatch_attempts OR NEW.revision<OLD.revision OR NEW.revision>OLD.revision+1 THEN RAISE EXCEPTION 'payout counters monotonic'; END IF;
  IF (NEW.state,NEW.evidence,NEW.result_code,NEW.template,NEW.signed_envelope) IS DISTINCT FROM (OLD.state,OLD.evidence,OLD.result_code,OLD.template,OLD.signed_envelope) AND NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'payout evidence revision required'; END IF;
 ELSE RAISE EXCEPTION 'payout evidence immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER payout_control_guard BEFORE UPDATE OR DELETE ON payout_controls FOR EACH ROW EXECUTE FUNCTION payout_retention_guard();
CREATE TRIGGER payout_sequence_guard BEFORE UPDATE OR DELETE ON payout_sequences FOR EACH ROW EXECUTE FUNCTION payout_retention_guard();
CREATE TRIGGER payout_guard BEFORE UPDATE OR DELETE ON payouts FOR EACH ROW EXECUTE FUNCTION payout_retention_guard();
CREATE TRIGGER payout_event_guard BEFORE UPDATE OR DELETE ON payout_events FOR EACH ROW EXECUTE FUNCTION payout_retention_guard();
CREATE TRIGGER payout_dispatch_guard BEFORE UPDATE OR DELETE ON payout_dispatches FOR EACH ROW EXECUTE FUNCTION payout_retention_guard();
CREATE TRIGGER fixture_payout_chain_guard BEFORE UPDATE OR DELETE ON fixture_payout_chain FOR EACH ROW EXECUTE FUNCTION payout_retention_guard();
