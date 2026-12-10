CREATE TABLE native_webhook_endpoints (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id),
 url text NOT NULL, secret_cipher bytea NOT NULL, active boolean NOT NULL DEFAULT true,
 starts_at timestamptz NOT NULL DEFAULT clock_timestamp(), created_by uuid NOT NULL REFERENCES iam_users(id),
 UNIQUE(organization_id,id), UNIQUE(organization_id,url)
);
CREATE TABLE native_webhook_deliveries (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, endpoint_id uuid NOT NULL, event_id uuid NOT NULL,
 body text NOT NULL, body_sha256 text NOT NULL, sequence integer NOT NULL DEFAULT 0 CHECK(sequence BETWEEN 0 AND 5), replay_of uuid, replay_key text,
 state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','in_flight','delivered','needs_review','disabled')),
 attempts integer NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 8), next_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 lease_id uuid, lease_until timestamptz, last_result text NOT NULL DEFAULT 'not_sent', delivered_at timestamptz,
 FOREIGN KEY(organization_id,endpoint_id) REFERENCES native_webhook_endpoints(organization_id,id),
 FOREIGN KEY(organization_id,event_id) REFERENCES native_financial_events(organization_id,id),
 UNIQUE(endpoint_id,event_id,sequence), UNIQUE(organization_id,replay_key), UNIQUE(organization_id,id), CHECK((lease_id IS NULL)=(lease_until IS NULL)),
 FOREIGN KEY(organization_id,replay_of) REFERENCES native_webhook_deliveries(organization_id,id),
 CHECK((sequence=0 AND replay_of IS NULL AND replay_key IS NULL) OR (sequence>0 AND replay_of IS NOT NULL AND replay_key IS NOT NULL))
);
CREATE TABLE native_webhook_attempts (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, delivery_id uuid NOT NULL,
 ordinal integer NOT NULL CHECK(ordinal BETWEEN 1 AND 8), phase text NOT NULL CHECK(phase IN ('started','completed')), result text NOT NULL, http_status integer CHECK(http_status BETWEEN 100 AND 599), recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,delivery_id) REFERENCES native_webhook_deliveries(organization_id,id),
 UNIQUE(delivery_id,ordinal,phase)
);
CREATE TRIGGER native_webhook_attempt_immutable BEFORE UPDATE OR DELETE ON native_webhook_attempts FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_webhook_endpoint_retention() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' OR (to_jsonb(NEW)-'active') IS DISTINCT FROM (to_jsonb(OLD)-'active') THEN RAISE EXCEPTION 'webhook endpoint identity is retained'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_webhook_endpoint_retention BEFORE UPDATE OR DELETE ON native_webhook_endpoints FOR EACH ROW EXECUTE FUNCTION native_webhook_endpoint_retention();
CREATE FUNCTION native_webhook_delivery_retention() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'webhook evidence is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','attempts','next_at','lease_id','lease_until','last_result','delivered_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','attempts','next_at','lease_id','lease_until','last_result','delivered_at']) OR NEW.attempts<OLD.attempts THEN RAISE EXCEPTION 'original delivery cannot change'; END IF;
 IF OLD.state IN ('delivered','needs_review','disabled') AND to_jsonb(NEW) IS DISTINCT FROM to_jsonb(OLD) THEN RAISE EXCEPTION 'closed delivery cannot reopen'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_webhook_delivery_retention BEFORE UPDATE OR DELETE ON native_webhook_deliveries FOR EACH ROW EXECUTE FUNCTION native_webhook_delivery_retention();
CREATE INDEX native_webhook_due ON native_webhook_deliveries(next_at,id) WHERE state IN ('pending','in_flight');
CREATE FUNCTION native_webhook_enqueue() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE payload text;
BEGIN
 payload=json_build_object('id',NEW.id,'type',NEW.event_type,'organization_id',NEW.organization_id,'environment','staging','recorded_at',NEW.created_at,'data',NEW.document::json)::text;
 INSERT INTO native_webhook_deliveries(id,organization_id,endpoint_id,event_id,body,body_sha256)
 SELECT gen_random_uuid(),NEW.organization_id,e.id,NEW.id,payload,encode(sha256(convert_to(payload,'UTF8')),'hex')
 FROM native_webhook_endpoints e WHERE e.organization_id=NEW.organization_id AND e.active AND e.starts_at<=NEW.created_at;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_webhook_enqueue AFTER INSERT ON native_financial_events FOR EACH ROW EXECUTE FUNCTION native_webhook_enqueue();
