-- Development batch orchestration; child payouts retain their own authority.
CREATE TABLE payout_batches (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 merchant_reference text NOT NULL,idempotency_hash text NOT NULL,input_digest text NOT NULL,item_count integer NOT NULL CHECK(item_count BETWEEN 1 AND 50),
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,
 revision bigint NOT NULL DEFAULT 0,last_fingerprint text,next_due_at timestamptz NOT NULL DEFAULT clock_timestamp(),created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,merchant_reference),UNIQUE(organization_id,idempotency_hash)
);
CREATE TABLE payout_batch_items (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,batch_id uuid NOT NULL,position integer NOT NULL,item_reference text NOT NULL,instruction text NOT NULL,
 current_payout_id uuid,attempt_no integer NOT NULL DEFAULT 0 CHECK(attempt_no BETWEEN 0 AND 8),admission_tries integer NOT NULL DEFAULT 0 CHECK(admission_tries BETWEEN 0 AND 8),
 revision bigint NOT NULL DEFAULT 0,admission_code text NOT NULL DEFAULT 'not_admitted',created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,batch_id,position),UNIQUE(organization_id,batch_id,item_reference),UNIQUE(organization_id,current_payout_id),
 FOREIGN KEY(organization_id,batch_id) REFERENCES payout_batches(organization_id,id),FOREIGN KEY(organization_id,current_payout_id) REFERENCES payouts(organization_id,id),
 CHECK((current_payout_id IS NULL)=(attempt_no=0))
);
CREATE TABLE payout_batch_attempts (
 organization_id uuid NOT NULL,item_id uuid NOT NULL,payout_id uuid NOT NULL,attempt_no integer NOT NULL CHECK(attempt_no BETWEEN 1 AND 8),created_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(organization_id,item_id,attempt_no),UNIQUE(organization_id,payout_id),
 FOREIGN KEY(organization_id,item_id) REFERENCES payout_batch_items(organization_id,id),FOREIGN KEY(organization_id,payout_id) REFERENCES payouts(organization_id,id)
);
CREATE TABLE payout_batch_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,batch_id uuid NOT NULL,revision bigint NOT NULL,snapshot text NOT NULL,snapshot_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,batch_id,revision),FOREIGN KEY(organization_id,batch_id) REFERENCES payout_batches(organization_id,id),
 CHECK((snapshot::jsonb->'actual_payouts_verified') IS NOT DISTINCT FROM '0'::jsonb),CHECK((snapshot::jsonb->'financial_credits') IS NOT DISTINCT FROM '0'::jsonb)
);
CREATE TABLE payout_batch_actions (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,batch_id uuid NOT NULL,idempotency_hash text NOT NULL,input_digest text NOT NULL,result text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,batch_id,idempotency_hash),FOREIGN KEY(organization_id,batch_id) REFERENCES payout_batches(organization_id,id)
);
CREATE FUNCTION payout_batch_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'batch evidence retained'; END IF;
 IF TG_TABLE_NAME='payout_batches' THEN
  IF (to_jsonb(NEW)-ARRAY['revision','last_fingerprint','next_due_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['revision','last_fingerprint','next_due_at']) OR NEW.revision<OLD.revision OR NEW.revision>OLD.revision+1 THEN RAISE EXCEPTION 'batch envelope immutable'; END IF;
  IF NEW.last_fingerprint IS DISTINCT FROM OLD.last_fingerprint AND NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'batch snapshot revision required'; END IF;
 ELSIF TG_TABLE_NAME='payout_batch_items' THEN
  IF (to_jsonb(NEW)-ARRAY['current_payout_id','attempt_no','admission_tries','revision','admission_code']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['current_payout_id','attempt_no','admission_tries','revision','admission_code']) OR NEW.revision<>OLD.revision+1 OR NEW.admission_tries<>OLD.admission_tries+1 OR NEW.attempt_no<OLD.attempt_no OR NEW.attempt_no>OLD.attempt_no+1 THEN RAISE EXCEPTION 'batch item economics/counters immutable'; END IF;
  IF OLD.current_payout_id IS NOT NULL THEN
   IF NOT EXISTS(SELECT 1 FROM payouts p WHERE p.organization_id=OLD.organization_id AND p.id=OLD.current_payout_id AND p.state='expired_fixture' AND p.dispatch_attempts=0 AND p.signed_envelope IS NULL AND NOT p.reservation_held) THEN RAISE EXCEPTION 'prior payout outcome forbids replacement'; END IF;
  END IF;
 ELSE RAISE EXCEPTION 'batch history immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER payout_batch_envelope_guard BEFORE UPDATE OR DELETE ON payout_batches FOR EACH ROW EXECUTE FUNCTION payout_batch_guard();
CREATE TRIGGER payout_batch_item_guard BEFORE UPDATE OR DELETE ON payout_batch_items FOR EACH ROW EXECUTE FUNCTION payout_batch_guard();
CREATE TRIGGER payout_batch_attempt_guard BEFORE UPDATE OR DELETE ON payout_batch_attempts FOR EACH ROW EXECUTE FUNCTION payout_batch_guard();
CREATE TRIGGER payout_batch_event_guard BEFORE UPDATE OR DELETE ON payout_batch_events FOR EACH ROW EXECUTE FUNCTION payout_batch_guard();
CREATE TRIGGER payout_batch_action_guard BEFORE UPDATE OR DELETE ON payout_batch_actions FOR EACH ROW EXECUTE FUNCTION payout_batch_guard();
