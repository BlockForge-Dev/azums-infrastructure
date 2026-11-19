-- Measurements of actual worker polls. These are not payment success counts.
CREATE TABLE service_heartbeats (
 environment text NOT NULL CHECK(environment IN ('staging','production')),
 service text NOT NULL CHECK(service IN ('payment-worker','mail-worker','native-observer')),
 instance_id uuid NOT NULL,
 observed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 last_check_success boolean NOT NULL,
 detail_code text NOT NULL CHECK(detail_code IN ('poll_complete','provider_deferred','delivery_deferred','not_configured','no_customer_wallets','observations_complete')),
 consecutive_failures bigint NOT NULL DEFAULT 0 CHECK(consecutive_failures>=0),
 PRIMARY KEY(environment,service)
);
