-- Automation prepares an unsigned proposal only. Every transfer still requires
-- the original customer authorization and canonical financial admission.
ALTER TABLE native_wallet_observations ADD CONSTRAINT native_observation_tenant_wallet_identity UNIQUE(organization_id,id,wallet_id);
CREATE TABLE native_sweep_policies (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,source_wallet_id uuid NOT NULL,destination_id uuid NOT NULL,
 revision bigint NOT NULL CHECK(revision>0),enabled boolean NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),
 interval_seconds bigint NOT NULL CHECK(interval_seconds BETWEEN 300 AND 86400),expires_at timestamptz NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 idempotency_hash text NOT NULL,request_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,source_wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 FOREIGN KEY(organization_id,destination_id) REFERENCES native_treasury_destinations(organization_id,id),
 UNIQUE(organization_id,id),UNIQUE(organization_id,id,source_wallet_id),UNIQUE(organization_id,idempotency_hash),UNIQUE(organization_id,source_wallet_id,revision)
);
CREATE TABLE native_sweep_proposals (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,policy_id uuid NOT NULL,source_wallet_id uuid NOT NULL,
 observation_id uuid NOT NULL,slot bigint NOT NULL,input_document text NOT NULL,
 input_sha256 text NOT NULL CHECK(input_sha256=encode(sha256(convert_to(input_document,'UTF8')),'hex')),
 review_sha256 text NOT NULL,idempotency_hash text NOT NULL,request_sha256 text NOT NULL,
 expires_at timestamptz NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','prepared','expired')),transfer_id uuid,
 CHECK((state='prepared')=(transfer_id IS NOT NULL)),
 FOREIGN KEY(organization_id,policy_id,source_wallet_id) REFERENCES native_sweep_policies(organization_id,id,source_wallet_id),
 FOREIGN KEY(organization_id,source_wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id),
 FOREIGN KEY(organization_id,observation_id,source_wallet_id) REFERENCES native_wallet_observations(organization_id,id,wallet_id),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),UNIQUE(policy_id,slot),UNIQUE(transfer_id)
);
CREATE UNIQUE INDEX native_pending_sweep_per_wallet ON native_sweep_proposals(organization_id,source_wallet_id) WHERE state='pending';
CREATE TRIGGER native_sweep_policy_immutable BEFORE UPDATE OR DELETE ON native_sweep_policies FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_sweep_proposal_retention() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native sweep proposals are retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','transfer_id']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','transfer_id']) OR
    NOT(NEW IS NOT DISTINCT FROM OLD OR OLD.state='pending' AND NEW.state IN ('prepared','expired')) THEN
   RAISE EXCEPTION 'original sweep proposal cannot change';
 END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_sweep_proposal_retention BEFORE UPDATE OR DELETE ON native_sweep_proposals FOR EACH ROW EXECUTE FUNCTION native_sweep_proposal_retention();
CREATE TABLE native_sweep_scheduling (
 policy_id uuid PRIMARY KEY REFERENCES native_sweep_policies(id),next_check_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
