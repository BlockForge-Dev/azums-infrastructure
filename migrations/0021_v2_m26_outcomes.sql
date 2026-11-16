-- Business obligations over retained fixtures, never native or ERP proof.
CREATE TABLE outcome_obligations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 merchant_reference text NOT NULL,kind text NOT NULL CHECK(kind IN ('order','invoice','payout_obligation')),direction text NOT NULL CHECK(direction IN ('incoming','outgoing')),
 asset_id text NOT NULL,asset_version text NOT NULL,network_id text NOT NULL,destination_reference text NOT NULL,amount_raw text NOT NULL CHECK(amount_raw~'^[1-9][0-9]*$'),
 deadline_epoch bigint NOT NULL,partial_policy text NOT NULL CHECK(partial_policy IN ('require_full','accept_partial')),
 overpayment_policy text NOT NULL CHECK(overpayment_policy IN ('review','accept')),late_policy text NOT NULL CHECK(late_policy IN ('review','accept')),
 require_ledger_ack boolean NOT NULL,checkout_order_id uuid,idempotency_hash text NOT NULL,input_digest text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 revision bigint NOT NULL DEFAULT 0,assessment_revision bigint NOT NULL DEFAULT 0,assessment_sha256 text,assessment text,summary text,
 next_due_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,merchant_reference),UNIQUE(organization_id,idempotency_hash),UNIQUE(organization_id,checkout_order_id),
 FOREIGN KEY(organization_id,checkout_order_id) REFERENCES payment_orders(organization_id,id)
);
CREATE INDEX outcome_due ON outcome_obligations(next_due_at);
CREATE TABLE outcome_allocations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,obligation_id uuid NOT NULL,source_kind text NOT NULL CHECK(source_kind IN ('collection_movement','payout')),
 source_id uuid NOT NULL,amount_raw text NOT NULL CHECK(amount_raw~'^[1-9][0-9]*$'),source_snapshot text NOT NULL,source_snapshot_sha256 text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,obligation_id,source_kind,source_id),
 FOREIGN KEY(organization_id,obligation_id) REFERENCES outcome_obligations(organization_id,id)
);
CREATE INDEX outcome_source_allocations ON outcome_allocations(organization_id,source_kind,source_id);
CREATE FUNCTION outcome_allocation_admission() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE capacity numeric; used numeric; env text;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT environment INTO STRICT env FROM outcome_obligations WHERE organization_id=NEW.organization_id AND id=NEW.obligation_id;
 IF NEW.source_kind='payout' THEN
  SELECT amount_raw::numeric INTO STRICT capacity FROM payouts p WHERE organization_id=NEW.organization_id AND id=NEW.source_id AND environment=env
    AND NOT EXISTS(SELECT 1 FROM fixture_cctp_transfers t WHERE t.organization_id=p.organization_id AND t.source_payout_id=p.id);
 ELSE
  SELECT (m.data->>'amount_raw')::numeric INTO STRICT capacity FROM collection_movements m JOIN collection_registrations r ON r.organization_id=m.organization_id AND r.id=m.registration_id
   WHERE m.organization_id=NEW.organization_id AND m.id=NEW.source_id AND r.environment=env;
 END IF;
 SELECT COALESCE(sum(amount_raw::numeric),0) INTO used FROM outcome_allocations WHERE organization_id=NEW.organization_id AND source_kind=NEW.source_kind AND source_id=NEW.source_id;
 IF used+NEW.amount_raw::numeric>capacity THEN RAISE EXCEPTION 'source units already allocated'; END IF;
 IF (SELECT count(*) FROM outcome_allocations WHERE organization_id=NEW.organization_id AND obligation_id=NEW.obligation_id)>=200 THEN RAISE EXCEPTION 'allocation bound reached'; END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER outcome_allocation_capacity BEFORE INSERT ON outcome_allocations FOR EACH ROW EXECUTE FUNCTION outcome_allocation_admission();
