-- Customer protocol possession and reviewed sweeps of retained fixture deposits.
-- MANUAL_SWEEP_ONLY. Never native ownership, balance verification or delegation.
CREATE TABLE fixture_treasuries (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 wallet_id uuid NOT NULL,binding_id uuid NOT NULL,binding_revision bigint NOT NULL,network_id text NOT NULL,recipient_reference text NOT NULL,
 challenge text NOT NULL,challenge_sha256 text NOT NULL,customer_signature text,
 status text NOT NULL DEFAULT 'challenge_pending' CHECK(status IN ('challenge_pending','verified_fixture','disabled')),
 revision bigint NOT NULL DEFAULT 0,created_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),FOREIGN KEY(organization_id,wallet_id) REFERENCES customer_wallets(organization_id,id),
 FOREIGN KEY(organization_id,binding_id) REFERENCES signer_bindings(organization_id,id)
);
CREATE TABLE fixture_sweep_rules (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 collection_id uuid NOT NULL,wallet_id uuid NOT NULL,treasury_id uuid NOT NULL,treasury_revision bigint NOT NULL,
 asset_id text NOT NULL,asset_version text NOT NULL,document text NOT NULL,document_sha256 text NOT NULL,
 monitoring boolean NOT NULL DEFAULT false,revision bigint NOT NULL DEFAULT 0,next_due_at timestamptz NOT NULL DEFAULT now(),
 created_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),FOREIGN KEY(organization_id,collection_id) REFERENCES collection_registrations(organization_id,id),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES customer_wallets(organization_id,id),FOREIGN KEY(organization_id,treasury_id) REFERENCES fixture_treasuries(organization_id,id)
);
CREATE TABLE fixture_sweep_proposals (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,rule_id uuid NOT NULL,rule_revision bigint NOT NULL,wallet_id uuid NOT NULL,
 asset_id text NOT NULL,asset_version text NOT NULL,amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0),budget_day bigint NOT NULL,
 plan text NOT NULL,plan_sha256 text NOT NULL,state text NOT NULL DEFAULT 'held' CHECK(state IN ('held','settled','released','unknown')),
 payout_id uuid,expires_at bigint NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,payout_id),FOREIGN KEY(organization_id,rule_id) REFERENCES fixture_sweep_rules(organization_id,id),
 FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
-- Organization locks enforce admission; multiple conservative holds must remain
-- representable if an older finalized sweep later requires review.
CREATE INDEX fixture_sweep_source_hold ON fixture_sweep_proposals(organization_id,wallet_id,asset_id) WHERE state IN ('held','unknown');
CREATE TABLE fixture_sweep_allocations (
 organization_id uuid NOT NULL,proposal_id uuid NOT NULL,event_id uuid NOT NULL,amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0),
 PRIMARY KEY(organization_id,proposal_id,event_id),FOREIGN KEY(organization_id,proposal_id) REFERENCES fixture_sweep_proposals(organization_id,id),
 FOREIGN KEY(organization_id,event_id) REFERENCES collection_events(organization_id,id)
);
CREATE TABLE fixture_sweep_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,rule_id uuid NOT NULL,proposal_id uuid,payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,rule_id) REFERENCES fixture_sweep_rules(organization_id,id),FOREIGN KEY(organization_id,proposal_id) REFERENCES fixture_sweep_proposals(organization_id,id)
);
CREATE FUNCTION fixture_treasury_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'treasury evidence retained'; END IF;
 IF TG_TABLE_NAME='fixture_treasuries' THEN
  IF (to_jsonb(NEW)-'status'-'revision'-'customer_signature') IS DISTINCT FROM (to_jsonb(OLD)-'status'-'revision'-'customer_signature') OR NEW.revision<>OLD.revision+1 OR (OLD.customer_signature IS NOT NULL AND NEW.customer_signature IS DISTINCT FROM OLD.customer_signature) OR (NEW.status='verified_fixture' AND NEW.customer_signature IS NULL) THEN RAISE EXCEPTION 'treasury identity/proof immutable'; END IF;
 ELSIF TG_TABLE_NAME='fixture_sweep_rules' THEN
  IF (to_jsonb(NEW)-'monitoring'-'revision'-'next_due_at') IS DISTINCT FROM (to_jsonb(OLD)-'monitoring'-'revision'-'next_due_at') OR NEW.revision<OLD.revision OR (NEW.monitoring<>OLD.monitoring AND NEW.revision<>OLD.revision+1) THEN RAISE EXCEPTION 'sweep rule immutable'; END IF;
 ELSIF TG_TABLE_NAME='fixture_sweep_proposals' THEN
  IF (to_jsonb(NEW)-'state'-'payout_id') IS DISTINCT FROM (to_jsonb(OLD)-'state'-'payout_id') OR (OLD.payout_id IS NOT NULL AND NEW.payout_id IS DISTINCT FROM OLD.payout_id) THEN RAISE EXCEPTION 'sweep plan and payout binding immutable'; END IF;
 ELSE RAISE EXCEPTION 'sweep allocations/events immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER fixture_treasury_guard BEFORE UPDATE OR DELETE ON fixture_treasuries FOR EACH ROW EXECUTE FUNCTION fixture_treasury_guard();
CREATE TRIGGER fixture_sweep_rule_guard BEFORE UPDATE OR DELETE ON fixture_sweep_rules FOR EACH ROW EXECUTE FUNCTION fixture_treasury_guard();
CREATE TRIGGER fixture_sweep_proposal_guard BEFORE UPDATE OR DELETE ON fixture_sweep_proposals FOR EACH ROW EXECUTE FUNCTION fixture_treasury_guard();
CREATE TRIGGER fixture_sweep_allocation_guard BEFORE UPDATE OR DELETE ON fixture_sweep_allocations FOR EACH ROW EXECUTE FUNCTION fixture_treasury_guard();
CREATE TRIGGER fixture_sweep_event_guard BEFORE UPDATE OR DELETE ON fixture_sweep_events FOR EACH ROW EXECUTE FUNCTION fixture_treasury_guard();
