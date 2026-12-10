-- Capacity evidence belongs to one immutable parent/original, never a quote promise.
CREATE TABLE native_cctp_preparations (
 organization_id uuid NOT NULL, workflow_id uuid PRIMARY KEY, source_transfer_id uuid NOT NULL UNIQUE,
 network_fee_budget_lamports bigint NOT NULL CHECK(network_fee_budget_lamports BETWEEN 1 AND 1000000),
 event_rent_budget_lamports bigint NOT NULL CHECK(event_rent_budget_lamports>0 AND event_rent_budget_lamports+network_fee_budget_lamports<=10000000),
 source_document text NOT NULL, source_sha256 text NOT NULL CHECK(source_sha256=encode(sha256(convert_to(source_document,'UTF8')),'hex')),
 destination_document text NOT NULL, destination_sha256 text NOT NULL CHECK(destination_sha256=encode(sha256(convert_to(destination_document,'UTF8')),'hex')),
 destination_fee_risk_acknowledged boolean NOT NULL CHECK(destination_fee_risk_acknowledged),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id),
 FOREIGN KEY(organization_id,source_transfer_id) REFERENCES native_cctp_event_archives(organization_id,source_transfer_id),
 CHECK(octet_length(source_document) BETWEEN 100 AND 16384 AND octet_length(destination_document) BETWEEN 100 AND 16384)
);
CREATE TRIGGER native_cctp_preparation_retained BEFORE UPDATE OR DELETE ON native_cctp_preparations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_preparation_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_workflows;t native_transfers;s jsonb;d jsonb;a text;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_workflows WHERE organization_id=NEW.organization_id AND id=NEW.workflow_id;
 SELECT * INTO t FROM native_transfers WHERE organization_id=NEW.organization_id AND id=NEW.source_transfer_id;
 SELECT address INTO a FROM native_wallet_accounts WHERE organization_id=NEW.organization_id AND id=w.destination_wallet_id;
 s=NEW.source_document::jsonb;d=NEW.destination_document::jsonb;
 IF (t.cctp_workflow_id=w.id AND t.kind='cctp_burn' AND t.state='awaiting_signature' AND t.signing_attempts=0 AND t.dispatch_attempts=0
 AND t.max_fee_raw=NEW.network_fee_budget_lamports
 AND w.source_network='solana_devnet' AND w.destination_network='base_sepolia'
 AND w.source_fee_budget_raw=NEW.network_fee_budget_lamports+NEW.event_rent_budget_lamports
 AND t.max_fee_raw=NEW.network_fee_budget_lamports
 AND s->>'unsigned_sha256'=encode(sha256(decode(t.unsigned_hex,'hex')),'hex')
 AND s->>'amount_raw'=w.amount_raw::text AND s->>'max_protocol_fee_raw'=w.max_protocol_fee_raw::text
 AND d->>'network'='base_sepolia' AND lower(d->>'owner')=lower(a)
 AND d->>'amount_raw'=w.amount_raw::text AND d->>'native_budget_wei'=w.destination_fee_budget_raw::text
 AND (d->>'native_balance_wei')::numeric>=w.destination_fee_budget_raw
 AND (s->'source_costs'->>'network_fee_lamports')::numeric BETWEEN 1 AND NEW.network_fee_budget_lamports
 AND (s->'source_costs'->>'event_account_rent_lamports')::numeric BETWEEN 1 AND NEW.event_rent_budget_lamports
 AND to_timestamp((s->>'observed_at_epoch')::bigint) BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()
 AND to_timestamp((d->>'observed_at_epoch')::bigint) BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()) IS NOT TRUE
 THEN RAISE EXCEPTION 'preparation must bind fresh exact source original and independent destination capacity';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_preparation_binding BEFORE INSERT ON native_cctp_preparations FOR EACH ROW EXECUTE FUNCTION native_cctp_preparation_binding();
