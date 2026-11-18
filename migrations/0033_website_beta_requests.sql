-- Public website enquiries only; no identity, entitlement or financial writes.
CREATE TABLE website_beta_requests (
    id uuid PRIMARY KEY,
    environment text NOT NULL CHECK(environment IN ('local','sandbox','staging','production')),
    key_hash text NOT NULL UNIQUE CHECK(length(key_hash)=64),
    payload_sha256 text NOT NULL CHECK(length(payload_sha256)=64),
    payload_cipher bytea,
    state text NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','dispatching','accepted','unknown','rejected')),
    attempts integer NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 5),
    lease_owner uuid,
    lease_until timestamptz,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    last_code text NOT NULL DEFAULT 'queued' CHECK(last_code IN ('queued','smtp_accepted','smtp_transient','smtp_rejected','transport_unknown','lease_expired','invalid_message','expired')),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK((state='dispatching' AND lease_owner IS NOT NULL AND lease_until IS NOT NULL)
        OR (state<>'dispatching' AND lease_owner IS NULL AND lease_until IS NULL))
);
CREATE INDEX website_beta_requests_queue ON website_beta_requests(next_attempt_at,id) WHERE state='queued';
CREATE INDEX website_beta_requests_retention ON website_beta_requests(created_at) WHERE payload_cipher IS NOT NULL;
CREATE INDEX website_beta_requests_leases ON website_beta_requests(lease_until) WHERE state='dispatching';

CREATE FUNCTION website_beta_request_identity_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF (NEW.id,NEW.environment,NEW.key_hash,NEW.payload_sha256,NEW.created_at)
        IS DISTINCT FROM (OLD.id,OLD.environment,OLD.key_hash,OLD.payload_sha256,OLD.created_at)
        OR (NEW.payload_cipher IS NOT NULL AND NEW.payload_cipher IS DISTINCT FROM OLD.payload_cipher)
        OR NEW.attempts<OLD.attempts THEN
        RAISE EXCEPTION 'website request identity is immutable';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER website_beta_request_identity_immutable BEFORE UPDATE ON website_beta_requests
FOR EACH ROW EXECUTE FUNCTION website_beta_request_identity_immutable();
