-- Local/sandbox fixture checkout only. No receiving address or financial credit.
-- Generalize the immutable webhook envelope without rewriting M16 event bytes.
-- Future first-retained timestamps use the insertion clock, including lock waits.
-- Historical timestamps remain unchanged; checkout admission rejects used accounts.
ALTER TABLE collection_movements ALTER COLUMN created_at SET DEFAULT clock_timestamp();
CREATE TABLE fixture_webhook_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 source_kind text NOT NULL CHECK(source_kind IN ('collection','payment_order')),source_id uuid NOT NULL,
 event_type text NOT NULL CHECK(event_type IN ('deposit.finalized_fixture','checkout.updated_fixture')),
 payload text NOT NULL,payload_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,source_kind,source_id),
 CHECK((payload::jsonb->>'id') IS NOT DISTINCT FROM id::text),
 CHECK((payload::jsonb->>'organization_id') IS NOT DISTINCT FROM organization_id::text),
 CHECK((payload::jsonb->>'environment') IS NOT DISTINCT FROM environment),
 CHECK((payload::jsonb->>'type') IS NOT DISTINCT FROM event_type),
 CHECK((payload::jsonb->'financial_credit_created') IS NOT DISTINCT FROM 'false'::jsonb),
 CHECK((payload::jsonb->'chain_signature_verified') IS NOT DISTINCT FROM 'false'::jsonb),
 CHECK((source_kind='collection')=(event_type='deposit.finalized_fixture'))
);
INSERT INTO fixture_webhook_events(id,organization_id,environment,source_kind,source_id,event_type,payload,payload_sha256,created_at)
 SELECT id,organization_id,payload::jsonb->>'environment','collection',id,event_type,payload,payload_sha256,created_at FROM collection_events;
ALTER TABLE webhook_deliveries DROP CONSTRAINT webhook_deliveries_organization_id_event_id_fkey;
ALTER TABLE webhook_deliveries ADD FOREIGN KEY(organization_id,event_id) REFERENCES fixture_webhook_events(organization_id,id);

