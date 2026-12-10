-- Rotating a disabled destination retains its old secret, deliveries and audit.
-- Concurrent active registrations for the same tenant and URL remain forbidden.
ALTER TABLE native_webhook_endpoints
    DROP CONSTRAINT native_webhook_endpoints_organization_id_url_key;
CREATE UNIQUE INDEX native_webhook_active_destination
    ON native_webhook_endpoints(organization_id,url) WHERE active;
