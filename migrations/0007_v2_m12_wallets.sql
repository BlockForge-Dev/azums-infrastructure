-- Simulated provisioning records only. No blockchain addresses or customer asset keys.
CREATE TABLE customer_wallets (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 customer_reference text NOT NULL CHECK(customer_reference ~ '^[A-Za-z0-9_-]{2,80}$'),
 network_id text NOT NULL CHECK(network_id IN ('solana-mainnet','base-mainnet')),
 binding_id uuid NOT NULL,
 binding_revision bigint NOT NULL CHECK(binding_revision>=1),
 idempotency_hash text NOT NULL,
 input_digest text NOT NULL,
 provider_request jsonb NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 actor_key_id uuid REFERENCES iam_api_keys(id),
 request_id uuid NOT NULL,
 state text NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','dispatching','unknown_outcome','provisioned_fixture','cancelled_authorization')),
 dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts BETWEEN 0 AND 1),
 lease_owner uuid,
 lease_until timestamptz,
 result_code text NOT NULL DEFAULT 'awaiting_dispatch',
 receipt jsonb,
 created_at timestamptz NOT NULL DEFAULT now(),
 updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,idempotency_hash),
 UNIQUE(organization_id,network_id,customer_reference),
 FOREIGN KEY(organization_id,binding_id) REFERENCES signer_bindings(organization_id,id),
 CHECK((state='provisioned_fixture')=(receipt IS NOT NULL)),
 CHECK((state='dispatching')=(lease_owner IS NOT NULL AND lease_until IS NOT NULL)),
 CHECK((state IN ('queued','cancelled_authorization'))=(dispatch_attempts=0))
);
CREATE INDEX customer_wallets_dispatch ON customer_wallets(environment,state,created_at);
CREATE FUNCTION wallet_immutable_context() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'wallet evidence is retained'; END IF;
 IF (to_jsonb(NEW)-'state'-'dispatch_attempts'-'lease_owner'-'lease_until'-'result_code'-'receipt'-'updated_at') IS DISTINCT FROM
    (to_jsonb(OLD)-'state'-'dispatch_attempts'-'lease_owner'-'lease_until'-'result_code'-'receipt'-'updated_at') THEN
    RAISE EXCEPTION 'wallet request context is immutable';
 END IF;
 IF NOT ((OLD.state='queued' AND NEW.state IN ('dispatching','cancelled_authorization')) OR
         (OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','provisioned_fixture')) OR
         (OLD.state='unknown_outcome' AND NEW.state IN ('unknown_outcome','provisioned_fixture'))) THEN
    RAISE EXCEPTION 'wallet transition forbidden';
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER wallet_context_guard BEFORE UPDATE OR DELETE ON customer_wallets FOR EACH ROW EXECUTE FUNCTION wallet_immutable_context();
