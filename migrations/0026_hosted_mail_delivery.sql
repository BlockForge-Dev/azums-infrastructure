-- Additive transport state for the existing encrypted identity outbox.
-- No financial state or previously applied migration is changed.
CREATE TABLE iam_mail_delivery (
    outbox_id uuid PRIMARY KEY REFERENCES iam_mail_outbox(id),
    state text NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','dispatching','accepted','unknown','rejected','expired')),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
    lease_owner uuid,
    lease_until timestamptz,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    last_code text NOT NULL DEFAULT 'queued' CHECK (last_code IN ('queued','smtp_accepted','smtp_transient','smtp_rejected','transport_unknown','expired','superseded','lease_expired','invalid_message','recipient_not_allowed')),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((state='dispatching' AND lease_owner IS NOT NULL AND lease_until IS NOT NULL)
        OR (state<>'dispatching' AND lease_owner IS NULL AND lease_until IS NULL))
);
CREATE INDEX iam_mail_delivery_ready ON iam_mail_delivery(next_attempt_at,outbox_id) WHERE state='queued';
