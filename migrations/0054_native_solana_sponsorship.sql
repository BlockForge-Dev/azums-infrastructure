-- Company fee liability only. No customer signing permission or default budget.
CREATE TABLE native_company_fee_approvals (
 id uuid PRIMARY KEY,fee_payer text NOT NULL,document text NOT NULL,
 document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 issued_at timestamptz NOT NULL,expires_at timestamptz NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(id,fee_payer),CHECK(expires_at>issued_at AND expires_at<=issued_at+interval '86400 seconds')
);
CREATE TRIGGER native_company_fee_approval_immutable BEFORE UPDATE OR DELETE ON native_company_fee_approvals FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_company_fee_days (
 fee_payer text NOT NULL,budget_day date NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),PRIMARY KEY(fee_payer,budget_day)
);
CREATE TRIGGER native_company_fee_day_retained BEFORE UPDATE OR DELETE ON native_company_fee_days FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_gas_policies (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),
 revision bigint NOT NULL CHECK(revision>0),enabled boolean NOT NULL,
 daily_limit_lamports numeric(20,0) NOT NULL CHECK(daily_limit_lamports>0 AND daily_limit_lamports<=1000000000),
 per_transfer_limit_lamports numeric(20,0) NOT NULL CHECK(per_transfer_limit_lamports>0 AND per_transfer_limit_lamports<=1000000 AND per_transfer_limit_lamports<=daily_limit_lamports),
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 expires_at timestamptz NOT NULL,idempotency_hash text NOT NULL,request_sha256 text NOT NULL,
 UNIQUE(organization_id,id),UNIQUE(organization_id,revision),UNIQUE(organization_id,idempotency_hash),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '86400 seconds')
);
CREATE TRIGGER native_gas_policy_immutable BEFORE UPDATE OR DELETE ON native_gas_policies FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
ALTER TABLE native_transfers ADD COLUMN company_fee_approval_id uuid,ADD COLUMN company_fee_payer text,ADD COLUMN gas_policy_id uuid;
ALTER TABLE native_transfers ADD CONSTRAINT native_company_fee_binding CHECK(
 (company_fee_approval_id IS NULL)=(company_fee_payer IS NULL) AND
 (company_fee_payer IS NULL)=(gas_policy_id IS NULL) AND
 COALESCE(plan_document::jsonb#>>'{transfer,fee_payer}','')=COALESCE(company_fee_payer,'') AND
 (company_fee_payer IS NULL OR network='solana_devnet')
);
ALTER TABLE native_transfers ADD FOREIGN KEY(company_fee_approval_id,company_fee_payer) REFERENCES native_company_fee_approvals(id,fee_payer),
 ADD FOREIGN KEY(organization_id,gas_policy_id) REFERENCES native_gas_policies(organization_id,id);
CREATE TABLE native_company_fee_reservations (
 transfer_id uuid PRIMARY KEY,organization_id uuid NOT NULL,approval_id uuid NOT NULL,fee_payer text NOT NULL,gas_policy_id uuid NOT NULL,
 budget_day date NOT NULL,maximum_lamports numeric(20,0) NOT NULL CHECK(maximum_lamports>0 AND maximum_lamports<=1000000),
 balance_lamports numeric(20,0) NOT NULL CHECK(balance_lamports>=maximum_lamports AND balance_lamports<=18446744073709551615),
 observation text NOT NULL,observation_sha256 text NOT NULL CHECK(observation_sha256=encode(sha256(convert_to(observation,'UTF8')),'hex')),
 state text NOT NULL DEFAULT 'reserved' CHECK(state IN ('reserved','released','consumed','review')),
 actual_lamports numeric(20,0) CHECK(actual_lamports>=0 AND actual_lamports<=18446744073709551615),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),closed_at timestamptz,
 UNIQUE(organization_id,transfer_id),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id),
 FOREIGN KEY(organization_id,gas_policy_id) REFERENCES native_gas_policies(organization_id,id),
 FOREIGN KEY(approval_id,fee_payer) REFERENCES native_company_fee_approvals(id,fee_payer),
 FOREIGN KEY(fee_payer,budget_day) REFERENCES native_company_fee_days(fee_payer,budget_day),
 CHECK((state='reserved')=(closed_at IS NULL)),
 CHECK((state IN ('reserved','released'))=(actual_lamports IS NULL))
);
CREATE INDEX native_company_fee_quota ON native_company_fee_reservations(fee_payer,budget_day,state);
CREATE INDEX native_company_fee_tenant_quota ON native_company_fee_reservations(organization_id,budget_day,state);
-- A known customer proof survives a paused/expired company signing approval.
-- It is not an executable two-signature transaction and never authorizes retry
-- of the customer's original provider signing request.
CREATE FUNCTION native_company_fee_original_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE t native_transfers;r native_company_fee_reservations;
BEGIN
 IF TG_TABLE_NAME='native_transfers' THEN SELECT * INTO t FROM native_transfers WHERE id=NEW.id;
 ELSE SELECT * INTO t FROM native_transfers WHERE id=NEW.transfer_id;END IF;
 IF t.company_fee_payer IS NULL THEN
  IF EXISTS(SELECT 1 FROM native_company_fee_reservations WHERE transfer_id=t.id) THEN RAISE EXCEPTION 'customer-paid transfer cannot reserve company fees';END IF;
  RETURN NEW;
 END IF;
 SELECT * INTO r FROM native_company_fee_reservations WHERE transfer_id=t.id AND organization_id=t.organization_id;
 IF NOT FOUND OR r.fee_payer<>t.company_fee_payer OR r.approval_id<>t.company_fee_approval_id OR r.gas_policy_id<>t.gas_policy_id OR r.maximum_lamports<>t.max_fee_raw THEN RAISE EXCEPTION 'one exact original company fee reservation required';END IF;
 RETURN NEW;
