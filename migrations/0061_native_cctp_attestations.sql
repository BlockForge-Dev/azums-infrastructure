-- One canonical attested message per accepted burn. Attestation is not settlement.
CREATE TABLE native_cctp_attestation_messages (
 organization_id uuid NOT NULL, workflow_id uuid PRIMARY KEY, source_transfer_id uuid NOT NULL UNIQUE,
 source_document_sha256 text NOT NULL CHECK(source_document_sha256~'^[a-f0-9]{64}$'),
 message_hex text NOT NULL CHECK(message_hex~'^[a-f0-9]+$' AND length(message_hex)=752),
 message_sha256 text NOT NULL CHECK(message_sha256=encode(sha256(decode(message_hex,'hex')),'hex')),
 nonce text NOT NULL UNIQUE CHECK(nonce=substring(message_hex from 25 for 64) AND nonce<>repeat('0',64)),
 net_amount_raw numeric(78,0) NOT NULL CHECK(net_amount_raw>0), protocol_fee_raw numeric(78,0) NOT NULL CHECK(protocol_fee_raw>=0),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,workflow_id),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id),
 FOREIGN KEY(organization_id,source_transfer_id) REFERENCES native_transfers(organization_id,id),
 CHECK(substring(message_hex from 1 for 24)='000000010000000500000006' AND substring(message_hex from 297 for 8)='00000001')
);
CREATE TRIGGER native_cctp_attested_message_retained BEFORE UPDATE OR DELETE ON native_cctp_attestation_messages FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_attested_message_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_reservations;t native_transfers;a native_cctp_source_archives;d text;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_reservations WHERE organization_id=NEW.organization_id AND id=NEW.workflow_id;
 SELECT * INTO t FROM native_transfers WHERE organization_id=NEW.organization_id AND id=NEW.source_transfer_id;
 SELECT * INTO a FROM native_cctp_source_archives WHERE organization_id=NEW.organization_id AND workflow_id=NEW.workflow_id;
 SELECT lower(substring(address from 3)) INTO d FROM native_wallet_accounts WHERE organization_id=NEW.organization_id AND id=w.destination_wallet_id;
 IF (w.source_burned AND NOT w.source_failed AND w.source_network='solana_devnet' AND w.destination_network='base_sepolia'
 AND t.cctp_workflow_id=w.id AND t.kind='cctp_burn' AND t.state='finalized' AND a.source_transfer_id=t.id
 AND a.source_document_sha256=NEW.source_document_sha256 AND NEW.net_amount_raw+NEW.protocol_fee_raw=w.amount_raw AND NEW.protocol_fee_raw<=w.max_protocol_fee_raw
 AND substring(NEW.message_hex from 433 for 64)=lpad(to_hex(w.amount_raw::bigint),64,'0')
 AND substring(NEW.message_hex from 561 for 64)=lpad(to_hex(w.max_protocol_fee_raw::bigint),64,'0')
 AND substring(NEW.message_hex from 625 for 64)=lpad(to_hex(NEW.protocol_fee_raw::bigint),64,'0')
 AND substring(NEW.message_hex from 369 for 64)=repeat('0',24)||d
 AND substring(NEW.message_hex from 217 for 64)=repeat('0',24)||d) IS NOT TRUE
 THEN RAISE EXCEPTION 'attestation must bind its accepted source and exact customer destination';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_attested_message_binding BEFORE INSERT ON native_cctp_attestation_messages FOR EACH ROW EXECUTE FUNCTION native_cctp_attested_message_binding();

