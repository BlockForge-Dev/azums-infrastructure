-- Versioned engineering registry and tenant-scoped read-only source evidence.
CREATE TABLE asset_registry_versions (
    version text PRIMARY KEY,
    sha256 text NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    manifest text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE(version,sha256)
);
CREATE TABLE registry_source_checks (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    registry_version text NOT NULL,
    manifest_sha256 text NOT NULL,
    asset_id text NOT NULL CHECK(asset_id IN ('USDC_SOL','USDT_SOL','USDC_BASE')),
    asset_version text NOT NULL,
    actor_id uuid NOT NULL REFERENCES iam_users(id),
    actor_key_id uuid REFERENCES iam_api_keys(id),
    request_id uuid NOT NULL,
    report jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY(registry_version,manifest_sha256) REFERENCES asset_registry_versions(version,sha256)
);
CREATE INDEX registry_source_checks_org_created ON registry_source_checks(organization_id,created_at DESC);
CREATE FUNCTION registry_evidence_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'registry versions and source evidence are append-only';
END;
$$;
CREATE TRIGGER registry_versions_immutable BEFORE UPDATE OR DELETE ON asset_registry_versions FOR EACH ROW EXECUTE FUNCTION registry_evidence_immutable();
CREATE TRIGGER registry_checks_immutable BEFORE UPDATE OR DELETE ON registry_source_checks FOR EACH ROW EXECUTE FUNCTION registry_evidence_immutable();
