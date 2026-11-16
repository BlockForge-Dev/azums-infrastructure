-- CCTP orchestration fixtures, no native burn/mint or Circle attestation.
CREATE TABLE fixture_cctp_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),paused boolean NOT NULL DEFAULT true,revision bigint NOT NULL CHECK(revision>0)
);
CREATE TABLE fixture_cctp_quotes (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 document text NOT NULL,document_sha256 text NOT NULL,expires_at bigint NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),UNIQUE(organization_id,id)
);
CREATE TABLE fixture_cctp_transfers (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 quote_id uuid NOT NULL,merchant_reference text NOT NULL,idempotency_hash text NOT NULL,input_digest text NOT NULL,
 source_payout_id uuid,scenario text NOT NULL,revision bigint NOT NULL DEFAULT 0,
 phase text NOT NULL DEFAULT 'SOURCE_BURN_PENDING',result_code text NOT NULL DEFAULT 'source_approval_required',
 attestation text,attestation_sha256 text,mint_approval text,mint_proof text,
 mint_approved_by uuid REFERENCES iam_users(id),mint_dispatches integer NOT NULL DEFAULT 0 CHECK(mint_dispatches BETWEEN 0 AND 1),
 mint_identity text,mint_evidence text,mint_evidence_sha256 text,lookup_requested boolean NOT NULL DEFAULT false,
 lease_owner uuid,lease_until timestamptz,next_due_at timestamptz NOT NULL DEFAULT now(),
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),UNIQUE(organization_id,merchant_reference),UNIQUE(organization_id,source_payout_id),
 FOREIGN KEY(organization_id,quote_id) REFERENCES fixture_cctp_quotes(organization_id,id),FOREIGN KEY(organization_id,source_payout_id) REFERENCES payouts(organization_id,id),
 CHECK((attestation IS NULL)=(attestation_sha256 IS NULL)),CHECK((mint_evidence IS NULL)=(mint_evidence_sha256 IS NULL))
);
CREATE TABLE fixture_cctp_mint_dispatches (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,transfer_id uuid NOT NULL,proof_sha256 text NOT NULL,mint_identity text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),UNIQUE(organization_id,transfer_id),UNIQUE(mint_identity),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES fixture_cctp_transfers(organization_id,id)
);
CREATE TABLE fixture_cctp_network_mints (
 organization_id uuid NOT NULL,transfer_id uuid NOT NULL,environment text NOT NULL,destination_domain integer NOT NULL CHECK(destination_domain IN (5,6)),
 nonce text NOT NULL,mint_identity text NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(environment,destination_domain,nonce),UNIQUE(organization_id,transfer_id),UNIQUE(mint_identity),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES fixture_cctp_transfers(organization_id,id)
);
CREATE TABLE fixture_cctp_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,transfer_id uuid NOT NULL,revision bigint NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),UNIQUE(organization_id,transfer_id,revision),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES fixture_cctp_transfers(organization_id,id)
);
CREATE FUNCTION fixture_cctp_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'CCTP evidence retained'; END IF;
 IF TG_TABLE_NAME='fixture_cctp_controls' THEN
  IF NEW.organization_id<>OLD.organization_id OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'CCTP control revision invalid'; END IF;
 ELSIF TG_TABLE_NAME='fixture_cctp_transfers' THEN
  IF (to_jsonb(NEW)-ARRAY['source_payout_id','revision','phase','result_code','attestation','attestation_sha256','mint_approval','mint_proof','mint_approved_by','mint_dispatches','mint_identity','mint_evidence','mint_evidence_sha256','lookup_requested','lease_owner','lease_until','next_due_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['source_payout_id','revision','phase','result_code','attestation','attestation_sha256','mint_approval','mint_proof','mint_approved_by','mint_dispatches','mint_identity','mint_evidence','mint_evidence_sha256','lookup_requested','lease_owner','lease_until','next_due_at'])
    OR NEW.revision<OLD.revision OR NEW.mint_dispatches<OLD.mint_dispatches
    OR (OLD.source_payout_id IS NOT NULL AND NEW.source_payout_id IS DISTINCT FROM OLD.source_payout_id)
    OR (OLD.attestation IS NOT NULL AND (NEW.attestation,NEW.attestation_sha256) IS DISTINCT FROM (OLD.attestation,OLD.attestation_sha256))
    OR (OLD.mint_proof IS NOT NULL AND (NEW.mint_proof,NEW.mint_approval,NEW.mint_approved_by) IS DISTINCT FROM (OLD.mint_proof,OLD.mint_approval,OLD.mint_approved_by))
    OR (OLD.mint_identity IS NOT NULL AND NEW.mint_identity IS DISTINCT FROM OLD.mint_identity)
    OR (OLD.mint_evidence IS NOT NULL AND (NEW.mint_evidence,NEW.mint_evidence_sha256) IS DISTINCT FROM (OLD.mint_evidence,OLD.mint_evidence_sha256))
    OR (OLD.mint_dispatches>0 AND NEW.mint_approval IS DISTINCT FROM OLD.mint_approval)
  THEN RAISE EXCEPTION 'CCTP economics, source and committed evidence immutable'; END IF;
 ELSE RAISE EXCEPTION 'CCTP facts immutable'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER fixture_cctp_control_guard BEFORE UPDATE OR DELETE ON fixture_cctp_controls FOR EACH ROW EXECUTE FUNCTION fixture_cctp_guard();
CREATE TRIGGER fixture_cctp_transfer_guard BEFORE UPDATE OR DELETE ON fixture_cctp_transfers FOR EACH ROW EXECUTE FUNCTION fixture_cctp_guard();
CREATE TRIGGER fixture_cctp_quote_guard BEFORE UPDATE OR DELETE ON fixture_cctp_quotes FOR EACH ROW EXECUTE FUNCTION fixture_cctp_guard();
CREATE TRIGGER fixture_cctp_dispatch_guard BEFORE UPDATE OR DELETE ON fixture_cctp_mint_dispatches FOR EACH ROW EXECUTE FUNCTION fixture_cctp_guard();
CREATE TRIGGER fixture_cctp_network_guard BEFORE UPDATE OR DELETE ON fixture_cctp_network_mints FOR EACH ROW EXECUTE FUNCTION fixture_cctp_guard();
CREATE TRIGGER fixture_cctp_event_guard BEFORE UPDATE OR DELETE ON fixture_cctp_events FOR EACH ROW EXECUTE FUNCTION fixture_cctp_guard();