CREATE TABLE outcome_acknowledgements (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,obligation_id uuid NOT NULL,assertion_revision bigint NOT NULL,assessment_revision bigint NOT NULL,assessment_sha256 text NOT NULL,
 status text NOT NULL CHECK(status IN ('accepted','rejected')),ledger_reference text NOT NULL,statement text NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),
 request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,obligation_id,assertion_revision),
 FOREIGN KEY(organization_id,obligation_id) REFERENCES outcome_obligations(organization_id,id)
);
CREATE TABLE outcome_disputes (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,obligation_id uuid NOT NULL,reason text NOT NULL,opened_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,
 opened_at timestamptz NOT NULL DEFAULT clock_timestamp(),revision bigint NOT NULL DEFAULT 0,status text NOT NULL DEFAULT 'open' CHECK(status IN ('open','resolved')),
 resolution text,resolved_by uuid REFERENCES iam_users(id),resolved_at timestamptz,
 UNIQUE(organization_id,id),FOREIGN KEY(organization_id,obligation_id) REFERENCES outcome_obligations(organization_id,id)
);
CREATE UNIQUE INDEX outcome_one_open_dispute ON outcome_disputes(organization_id,obligation_id) WHERE status='open';
CREATE TABLE outcome_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,obligation_id uuid NOT NULL,revision bigint NOT NULL,event_type text NOT NULL,
 payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,obligation_id,revision),FOREIGN KEY(organization_id,obligation_id) REFERENCES outcome_obligations(organization_id,id)
);
CREATE FUNCTION outcome_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'outcome evidence is retained'; END IF;
 IF TG_TABLE_NAME='outcome_obligations' THEN
  IF (to_jsonb(NEW)-ARRAY['revision','assessment_revision','assessment_sha256','assessment','summary','next_due_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['revision','assessment_revision','assessment_sha256','assessment','summary','next_due_at'])
   OR NEW.revision<OLD.revision OR NEW.revision>OLD.revision+1 OR NEW.assessment_revision<OLD.assessment_revision OR NEW.assessment_revision>OLD.assessment_revision+1 THEN RAISE EXCEPTION 'obligation contract immutable'; END IF;
  IF (NEW.assessment,NEW.assessment_sha256) IS DISTINCT FROM (OLD.assessment,OLD.assessment_sha256) AND (NEW.assessment_revision<>OLD.assessment_revision+1 OR NEW.revision<>OLD.revision+1) THEN RAISE EXCEPTION 'assessment needs a new revision'; END IF;
  IF NEW.summary IS DISTINCT FROM OLD.summary AND NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'summary needs a new revision'; END IF;
 ELSIF TG_TABLE_NAME='outcome_disputes' THEN
  IF OLD.status<>'open' OR NEW.status<>'resolved' OR NEW.revision<>OLD.revision+1 OR NEW.resolution IS NULL OR NEW.resolved_by IS NULL OR NEW.resolved_at IS NULL
   OR (to_jsonb(NEW)-ARRAY['status','revision','resolution','resolved_by','resolved_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['status','revision','resolution','resolved_by','resolved_at']) THEN RAISE EXCEPTION 'dispute resolution immutable'; END IF;
 ELSE RAISE EXCEPTION 'outcome fact immutable'; END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER outcome_obligation_guard BEFORE UPDATE OR DELETE ON outcome_obligations FOR EACH ROW EXECUTE FUNCTION outcome_retention_guard();
CREATE TRIGGER outcome_allocation_guard BEFORE UPDATE OR DELETE ON outcome_allocations FOR EACH ROW EXECUTE FUNCTION outcome_retention_guard();
CREATE TRIGGER outcome_ack_guard BEFORE UPDATE OR DELETE ON outcome_acknowledgements FOR EACH ROW EXECUTE FUNCTION outcome_retention_guard();
CREATE TRIGGER outcome_dispute_guard BEFORE UPDATE OR DELETE ON outcome_disputes FOR EACH ROW EXECUTE FUNCTION outcome_retention_guard();
CREATE TRIGGER outcome_event_guard BEFORE UPDATE OR DELETE ON outcome_events FOR EACH ROW EXECUTE FUNCTION outcome_retention_guard();
