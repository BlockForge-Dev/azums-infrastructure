-- An incoming mint is an internal recovery leg, not another principal payment.
CREATE TABLE native_cctp_mint_preparations (
 organization_id uuid NOT NULL, workflow_id uuid NOT NULL, transfer_id uuid PRIMARY KEY,
 message_sha256 text NOT NULL CHECK(message_sha256~'^[a-f0-9]{64}$'),
 attestation_sha256 text NOT NULL CHECK(attestation_sha256~'^[a-f0-9]{64}$'),
 unsigned_sha256 text NOT NULL CHECK(unsigned_sha256~'^[a-f0-9]{64}$'),
 complete_fee_estimate_raw numeric(78,0) NOT NULL CHECK(complete_fee_estimate_raw>0),
 document text NOT NULL CHECK(octet_length(document) BETWEEN 100 AND 16384),
 document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_attestation_messages(organization_id,workflow_id),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TRIGGER native_cctp_mint_preparation_retained BEFORE UPDATE OR DELETE ON native_cctp_mint_preparations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_mint_preparation_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_reservations;t native_transfers;m native_cctp_attestation_messages;p jsonb;d jsonb;a text;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_reservations WHERE organization_id=NEW.organization_id AND id=NEW.workflow_id;
 SELECT * INTO t FROM native_transfers WHERE organization_id=NEW.organization_id AND id=NEW.transfer_id;
 SELECT * INTO m FROM native_cctp_attestation_messages WHERE organization_id=NEW.organization_id AND workflow_id=NEW.workflow_id;
 SELECT lower(address) INTO a FROM native_wallet_accounts WHERE organization_id=NEW.organization_id AND id=w.destination_wallet_id;
 p=t.plan_document::jsonb;d=NEW.document::jsonb;
 IF (w.source_burned AND NOT w.completed AND NOT w.source_failed AND NOT w.closed_before_burn
 AND t.cctp_workflow_id=w.id AND t.wallet_id=w.destination_wallet_id AND t.network='base_sepolia' AND t.kind='cctp_mint' AND t.amount_raw=0
 AND t.state='awaiting_signature' AND t.signing_attempts=0 AND t.dispatch_attempts=0
 AND p->>'network'='cctp_base_call' AND p->'transfer'->>'operation'='mint'
 AND lower(p->'transfer'->'call'->>'sender')=a AND lower(t.recipient)=a
 AND p->'transfer'->'call'->>'message_hex'=m.message_hex AND NEW.message_sha256=m.message_sha256
 AND NEW.unsigned_sha256=encode(sha256(decode(t.unsigned_hex,'hex')),'hex')
 AND NEW.attestation_sha256=encode(sha256(decode(p->'transfer'->'call'->>'attestation_hex','hex')),'hex')
 AND EXISTS(SELECT 1 FROM native_cctp_attestations x WHERE x.organization_id=NEW.organization_id AND x.workflow_id=w.id AND x.attestation_sha256=NEW.attestation_sha256)
 AND NEW.complete_fee_estimate_raw<=t.max_fee_raw AND t.max_fee_raw<=w.destination_fee_held
 AND d->>'unsigned_sha256'=NEW.unsigned_sha256 AND d->>'stage'='mint' AND d->>'network'='base_sepolia'
 AND d->'fee_quote'->>'unsigned_sha256'=NEW.unsigned_sha256
 AND (d->'fee_quote'->>'total_estimate_raw')::numeric=NEW.complete_fee_estimate_raw
 AND (d->'fee_quote'->>'execution_raw')::numeric=(p->'transfer'->'call'->'fees'->>'gas_price_wei')::numeric*(p->'transfer'->'call'->'fees'->>'gas_limit')::numeric
 AND (d->'fee_quote'->>'l1_estimate_raw')::numeric>=0 AND (d->'fee_quote'->>'operator_estimate_raw')::numeric>=0
 AND (d->'fee_quote'->>'total_estimate_raw')::numeric=(d->'fee_quote'->>'execution_raw')::numeric+(d->'fee_quote'->>'l1_estimate_raw')::numeric+(d->'fee_quote'->>'operator_estimate_raw')::numeric
 AND d->'fee_quote'->>'estimate_only'='true' AND d->'fee_quote'->>'onchain_total_cap_enforced'='false'
 AND to_timestamp((d->'fee_quote'->>'quoted_at_epoch')::bigint) BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()
 AND to_timestamp((d->>'observed_at_epoch')::bigint) BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()) IS NOT TRUE
 THEN RAISE EXCEPTION 'mint preparation must retain its exact accepted message original and independent fee estimate';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_mint_preparation_binding BEFORE INSERT ON native_cctp_mint_preparations FOR EACH ROW EXECUTE FUNCTION native_cctp_mint_preparation_binding();
