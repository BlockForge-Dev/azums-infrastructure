CREATE TABLE iam_users (
    id uuid PRIMARY KEY,
    email text NOT NULL UNIQUE,
    display_name text NOT NULL,
    password_hash text NOT NULL,
    email_verified boolean NOT NULL DEFAULT false,
    mfa_cipher bytea,
    mfa_pending_cipher bytea,
    mfa_pending_until timestamptz,
    mfa_last_step bigint NOT NULL DEFAULT -1,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE iam_sessions (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES iam_users(id),
    token_hash text NOT NULL UNIQUE,
    mfa_verified boolean NOT NULL DEFAULT false,
    expires_at timestamptz NOT NULL DEFAULT now() + interval '8 hours'
);
CREATE TABLE iam_recovery_codes (
    user_id uuid NOT NULL REFERENCES iam_users(id),
    code_hash text NOT NULL,
    PRIMARY KEY(user_id,code_hash)
);
CREATE TABLE organizations (
    id uuid PRIMARY KEY,
    name text NOT NULL,
    status text NOT NULL DEFAULT 'active' CHECK (status IN ('active','suspended')),
    legal_status text NOT NULL DEFAULT 'pending' CHECK (legal_status='pending'),
    production_enabled boolean NOT NULL DEFAULT false CHECK (NOT production_enabled),
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE iam_memberships (
    organization_id uuid NOT NULL REFERENCES organizations(id),
    user_id uuid NOT NULL REFERENCES iam_users(id),
    role text NOT NULL CHECK (role IN ('owner','admin','developer','operator','finance','approver','auditor')),
    active boolean NOT NULL DEFAULT true,
    PRIMARY KEY(organization_id,user_id)
);
CREATE UNIQUE INDEX iam_one_active_owner ON iam_memberships(organization_id) WHERE role='owner' AND active;
CREATE TABLE iam_api_keys (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    created_by uuid NOT NULL REFERENCES iam_users(id),
    name text NOT NULL,
    token_hash text NOT NULL UNIQUE,
    prefix text NOT NULL,
    environment text NOT NULL DEFAULT 'sandbox' CHECK (environment='sandbox'),
    scopes text[] NOT NULL,
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE iam_invitations (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    email text NOT NULL,
    role text NOT NULL CHECK (role IN ('admin','developer','operator','finance','approver','auditor')),
    token_hash text NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL DEFAULT now()+interval '48 hours',
    accepted_at timestamptz,
    created_by uuid NOT NULL REFERENCES iam_users(id)
);
CREATE TABLE iam_email_challenges (
    user_id uuid PRIMARY KEY REFERENCES iam_users(id),
    token_hash text NOT NULL,
    expires_at timestamptz NOT NULL DEFAULT now()+interval '30 minutes',
    consumed_at timestamptz
);
-- Local delivery fixture, not an SMTP delivery certification. Tokens encrypted at rest.
CREATE TABLE iam_mail_outbox (
    id uuid PRIMARY KEY,
    recipient text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('verify_email','invitation')),
    token_cipher bytea NOT NULL,
    delivered_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE iam_audit (
    sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    organization_id uuid REFERENCES organizations(id),
    actor_id uuid NOT NULL,
    action text NOT NULL,
    object_id uuid NOT NULL,
    request_id uuid NOT NULL,
    details jsonb NOT NULL DEFAULT '{}',
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE FUNCTION iam_deny_audit_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'audit events are append only'; END;
$$;
CREATE TRIGGER iam_audit_immutable BEFORE UPDATE OR DELETE ON iam_audit FOR EACH ROW EXECUTE FUNCTION iam_deny_audit_mutation();
CREATE TABLE iam_rate_limits (
    bucket text NOT NULL,
    window_start bigint NOT NULL,
    count integer NOT NULL,
    PRIMARY KEY(bucket,window_start)
);
ALTER TABLE diagnostic_jobs ADD COLUMN organization_id uuid REFERENCES organizations(id);
ALTER TABLE diagnostic_jobs DROP CONSTRAINT diagnostic_jobs_environment_idempotency_key_key;
CREATE UNIQUE INDEX diagnostic_legacy_idempotency ON diagnostic_jobs(environment,idempotency_key) WHERE organization_id IS NULL;
CREATE UNIQUE INDEX diagnostic_tenant_idempotency ON diagnostic_jobs(organization_id,environment,idempotency_key) WHERE organization_id IS NOT NULL;
CREATE INDEX iam_audit_tenant ON iam_audit(organization_id,sequence);
CREATE INDEX iam_api_keys_tenant ON iam_api_keys(organization_id,id);
