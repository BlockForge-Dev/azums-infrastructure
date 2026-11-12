-- Local protocol approval and signer metadata only; no customer asset keys.
CREATE TABLE signer_bindings (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 profile text NOT NULL CHECK(profile IN ('fixture_strict','fixture_observe_only')),
 network_id text NOT NULL CHECK(network_id IN ('solana-mainnet','base-mainnet')),
 wallet_reference text NOT NULL CHECK(wallet_reference ~ '^fixture_wallet_[A-Za-z0-9_]{1,40}$'),
 customer_public_key text NOT NULL CHECK(customer_public_key ~ '^[0-9a-f]{64}$'),
 mode text NOT NULL CHECK(mode IN ('fixture_protocol_signing','observe_only')),
 status text NOT NULL DEFAULT 'challenge' CHECK(status IN ('challenge','connected','disabled','revoked')),
 revision bigint NOT NULL DEFAULT 0,
 capabilities jsonb NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 CHECK ((profile='fixture_strict')=(mode='fixture_protocol_signing'))
);
CREATE TABLE signer_operations (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 binding_id uuid NOT NULL,
 binding_revision bigint NOT NULL,
 kind text NOT NULL CHECK(kind IN ('connect','sign','revoke')),
 approval jsonb NOT NULL,
 approval_digest text NOT NULL,
 expires_at bigint NOT NULL,
 status text NOT NULL DEFAULT 'pending_external_approval' CHECK(status IN ('pending_external_approval','verified_fixture','voided')),
 receipt jsonb,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 actor_key_id uuid REFERENCES iam_api_keys(id),
 request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 received_at timestamptz,
 FOREIGN KEY(organization_id,binding_id) REFERENCES signer_bindings(organization_id,id),
 CHECK((status='verified_fixture')=(receipt IS NOT NULL))
);
CREATE INDEX signer_operations_org_created ON signer_operations(organization_id,created_at DESC);
CREATE FUNCTION signer_immutable_context() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'signer records are retained'; END IF;
 IF TG_TABLE_NAME='signer_bindings' THEN
  IF (to_jsonb(NEW)-'status'-'revision') IS DISTINCT FROM (to_jsonb(OLD)-'status'-'revision') THEN RAISE EXCEPTION 'signer binding context is immutable'; END IF;
 ELSE
  IF (to_jsonb(NEW)-'status'-'receipt'-'received_at') IS DISTINCT FROM (to_jsonb(OLD)-'status'-'receipt'-'received_at') OR OLD.status<>'pending_external_approval' THEN RAISE EXCEPTION 'signer approval and final evidence are immutable'; END IF;
 END IF;
 RETURN NEW;
END;
$$;
CREATE TRIGGER signer_binding_guard BEFORE UPDATE OR DELETE ON signer_bindings FOR EACH ROW EXECUTE FUNCTION signer_immutable_context();
CREATE TRIGGER signer_operation_guard BEFORE UPDATE OR DELETE ON signer_operations FOR EACH ROW EXECUTE FUNCTION signer_immutable_context();
