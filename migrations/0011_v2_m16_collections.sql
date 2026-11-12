-- Retained RPC-fixture collections and authenticated local webhook delivery only.
-- No real deposit verification, receiving-address ownership or financial credit.
CREATE TABLE collection_controls (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 paused boolean NOT NULL DEFAULT false,revision bigint NOT NULL DEFAULT 0,last_fingerprint text,last_error text,
 next_due_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE collection_registrations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 destination_id uuid NOT NULL,source_kind text NOT NULL CHECK(source_kind IN ('solana_fixture','base_fixture')),stream_id uuid NOT NULL,
 observed_account text NOT NULL,network_id text NOT NULL,asset_id text NOT NULL,asset_version text NOT NULL,customer_reference text NOT NULL,
 idempotency_hash text NOT NULL,input_digest text NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),UNIQUE(organization_id,id),UNIQUE(organization_id,destination_id),UNIQUE(organization_id,network_id,asset_id,observed_account),UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,destination_id) REFERENCES fixture_deposit_destinations(organization_id,id)
);
CREATE TABLE collection_movements (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),network_id text NOT NULL,event_key text NOT NULL,
 state text NOT NULL CHECK(state IN ('unmatched','pending_finality_fixture','orphaned_fixture','attributed_fixture','evidence_conflict')),
 reason text NOT NULL,data jsonb NOT NULL,source_evidence jsonb NOT NULL,registration_id uuid,event_id uuid,
 created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,network_id,event_key),FOREIGN KEY(organization_id,registration_id) REFERENCES collection_registrations(organization_id,id)
);
CREATE TABLE collection_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,movement_id uuid NOT NULL,event_type text NOT NULL CHECK(event_type='deposit.finalized_fixture'),
 payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,movement_id),FOREIGN KEY(organization_id,movement_id) REFERENCES collection_movements(organization_id,id)
);
CREATE TABLE webhook_endpoints (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 name text NOT NULL,receiver text NOT NULL CHECK(receiver='local_fixture'),secret_cipher bytea NOT NULL,idempotency_hash text NOT NULL,input_digest text NOT NULL,
 enabled boolean NOT NULL DEFAULT true,scenario text NOT NULL DEFAULT 'accept' CHECK(scenario IN ('accept','outage','ack_lost_once','permanent_error','crash_after_dispatch')),
 revision bigint NOT NULL DEFAULT 0,created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash)
);
CREATE TABLE webhook_deliveries (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,endpoint_id uuid NOT NULL,event_id uuid NOT NULL,
 state text NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','dispatching','delivered','retry_scheduled','dead_letter','blocked_authority')),
 attempts integer NOT NULL DEFAULT 0,cycle_attempts integer NOT NULL DEFAULT 0,revision bigint NOT NULL DEFAULT 0,
 lease_owner uuid,lease_until timestamptz,next_due_at timestamptz NOT NULL DEFAULT now(),last_error text,
 created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,endpoint_id,event_id),
 FOREIGN KEY(organization_id,endpoint_id) REFERENCES webhook_endpoints(organization_id,id),FOREIGN KEY(organization_id,event_id) REFERENCES collection_events(organization_id,id),
 CHECK((state='dispatching')=(lease_owner IS NOT NULL AND lease_until IS NOT NULL))
);
CREATE INDEX webhook_due ON webhook_deliveries(next_due_at) WHERE state IN ('queued','retry_scheduled','dispatching');
CREATE TABLE webhook_delivery_attempts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,delivery_id uuid NOT NULL,ordinal integer NOT NULL,lease_owner uuid NOT NULL,
 payload_sha256 text NOT NULL,state text NOT NULL DEFAULT 'started' CHECK(state IN ('started','acknowledged','failed','unknown')),
 result_code text,started_at timestamptz NOT NULL DEFAULT now(),completed_at timestamptz,
 UNIQUE(organization_id,delivery_id,ordinal),FOREIGN KEY(organization_id,delivery_id) REFERENCES webhook_deliveries(organization_id,id)
);
CREATE TABLE webhook_fixture_receipts (
 organization_id uuid NOT NULL,endpoint_id uuid NOT NULL,event_id uuid NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,
 request_count integer NOT NULL DEFAULT 1,effect_count integer NOT NULL DEFAULT 1 CHECK(effect_count=1),
 last_timestamp text NOT NULL,last_signature text NOT NULL,first_received_at timestamptz NOT NULL DEFAULT now(),last_received_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(organization_id,endpoint_id,event_id),FOREIGN KEY(organization_id,endpoint_id) REFERENCES webhook_endpoints(organization_id,id)
);
CREATE FUNCTION collection_evidence_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'collection/webhook evidence is retained'; END IF;
 IF TG_TABLE_NAME='collection_controls' THEN
  IF NEW.organization_id<>OLD.organization_id OR NEW.environment<>OLD.environment OR NEW.revision<OLD.revision THEN RAISE EXCEPTION 'control identity/revision immutable'; END IF;
 ELSIF TG_TABLE_NAME='collection_movements' THEN
  IF (to_jsonb(NEW)-'state'-'reason'-'data'-'source_evidence'-'registration_id'-'event_id'-'updated_at') IS DISTINCT FROM (to_jsonb(OLD)-'state'-'reason'-'data'-'source_evidence'-'registration_id'-'event_id'-'updated_at') OR (OLD.event_id IS NOT NULL AND (NEW.event_id IS DISTINCT FROM OLD.event_id OR NEW.registration_id IS DISTINCT FROM OLD.registration_id OR NEW.data IS DISTINCT FROM OLD.data)) THEN RAISE EXCEPTION 'movement identity/final attribution immutable'; END IF;
 ELSIF TG_TABLE_NAME='webhook_endpoints' THEN
  IF (to_jsonb(NEW)-'enabled'-'scenario'-'revision') IS DISTINCT FROM (to_jsonb(OLD)-'enabled'-'scenario'-'revision') OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'endpoint identity/secret immutable'; END IF;
 ELSIF TG_TABLE_NAME='webhook_deliveries' THEN
  IF (to_jsonb(NEW)-'state'-'attempts'-'cycle_attempts'-'revision'-'lease_owner'-'lease_until'-'next_due_at'-'last_error'-'updated_at') IS DISTINCT FROM (to_jsonb(OLD)-'state'-'attempts'-'cycle_attempts'-'revision'-'lease_owner'-'lease_until'-'next_due_at'-'last_error'-'updated_at') OR NEW.revision<>OLD.revision+1 OR NEW.attempts<OLD.attempts THEN RAISE EXCEPTION 'delivery identity/counters immutable'; END IF;
 ELSIF TG_TABLE_NAME='webhook_delivery_attempts' THEN
  IF OLD.state<>'started' OR NEW.state='started' OR NEW.completed_at IS NULL OR (to_jsonb(NEW)-'state'-'result_code'-'completed_at') IS DISTINCT FROM (to_jsonb(OLD)-'state'-'result_code'-'completed_at') THEN RAISE EXCEPTION 'dispatch/final attempt evidence immutable'; END IF;
 ELSIF TG_TABLE_NAME='webhook_fixture_receipts' THEN
  IF (to_jsonb(NEW)-'request_count'-'last_timestamp'-'last_signature'-'last_received_at') IS DISTINCT FROM (to_jsonb(OLD)-'request_count'-'last_timestamp'-'last_signature'-'last_received_at') OR NEW.request_count<>OLD.request_count+1 THEN RAISE EXCEPTION 'consumer identity/effect immutable'; END IF;
 ELSE RAISE EXCEPTION 'collection registration/event immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER collection_control_guard BEFORE UPDATE OR DELETE ON collection_controls FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER collection_registration_guard BEFORE UPDATE OR DELETE ON collection_registrations FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER collection_movement_guard BEFORE UPDATE OR DELETE ON collection_movements FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER collection_event_guard BEFORE UPDATE OR DELETE ON collection_events FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER webhook_endpoint_guard BEFORE UPDATE OR DELETE ON webhook_endpoints FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER webhook_delivery_guard BEFORE UPDATE OR DELETE ON webhook_deliveries FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER webhook_attempt_guard BEFORE UPDATE OR DELETE ON webhook_delivery_attempts FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
CREATE TRIGGER webhook_receipt_guard BEFORE UPDATE OR DELETE ON webhook_fixture_receipts FOR EACH ROW EXECUTE FUNCTION collection_evidence_guard();
