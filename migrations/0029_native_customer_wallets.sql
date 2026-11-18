-- Genuine provider identity and observations. Historical fixture tables, ledger
-- entries and financial transition guards remain unchanged.
CREATE TABLE native_provisioning_approvals (
 id uuid PRIMARY KEY,
 environment text NOT NULL CHECK(environment='staging'),
 document_sha256 text NOT NULL CHECK(document_sha256 ~ '^[a-f0-9]{64}$'),
 provider_parent uuid NOT NULL,
 provider_policy uuid NOT NULL UNIQUE,
 issued_epoch bigint NOT NULL,
 expires_epoch bigint NOT NULL,
 maximum_creations integer NOT NULL CHECK(maximum_creations=1),
 created_at timestamptz NOT NULL DEFAULT now(),
 CHECK(expires_epoch>issued_epoch AND expires_epoch-issued_epoch<=3600)
);
CREATE TABLE native_wallet_enrollments (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 created_by uuid NOT NULL REFERENCES iam_users(id),
 environment text NOT NULL CHECK(environment='staging'),
 customer_reference text NOT NULL CHECK(customer_reference ~ '^[A-Za-z0-9_-]{2,80}$'),
 idempotency_hash text NOT NULL CHECK(idempotency_hash ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 challenge text NOT NULL,
 expected_origin text NOT NULL CHECK(expected_origin ~ '^https://'),
 state text NOT NULL CHECK(state IN ('awaiting_credential','dispatching','unknown_outcome','connected','quarantined','expired','cancelled_authorization')),
 credential_id text UNIQUE,
 attestation_sha256 text,
 attestation_cipher bytea,
 approval_id uuid REFERENCES native_provisioning_approvals(id),
 dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts BETWEEN 0 AND 1),
 provider_suborganization uuid UNIQUE,
 provider_wallet uuid UNIQUE,
 provider_customer_root uuid,
 provider_activity uuid,
 last_code text NOT NULL DEFAULT 'customer_passkey_required',
 expires_at timestamptz NOT NULL DEFAULT now()+interval '10 minutes',
 created_at timestamptz NOT NULL DEFAULT now(),
 updated_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,environment,idempotency_hash),
 CHECK((credential_id IS NULL)=(attestation_cipher IS NULL)),
 CHECK((credential_id IS NULL)=(attestation_sha256 IS NULL)),
 CHECK(dispatch_attempts=0 OR (credential_id IS NOT NULL AND approval_id IS NOT NULL)),
 CHECK(state<>'connected' OR (provider_suborganization IS NOT NULL AND provider_wallet IS NOT NULL AND provider_customer_root IS NOT NULL))
);
CREATE UNIQUE INDEX native_one_customer_binding ON native_wallet_enrollments(organization_id,customer_reference)
 WHERE state NOT IN ('expired','cancelled_authorization');
CREATE TABLE native_wallet_accounts (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 enrollment_id uuid NOT NULL,
 environment text NOT NULL CHECK(environment='staging'),
 network text NOT NULL CHECK(network IN ('solana_devnet','base_sepolia')),
 provider_account_id uuid NOT NULL UNIQUE,
 address text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,enrollment_id,network),
 UNIQUE(network,address),
 FOREIGN KEY(organization_id,enrollment_id) REFERENCES native_wallet_enrollments(organization_id,id)
);
CREATE TABLE native_wallet_observations (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 wallet_id uuid NOT NULL,
 document text NOT NULL,
 document_sha256 text NOT NULL CHECK(document_sha256 ~ '^[a-f0-9]{64}$'),
 observed_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id)
);
CREATE INDEX native_wallet_observation_latest ON native_wallet_observations(organization_id,wallet_id,observed_at DESC);
CREATE FUNCTION native_provider_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'native provider identity and observations are retained'; END; $$;
DO $$ DECLARE t text; BEGIN
 FOREACH t IN ARRAY ARRAY['native_provisioning_approvals','native_wallet_accounts','native_wallet_observations'] LOOP
  EXECUTE format('CREATE TRIGGER native_provider_retention BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION native_provider_append_only()',t);
 END LOOP;
END; $$;
CREATE FUNCTION native_enrollment_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native enrollment history is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','approval_id','dispatch_attempts','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','credential_id','attestation_sha256','attestation_cipher','approval_id','dispatch_attempts','provider_suborganization','provider_wallet','provider_customer_root','provider_activity','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original native enrollment context is immutable'; END IF;
 FOREACH k IN ARRAY ARRAY['credential_id','attestation_sha256','attestation_cipher','approval_id','provider_suborganization','provider_wallet','provider_customer_root','provider_activity'] LOOP
  IF to_jsonb(OLD)->k <> 'null'::jsonb AND (to_jsonb(NEW)->k) IS DISTINCT FROM (to_jsonb(OLD)->k)
  THEN RAISE EXCEPTION 'native provider or customer identity cannot be replaced'; END IF;
 END LOOP;
 IF NEW.dispatch_attempts<OLD.dispatch_attempts OR NEW.dispatch_attempts>OLD.dispatch_attempts+1
 THEN RAISE EXCEPTION 'native creation dispatch cannot be reset'; END IF;
 IF NOT (NEW.state=OLD.state OR
   OLD.state='awaiting_credential' AND NEW.state IN ('dispatching','expired','cancelled_authorization') OR
   OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','connected','quarantined') OR
   OLD.state='unknown_outcome' AND NEW.state IN ('connected','quarantined') OR
   OLD.state='connected' AND NEW.state='quarantined')
 THEN RAISE EXCEPTION 'native enrollment transition forbidden'; END IF;
 IF OLD.dispatch_attempts=1 AND NEW.dispatch_attempts<>1 THEN RAISE EXCEPTION 'native creation is never retried'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_enrollment_context BEFORE UPDATE OR DELETE ON native_wallet_enrollments FOR EACH ROW EXECUTE FUNCTION native_enrollment_guard();
