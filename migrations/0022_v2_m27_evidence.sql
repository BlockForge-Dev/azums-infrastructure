-- Immutable, issuer-signed local statements. Never independent chain/ERP proof.
CREATE TABLE proof_receipts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,environment text NOT NULL CHECK(environment IN ('local','sandbox')),obligation_id uuid NOT NULL,
 idempotency_hash text NOT NULL,input_sha256 text NOT NULL,outcome_revision bigint NOT NULL,issuer_public_key text NOT NULL,issuer_key_id text NOT NULL,
 statement text NOT NULL,bundle_document text NOT NULL,bundle_sha256 text NOT NULL,reconciliation_document text NOT NULL,reconciliation_sha256 text NOT NULL,
 scenario text NOT NULL CHECK(scenario IN ('success','issuer_unavailable','commit_then_timeout','crash_after_dispatch')),
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 state text NOT NULL DEFAULT 'PENDING' CHECK(state IN ('PENDING','DISPATCHING','ISSUED','UNKNOWN','BLOCKED_AUTHORITY')),
 result_code text NOT NULL DEFAULT 'issuer_dispatch_pending',revision bigint NOT NULL DEFAULT 0,dispatches integer NOT NULL DEFAULT 0 CHECK(dispatches IN (0,1)),signed_receipt text,
 lease_owner uuid,lease_until timestamptz,lookup_requested boolean NOT NULL DEFAULT false,next_due_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),FOREIGN KEY(organization_id,obligation_id) REFERENCES outcome_obligations(organization_id,id)
);
CREATE INDEX proof_receipt_due ON proof_receipts(next_due_at);
CREATE TABLE proof_receipt_facts (
 organization_id uuid NOT NULL,receipt_id uuid NOT NULL,ordinal integer NOT NULL,source text NOT NULL,source_reference text NOT NULL,claim_type text NOT NULL,
 trust_level text NOT NULL,verifier_version text NOT NULL,observed_at_epoch bigint NOT NULL,observed_at_kind text NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL,independent_verification boolean NOT NULL CHECK(NOT independent_verification),
 PRIMARY KEY(organization_id,receipt_id,ordinal),FOREIGN KEY(organization_id,receipt_id) REFERENCES proof_receipts(organization_id,id)
);
CREATE TABLE proof_receipt_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,receipt_id uuid NOT NULL,revision bigint NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),UNIQUE(organization_id,receipt_id,revision),FOREIGN KEY(organization_id,receipt_id) REFERENCES proof_receipts(organization_id,id)
);
CREATE FUNCTION proof_receipt_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'receipt evidence retained'; END IF;
 IF TG_TABLE_NAME<>'proof_receipts' THEN RAISE EXCEPTION 'receipt facts/events immutable'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','result_code','revision','dispatches','signed_receipt','lease_owner','lease_until','lookup_requested','next_due_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','result_code','revision','dispatches','signed_receipt','lease_owner','lease_until','lookup_requested','next_due_at']) THEN RAISE EXCEPTION 'receipt statement/material immutable'; END IF;
 IF NEW.revision<OLD.revision OR NEW.revision>OLD.revision+1 OR NEW.dispatches<OLD.dispatches THEN RAISE EXCEPTION 'receipt counters monotonic'; END IF;
 IF OLD.signed_receipt IS NOT NULL AND NEW.signed_receipt IS DISTINCT FROM OLD.signed_receipt THEN RAISE EXCEPTION 'issued signature immutable'; END IF;
 IF (NEW.state,NEW.result_code,NEW.signed_receipt,NEW.dispatches) IS DISTINCT FROM (OLD.state,OLD.result_code,OLD.signed_receipt,OLD.dispatches) AND NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'receipt decision revision required'; END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER proof_receipt_retention BEFORE UPDATE OR DELETE ON proof_receipts FOR EACH ROW EXECUTE FUNCTION proof_receipt_guard();
CREATE TRIGGER proof_fact_retention BEFORE UPDATE OR DELETE ON proof_receipt_facts FOR EACH ROW EXECUTE FUNCTION proof_receipt_guard();
CREATE TRIGGER proof_event_retention BEFORE UPDATE OR DELETE ON proof_receipt_events FOR EACH ROW EXECUTE FUNCTION proof_receipt_guard();