END; $$;
CREATE CONSTRAINT TRIGGER native_company_fee_transfer_binding AFTER INSERT ON native_transfers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION native_company_fee_original_binding();
CREATE CONSTRAINT TRIGGER native_company_fee_reservation_binding AFTER INSERT ON native_company_fee_reservations DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION native_company_fee_original_binding();
CREATE FUNCTION native_company_fee_reservation_retention() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE t native_transfers;f jsonb;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'original company fee liability is retained';END IF;
 IF (to_jsonb(NEW)-ARRAY['state','actual_lamports','closed_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','actual_lamports','closed_at']) THEN RAISE EXCEPTION 'original company fee admission cannot change';END IF;
 IF to_jsonb(NEW)=to_jsonb(OLD) THEN RETURN NEW;END IF;
 IF OLD.state<>'reserved' OR NEW.state='reserved' THEN RAISE EXCEPTION 'closed company fee liability cannot reset';END IF;
 SELECT * INTO t FROM native_transfers WHERE id=NEW.transfer_id AND organization_id=NEW.organization_id;
 IF NEW.state='released' THEN
  IF t.state NOT IN ('cancelled_unsigned','expired_unsigned') OR t.signature_cipher IS NOT NULL OR t.signing_attempts<>0 OR t.dispatch_attempts<>0 THEN RAISE EXCEPTION 'signed or uncertain company fees cannot be released';END IF;
 ELSE
  f=t.finalized_evidence::jsonb->'network_fee';
  IF (t.state IN ('finalized','finalized_failed') AND f->>'unit'='lamports' AND f->>'complete'='true' AND f->>'sponsored'='true' AND f->>'fee_payer'=NEW.fee_payer AND NEW.actual_lamports IS NOT DISTINCT FROM (f->>'total_raw')::numeric AND (NEW.state='review')=(NEW.actual_lamports>NEW.maximum_lamports)) IS NOT TRUE THEN RAISE EXCEPTION 'exact original finalized company fee evidence required';END IF;
 END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_company_fee_reservation_retained BEFORE UPDATE OR DELETE ON native_company_fee_reservations FOR EACH ROW EXECUTE FUNCTION native_company_fee_reservation_retention();
CREATE FUNCTION native_company_fee_close_original() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE fee numeric;
BEGIN
 IF NEW.company_fee_payer IS NULL OR NEW.state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed') THEN RETURN NEW;END IF;
 PERFORM pg_advisory_xact_lock(hashtextextended('native-company-fee:'||NEW.company_fee_payer,0));
 IF NEW.state IN ('cancelled_unsigned','expired_unsigned') THEN
  UPDATE native_company_fee_reservations SET state='released',closed_at=clock_timestamp() WHERE transfer_id=NEW.id AND state='reserved';
 ELSIF NEW.state IN ('finalized','finalized_failed') THEN
  fee=(NEW.finalized_evidence::jsonb->'network_fee'->>'total_raw')::numeric;
  UPDATE native_company_fee_reservations SET state=CASE WHEN fee>maximum_lamports THEN 'review' ELSE 'consumed' END,actual_lamports=fee,closed_at=clock_timestamp() WHERE transfer_id=NEW.id AND state='reserved';
 END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_company_fee_close_original AFTER UPDATE OF state ON native_transfers FOR EACH ROW EXECUTE FUNCTION native_company_fee_close_original();

-- A completed customer signature can be retained while company approval is paused.
-- This is never permission to repeat the original customer signing activity.
CREATE TABLE native_company_fee_customer_proofs (
 transfer_id uuid PRIMARY KEY,organization_id uuid NOT NULL,
 signature_cipher bytea NOT NULL,signature_sha256 text NOT NULL CHECK(signature_sha256~'^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,transfer_id),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TRIGGER native_company_fee_customer_proof_immutable BEFORE UPDATE OR DELETE ON native_company_fee_customer_proofs FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();

-- The first Solana signature IS its transaction ID. Before dispatch, a sponsored
-- ID would reveal the company's co-signature and let a customer assemble the wire.
-- All public projections must use this helper; internal reconciliation keeps raw ID.
CREATE FUNCTION native_public_transaction_id(t native_transfers) RETURNS text LANGUAGE sql STABLE AS $$
 SELECT CASE WHEN t.company_fee_payer IS NULL OR t.dispatch_attempts>0 OR t.state IN ('finalized','finalized_failed') THEN t.transaction_id ELSE NULL END
$$;
