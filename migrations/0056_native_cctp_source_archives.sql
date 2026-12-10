-- Accepted source snapshots survive event-account reclamation. The private
-- backend key authenticates archives; a supplied callback is never a proof.
CREATE TABLE native_cctp_source_archives (
 organization_id uuid NOT NULL,workflow_id uuid NOT NULL,source_transfer_id uuid PRIMARY KEY,
 source_network text NOT NULL CHECK(source_network IN ('base_sepolia','solana_devnet')),
 source_transaction_id text NOT NULL,
 source_document text NOT NULL CHECK(octet_length(source_document) BETWEEN 2 AND 8192),
 source_document_sha256 text NOT NULL CHECK(source_document_sha256=encode(sha256(convert_to(source_document,'UTF8')),'hex')),
 archive_document text NOT NULL CHECK(octet_length(archive_document) BETWEEN 56 AND 17000),
 archive_sha256 text NOT NULL CHECK(archive_sha256=encode(sha256(convert_to(archive_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id),
 FOREIGN KEY(organization_id,source_transfer_id) REFERENCES native_transfers(organization_id,id),
 UNIQUE(organization_id,workflow_id),UNIQUE(source_network,source_transaction_id),
 CHECK((archive_document::jsonb->'version'='1'::jsonb AND
        archive_document::jsonb->>'encrypted_hex'~'^[a-f0-9]+$' AND
        length(archive_document::jsonb->>'encrypted_hex') BETWEEN 56 AND 16440 AND
        length(archive_document::jsonb->>'encrypted_hex')%2=0 AND
        archive_document::jsonb-'version'-'encrypted_hex'='{}'::jsonb) IS TRUE)
);
CREATE TRIGGER native_cctp_source_archive_retained BEFORE UPDATE OR DELETE ON native_cctp_source_archives FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_source_archive_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_workflows;t native_transfers;d jsonb;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_workflows WHERE organization_id=NEW.organization_id AND id=NEW.workflow_id;
 SELECT * INTO t FROM native_transfers WHERE organization_id=NEW.organization_id AND id=NEW.source_transfer_id;
 d=NEW.source_document::jsonb;
 IF (t.cctp_workflow_id=w.id AND t.wallet_id=w.source_wallet_id AND t.kind='cctp_burn' AND t.state='finalized'
 AND t.network=w.source_network AND NEW.source_network=w.source_network AND NEW.source_transaction_id=t.transaction_id
 AND d=t.finalized_evidence::jsonb->'cctp_observation'
 AND d->>'source_network'=w.source_network AND d->>'destination_network'=w.destination_network
 AND d->>'source_transaction_id'=t.transaction_id AND d->>'source_burn_verified'='true'
 AND d->>'destination_mint_verified'='false' AND d->>'completed_financial_operation'='false'
 AND d->>'independent_finality_certified'='false' AND d->>'emitted_message_sha256'~'^[a-f0-9]{64}$') IS NOT TRUE
 THEN RAISE EXCEPTION 'source archive must bind its exact accepted original burn';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_source_archive_binding BEFORE INSERT ON native_cctp_source_archives FOR EACH ROW EXECUTE FUNCTION native_cctp_source_archive_binding();

-- Source fee review must not strand an accepted burn when the independently
-- authorized destination budget still covers recovery. Source liabilities stay
-- held; failed/uncertain destination fees cannot silently buy another attempt.
CREATE OR REPLACE FUNCTION native_cctp_leg_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_reservations;
BEGIN
 IF NEW.cctp_workflow_id IS NULL THEN RETURN NEW;END IF;
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_reservations WHERE organization_id=NEW.organization_id AND id=NEW.cctp_workflow_id;
 IF w.closed_before_burn OR w.completed OR w.source_failed
 OR (NEW.kind IN ('cctp_approval','cctp_burn') AND w.source_spent>w.source_fee_budget_raw)
 OR (NEW.kind='cctp_mint' AND w.destination_spent>w.destination_fee_budget_raw)
 OR EXISTS(SELECT 1 FROM native_transfers t WHERE t.cctp_workflow_id=w.id AND t.state NOT IN ('cancelled_unsigned','expired_unsigned')
  AND (t.state NOT IN ('finalized','finalized_failed') OR (COALESCE(native_network_fee(t.organization_id,t.id)->>'complete','false')<>'true'
   AND (NEW.kind<>'cctp_mint' OR t.wallet_id=w.destination_wallet_id))))
 THEN RAISE EXCEPTION 'original cross-chain leg or fee must be reconciled before another leg';END IF;
 IF (NEW.kind IN ('cctp_approval','cctp_burn') AND (NEW.wallet_id<>w.source_wallet_id OR NEW.network<>w.source_network OR NEW.max_fee_raw>w.source_fee_held OR w.source_burned OR w.source_authorization_expires_at<=clock_timestamp()))
 OR (NEW.kind='cctp_mint' AND (NEW.wallet_id<>w.destination_wallet_id OR NEW.network<>w.destination_network OR NEW.max_fee_raw>w.destination_fee_held OR NOT w.source_burned))
 OR (NEW.kind='cctp_approval' AND NEW.network<>'base_sepolia')
 THEN RAISE EXCEPTION 'cross-chain leg differs from its original parent and remaining native budget';END IF;
 IF NEW.kind='cctp_mint' AND NOT EXISTS(SELECT 1 FROM native_cctp_source_archives a WHERE a.organization_id=NEW.organization_id AND a.workflow_id=w.id)
 THEN RAISE EXCEPTION 'accepted source recovery archive required before destination execution';END IF;
 RETURN NEW;
END; $$;
