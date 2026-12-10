-- Exact original CCTP signing material, never a reusable customer permission.
CREATE TABLE native_cctp_event_archives (
 organization_id uuid NOT NULL, workflow_id uuid NOT NULL, source_transfer_id uuid PRIMARY KEY,
 unsigned_sha256 text NOT NULL CHECK(unsigned_sha256~'^[a-f0-9]{64}$'),
 archive_document text NOT NULL CHECK(octet_length(archive_document) BETWEEN 120 AND 9000),
 archive_sha256 text NOT NULL CHECK(archive_sha256=encode(sha256(convert_to(archive_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id),
 FOREIGN KEY(organization_id,source_transfer_id) REFERENCES native_transfers(organization_id,id),
 UNIQUE(organization_id,workflow_id), UNIQUE(organization_id,source_transfer_id),
 CHECK((archive_document::jsonb->'version'='1'::jsonb AND
        archive_document::jsonb->>'encrypted_hex'~'^[a-f0-9]+$' AND
        length(archive_document::jsonb->>'encrypted_hex') BETWEEN 120 AND 8248 AND
        length(archive_document::jsonb->>'encrypted_hex')%2=0 AND
        archive_document::jsonb-'version'-'encrypted_hex'='{}'::jsonb) IS TRUE)
);
CREATE TRIGGER native_cctp_event_archive_retained BEFORE UPDATE OR DELETE ON native_cctp_event_archives FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_event_archive_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_workflows;t native_transfers;p jsonb;s text;d text;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_workflows WHERE organization_id=NEW.organization_id AND id=NEW.workflow_id;
 SELECT * INTO t FROM native_transfers WHERE organization_id=NEW.organization_id AND id=NEW.source_transfer_id;
 SELECT address INTO s FROM native_wallet_accounts WHERE organization_id=NEW.organization_id AND id=w.source_wallet_id;
 SELECT address INTO d FROM native_wallet_accounts WHERE organization_id=NEW.organization_id AND id=w.destination_wallet_id;
 p=t.plan_document::jsonb;
 IF (t.cctp_workflow_id=w.id AND t.wallet_id=w.source_wallet_id AND t.kind='cctp_burn'
 AND t.environment='staging' AND t.network='solana_devnet' AND w.destination_network='base_sepolia'
 AND t.state='awaiting_signature' AND t.signing_attempts=0 AND t.dispatch_attempts=0
 AND p->>'network'='cctp_solana_burn' AND p->'transfer'->>'owner'=s
 AND lower(p->'transfer'->>'base_destination_caller')=lower(d)
 AND lower(p->'transfer'->>'base_mint_recipient')=lower(d)
 AND p->'transfer'->>'amount_raw'=w.amount_raw::text
 AND p->'transfer'->>'max_protocol_fee_raw'=w.max_protocol_fee_raw::text
 AND NEW.unsigned_sha256=encode(sha256(decode(t.unsigned_hex,'hex')),'hex')) IS NOT TRUE
 THEN RAISE EXCEPTION 'event archive must bind its exact unsigned customer-controlled source burn';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_event_archive_binding BEFORE INSERT ON native_cctp_event_archives FOR EACH ROW EXECUTE FUNCTION native_cctp_event_archive_binding();

CREATE TABLE native_cctp_customer_proofs (
 organization_id uuid NOT NULL, transfer_id uuid PRIMARY KEY,
 unsigned_sha256 text NOT NULL CHECK(unsigned_sha256~'^[a-f0-9]{64}$'),
 customer_signature_sha256 text NOT NULL CHECK(customer_signature_sha256~'^[a-f0-9]{64}$'),
 signature_cipher bytea NOT NULL CHECK(octet_length(signature_cipher) BETWEEN 92 AND 4096),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_cctp_event_archives(organization_id,source_transfer_id)
);
CREATE TRIGGER native_cctp_customer_proof_retained BEFORE UPDATE OR DELETE ON native_cctp_customer_proofs FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_customer_proof_binding() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF NOT EXISTS(SELECT 1 FROM native_transfers t JOIN native_cctp_event_archives e ON e.organization_id=t.organization_id AND e.source_transfer_id=t.id
 WHERE t.organization_id=NEW.organization_id AND t.id=NEW.transfer_id AND t.kind='cctp_burn'
 AND ((t.state IN ('awaiting_signature','signing','signing_unknown') AND t.signature_cipher IS NULL) OR EXISTS(SELECT 1 FROM native_cctp_customer_proofs p WHERE p.transfer_id=NEW.transfer_id AND p.organization_id=NEW.organization_id AND p.unsigned_sha256=NEW.unsigned_sha256 AND p.customer_signature_sha256=NEW.customer_signature_sha256))
 AND e.unsigned_sha256=NEW.unsigned_sha256
 AND NEW.unsigned_sha256=encode(sha256(decode(t.unsigned_hex,'hex')),'hex'))
 THEN RAISE EXCEPTION 'customer proof must retain its exact original unsigned burn';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_customer_proof_binding BEFORE INSERT ON native_cctp_customer_proofs FOR EACH ROW EXECUTE FUNCTION native_cctp_customer_proof_binding();
