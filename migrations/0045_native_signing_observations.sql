CREATE TABLE native_signing_activities (
 organization_id uuid NOT NULL, transfer_id uuid NOT NULL, provider_organization uuid NOT NULL, activity_id uuid NOT NULL,
 original_request_sha256 text NOT NULL, recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(organization_id,transfer_id), UNIQUE(provider_organization,activity_id),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TABLE native_signing_observations (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, transfer_id uuid NOT NULL, activity_id uuid NOT NULL,
 provider_status text NOT NULL, evidence_document text NOT NULL, evidence_sha256 text NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_signing_activities(organization_id,transfer_id),
 UNIQUE(organization_id,transfer_id,provider_status,evidence_sha256)
);
CREATE TRIGGER native_activity_immutable BEFORE UPDATE OR DELETE ON native_signing_activities FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_observation_immutable BEFORE UPDATE OR DELETE ON native_signing_observations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE INDEX native_signing_latest ON native_signing_observations(organization_id,transfer_id,recorded_at DESC,id DESC);
