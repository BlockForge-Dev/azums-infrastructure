-- Additional fee evidence is append-only; original financial outcomes never change.
CREATE TABLE native_transfer_fee_observations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,transfer_id uuid NOT NULL,
 ordinal bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 conflict boolean NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id),
 UNIQUE(organization_id,id),UNIQUE(transfer_id,document_sha256)
);
CREATE TRIGGER native_fee_evidence_immutable BEFORE UPDATE OR DELETE ON native_transfer_fee_observations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_transfer_fee_scheduling (
 organization_id uuid NOT NULL,transfer_id uuid PRIMARY KEY,next_check_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','complete','conflict')),
 attempts integer NOT NULL DEFAULT 0 CHECK(attempts>=0),
 lease_id uuid,lease_until timestamptz,last_result text NOT NULL DEFAULT 'not_observed',
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id),
 CHECK((lease_id IS NULL)=(lease_until IS NULL))
);
CREATE FUNCTION native_fee_schedule_original() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NEW.network='base_sepolia' AND NEW.state IN ('finalized','finalized_failed') THEN
  INSERT INTO native_transfer_fee_scheduling(organization_id,transfer_id) VALUES(NEW.organization_id,NEW.id) ON CONFLICT DO NOTHING;
 END IF;RETURN NEW;
END; $$;
CREATE TRIGGER native_fee_schedule_original AFTER INSERT OR UPDATE OF state ON native_transfers FOR EACH ROW EXECUTE FUNCTION native_fee_schedule_original();
INSERT INTO native_transfer_fee_scheduling(organization_id,transfer_id) SELECT organization_id,id FROM native_transfers WHERE network='base_sepolia' AND state IN ('finalized','finalized_failed') ON CONFLICT DO NOTHING;
CREATE FUNCTION native_fee_schedule_retention() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF TG_OP='DELETE' OR NEW.transfer_id<>OLD.transfer_id OR NEW.organization_id<>OLD.organization_id OR NEW.attempts<OLD.attempts OR OLD.state IN ('complete','conflict') AND to_jsonb(NEW) IS DISTINCT FROM to_jsonb(OLD) THEN RAISE EXCEPTION 'original native fee evidence scheduling is retained';END IF;RETURN NEW;
END; $$;
CREATE TRIGGER native_fee_schedule_retention BEFORE UPDATE OR DELETE ON native_transfer_fee_scheduling FOR EACH ROW EXECUTE FUNCTION native_fee_schedule_retention();
CREATE FUNCTION native_network_fee(org uuid,transfer uuid) RETURNS jsonb LANGUAGE sql STABLE AS $$
 SELECT CASE
  WHEN EXISTS(SELECT 1 FROM native_transfer_fee_observations f WHERE f.organization_id=org AND f.transfer_id=t.id AND f.conflict)
   THEN jsonb_build_object('unit','wei','execution_raw',t.finalized_evidence::jsonb->'network_fee'->>'execution_raw','total_raw',null,'complete',false,'reconciliation_state','review')
  WHEN EXISTS(SELECT 1 FROM native_transfer_fee_observations f WHERE f.organization_id=org AND f.transfer_id=t.id AND NOT f.conflict)
   THEN (SELECT f.document::jsonb->'network_fee' FROM native_transfer_fee_observations f WHERE f.organization_id=org AND f.transfer_id=t.id AND NOT f.conflict ORDER BY f.ordinal DESC LIMIT 1)
  WHEN t.network='base_sepolia' AND t.state IN ('finalized','finalized_failed')
   THEN (t.finalized_evidence::jsonb->'network_fee')||jsonb_build_object('reconciliation_state',CASE WHEN EXISTS(SELECT 1 FROM native_transfer_fee_scheduling s WHERE s.organization_id=org AND s.transfer_id=t.id AND s.attempts>=8) THEN 'review' ELSE 'pending' END)
  ELSE t.finalized_evidence::jsonb->'network_fee' END
 FROM native_transfers t WHERE t.organization_id=org AND t.id=transfer
$$;
