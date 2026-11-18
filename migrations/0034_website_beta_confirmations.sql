-- Separate delivery fence: support notification and applicant acknowledgement cannot replay each other.
-- Existing requests are deliberately not backfilled or emailed.
CREATE TABLE website_beta_confirmations (
    id uuid PRIMARY KEY REFERENCES website_beta_requests(id),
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
CREATE INDEX website_beta_confirmations_queue ON website_beta_confirmations(next_attempt_at,id) WHERE state='queued';
CREATE INDEX website_beta_confirmations_leases ON website_beta_confirmations(lease_until) WHERE state='dispatching';
CREATE FUNCTION website_beta_confirmation_identity_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF (NEW.id,NEW.created_at) IS DISTINCT FROM (OLD.id,OLD.created_at) OR NEW.attempts<OLD.attempts THEN
        RAISE EXCEPTION 'website confirmation identity is immutable';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER website_beta_confirmation_identity_immutable BEFORE UPDATE ON website_beta_confirmations
FOR EACH ROW EXECUTE FUNCTION website_beta_confirmation_identity_immutable();