CREATE TABLE native_cctp_attestations (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, workflow_id uuid NOT NULL,
 attestation_hex text NOT NULL CHECK(attestation_hex~'^[a-f0-9]+$' AND length(attestation_hex) BETWEEN 130 AND 2080 AND length(attestation_hex)%130=0),
 attestation_sha256 text NOT NULL CHECK(attestation_sha256=encode(sha256(decode(attestation_hex,'hex')),'hex')),
 document text NOT NULL CHECK(octet_length(document) BETWEEN 100 AND 16384),
 document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 observed_at timestamptz NOT NULL, recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_attestation_messages(organization_id,workflow_id),
 UNIQUE(organization_id,workflow_id,attestation_sha256)
);
CREATE TRIGGER native_cctp_attestation_retained BEFORE UPDATE OR DELETE ON native_cctp_attestations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_attestation_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a native_cctp_attestation_messages;s native_cctp_source_archives;d jsonb;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO a FROM native_cctp_attestation_messages WHERE organization_id=NEW.organization_id AND workflow_id=NEW.workflow_id;
 SELECT * INTO s FROM native_cctp_source_archives WHERE organization_id=NEW.organization_id AND workflow_id=NEW.workflow_id;
 d=NEW.document::jsonb;
 IF (d->>'network'='base_sepolia' AND d->>'message_sha256'=a.message_sha256 AND d->>'attestation_sha256'=NEW.attestation_sha256
 AND d->>'emitted_message_sha256'=s.source_document::jsonb->>'emitted_message_sha256'
 AND d->'destination_attesters'->>'network'='base_sepolia' AND d->'destination_attesters'->>'version'='1'
 AND (d->'destination_attesters'->>'threshold')::integer BETWEEN 1 AND 16
 AND NEW.observed_at=to_timestamp((d->'destination_attesters'->>'observed_at_epoch')::bigint)
 AND NEW.observed_at BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()
 AND d->>'source_burn_verified'='false' AND d->>'destination_mint_verified'='false' AND d->>'financial_execution_authorized'='false') IS NOT TRUE
 THEN RAISE EXCEPTION 'attestation evidence must match its original message and fresh destination quorum';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_attestation_binding BEFORE INSERT ON native_cctp_attestations FOR EACH ROW EXECUTE FUNCTION native_cctp_attestation_binding();

CREATE TABLE native_cctp_attestation_polling (
 organization_id uuid NOT NULL, workflow_id uuid PRIMARY KEY,
 state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','verified','review')),
 attempts bigint NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 1000000),
 round_attempts integer NOT NULL DEFAULT 0 CHECK(round_attempts BETWEEN 0 AND 120),
 lease_id uuid, lease_until timestamptz, next_poll_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 last_result text, updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id),
 CHECK((lease_id IS NULL)=(lease_until IS NULL))
);
CREATE TABLE native_cctp_attestation_attempts (
 organization_id uuid NOT NULL, workflow_id uuid NOT NULL, attempt bigint NOT NULL CHECK(attempt>0),lease_id uuid NOT NULL,
 phase text NOT NULL CHECK(phase IN ('claimed','pending','verified','unavailable','lease_expired','review')),
 document text NOT NULL, document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(organization_id,workflow_id,attempt,phase),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id)
);
CREATE FUNCTION native_cctp_poll_original_guard() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'original attestation polling cannot be deleted';END IF;
 IF NEW.organization_id<>OLD.organization_id OR NEW.workflow_id<>OLD.workflow_id OR NEW.attempts<OLD.attempts
 OR (OLD.state='verified' AND NEW.state<>'verified')
 OR (NEW.state='verified' AND NOT EXISTS(SELECT 1 FROM native_cctp_attestations a WHERE a.organization_id=NEW.organization_id AND a.workflow_id=NEW.workflow_id))
 THEN RAISE EXCEPTION 'original attestation polling identity and accepted proof cannot reset';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_poll_original_guard BEFORE UPDATE OR DELETE ON native_cctp_attestation_polling FOR EACH ROW EXECUTE FUNCTION native_cctp_poll_original_guard();
CREATE UNIQUE INDEX native_cctp_one_poll_completion ON native_cctp_attestation_attempts(workflow_id,attempt) WHERE phase<>'claimed';
CREATE TRIGGER native_cctp_poll_attempt_retained BEFORE UPDATE OR DELETE ON native_cctp_attestation_attempts FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_schedule_attestation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 INSERT INTO native_cctp_attestation_polling(organization_id,workflow_id)
 SELECT organization_id,id FROM native_cctp_workflows WHERE organization_id=NEW.organization_id AND id=NEW.workflow_id AND source_network='solana_devnet' AND destination_network='base_sepolia'
 ON CONFLICT DO NOTHING;RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_schedule_attestation AFTER INSERT ON native_cctp_source_archives FOR EACH ROW EXECUTE FUNCTION native_cctp_schedule_attestation();
INSERT INTO native_cctp_attestation_polling(organization_id,workflow_id)
SELECT a.organization_id,a.workflow_id FROM native_cctp_source_archives a JOIN native_cctp_workflows w ON w.organization_id=a.organization_id AND w.id=a.workflow_id
WHERE w.source_network='solana_devnet' AND w.destination_network='base_sepolia';