CREATE TABLE merchant_checkout_settings (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 display_name text NOT NULL,accent text NOT NULL CHECK(accent IN ('green','blue','purple')),revision bigint NOT NULL DEFAULT 1,
 created_by uuid NOT NULL REFERENCES iam_users(id),updated_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE payment_orders (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 merchant_reference text NOT NULL,collection_id uuid NOT NULL,source_kind text NOT NULL,stream_id uuid NOT NULL,
 observed_account text NOT NULL,network_id text NOT NULL,asset_id text NOT NULL,asset_version text NOT NULL,token_identifier text NOT NULL,
 amount_raw text NOT NULL CHECK(amount_raw~'^[1-9][0-9]*$'),title text NOT NULL,brand_snapshot jsonb NOT NULL,asset_snapshot jsonb NOT NULL,
 expires_at timestamptz NOT NULL,timing_policy text NOT NULL CHECK(timing_policy='first_retained_fixture_movement'),
 public_token_hash text NOT NULL UNIQUE,public_token_cipher bytea NOT NULL,idempotency_hash text NOT NULL,input_digest text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),actor_key_id uuid REFERENCES iam_api_keys(id),request_id uuid NOT NULL,
 state text NOT NULL CHECK(state IN ('awaiting_payment_fixture','pending_finality_fixture','partially_paid_fixture','paid_fixture','overpaid_fixture','expired_fixture','late_payment_fixture','wrong_asset_fixture','review_fixture')),
 summary jsonb NOT NULL,revision bigint NOT NULL DEFAULT 0,last_fingerprint text,last_error text,next_due_at timestamptz NOT NULL DEFAULT now(),
 created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,merchant_reference),UNIQUE(organization_id,collection_id),UNIQUE(organization_id,network_id,observed_account),UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,collection_id) REFERENCES collection_registrations(organization_id,id),
 CHECK((asset_snapshot->>'asset_id') IS NOT DISTINCT FROM asset_id),
 CHECK((asset_snapshot->>'asset_version') IS NOT DISTINCT FROM asset_version),
 CHECK((asset_snapshot->>'network_id') IS NOT DISTINCT FROM network_id),
 CHECK((asset_snapshot->>'token_identifier') IS NOT DISTINCT FROM token_identifier),
 CHECK((asset_snapshot->'decimals') IS NOT DISTINCT FROM '6'::jsonb),
 CHECK((summary->>'state') IS NOT DISTINCT FROM state),
 CHECK((summary->'financial_credit_created') IS NOT DISTINCT FROM 'false'::jsonb),
 CHECK((summary->'actual_deposit_verified') IS NOT DISTINCT FROM 'false'::jsonb),
 CHECK((summary->'merchant_invoice_settled') IS NOT DISTINCT FROM 'false'::jsonb)
);
CREATE INDEX payment_order_due ON payment_orders(next_due_at);
-- Current allocation projection. Immutable event snapshots retain every revision.
CREATE TABLE order_allocations (
 organization_id uuid NOT NULL,order_id uuid NOT NULL,movement_id uuid NOT NULL,
 classification text NOT NULL CHECK(classification IN ('finalized_on_time','pending_finality','late','wrong_asset','source_hold','conflict','orphaned')),
 snapshot jsonb NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(organization_id,order_id,movement_id),UNIQUE(organization_id,movement_id),
 FOREIGN KEY(organization_id,order_id) REFERENCES payment_orders(organization_id,id),
 FOREIGN KEY(organization_id,movement_id) REFERENCES collection_movements(organization_id,id)
);
CREATE TABLE payment_order_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,order_id uuid NOT NULL,revision bigint NOT NULL,state text NOT NULL,
 allocation_snapshot text NOT NULL,allocation_snapshot_sha256 text NOT NULL,payload text NOT NULL,payload_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),UNIQUE(organization_id,id),UNIQUE(organization_id,order_id,revision),
 FOREIGN KEY(organization_id,order_id) REFERENCES payment_orders(organization_id,id)
);
CREATE FUNCTION checkout_evidence_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'checkout evidence is retained'; END IF;
 IF TG_TABLE_NAME='merchant_checkout_settings' THEN
  IF (to_jsonb(NEW)-'display_name'-'accent'-'revision'-'updated_by'-'request_id'-'updated_at') IS DISTINCT FROM (to_jsonb(OLD)-'display_name'-'accent'-'revision'-'updated_by'-'request_id'-'updated_at') OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'merchant identity/revision immutable'; END IF;
 ELSIF TG_TABLE_NAME='payment_orders' THEN
  IF (to_jsonb(NEW)-'state'-'summary'-'revision'-'last_fingerprint'-'last_error'-'next_due_at'-'updated_at') IS DISTINCT FROM (to_jsonb(OLD)-'state'-'summary'-'revision'-'last_fingerprint'-'last_error'-'next_due_at'-'updated_at') OR NEW.revision<OLD.revision OR NEW.revision>OLD.revision+1 THEN RAISE EXCEPTION 'order economics/link/context immutable'; END IF;
  IF (NEW.state,NEW.summary,NEW.last_fingerprint) IS DISTINCT FROM (OLD.state,OLD.summary,OLD.last_fingerprint) AND NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'order projection revision required'; END IF;
 ELSIF TG_TABLE_NAME='order_allocations' THEN
  IF (to_jsonb(NEW)-'classification'-'snapshot'-'updated_at') IS DISTINCT FROM (to_jsonb(OLD)-'classification'-'snapshot'-'updated_at') THEN RAISE EXCEPTION 'allocation cannot be reassigned'; END IF;
 ELSE RAISE EXCEPTION 'checkout/webhook event immutable';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER fixture_webhook_event_guard BEFORE UPDATE OR DELETE ON fixture_webhook_events FOR EACH ROW EXECUTE FUNCTION checkout_evidence_guard();
CREATE TRIGGER merchant_checkout_guard BEFORE UPDATE OR DELETE ON merchant_checkout_settings FOR EACH ROW EXECUTE FUNCTION checkout_evidence_guard();
CREATE TRIGGER payment_order_guard BEFORE UPDATE OR DELETE ON payment_orders FOR EACH ROW EXECUTE FUNCTION checkout_evidence_guard();
CREATE TRIGGER order_allocation_guard BEFORE UPDATE OR DELETE ON order_allocations FOR EACH ROW EXECUTE FUNCTION checkout_evidence_guard();
CREATE TRIGGER payment_order_event_guard BEFORE UPDATE OR DELETE ON payment_order_events FOR EACH ROW EXECUTE FUNCTION checkout_evidence_guard();
