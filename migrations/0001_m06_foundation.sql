CREATE TABLE azums_environment (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    environment text NOT NULL CHECK (environment IN ('local', 'sandbox'))
);

-- M06 diagnostics are not payment intents, financial evidence, or billable usage.
CREATE TABLE diagnostic_jobs (
    id uuid PRIMARY KEY,
    environment text NOT NULL CHECK (environment IN ('local', 'sandbox')),
    idempotency_key text NOT NULL CHECK (length(idempotency_key) BETWEEN 1 AND 128),
    payload_hash text NOT NULL,
    request_id uuid NOT NULL,
    network text NOT NULL CHECK (network IN ('solana', 'base')),
    asset text NOT NULL CHECK (asset IN ('USDC', 'USDT')),
    scenario text NOT NULL CHECK (scenario IN ('success','provider_timeout','worker_error','crash_once')),
    state text NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','running','completed','unknown','failed')),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    lease_owner uuid,
    lease_until timestamptz,
    result_code text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (environment, idempotency_key),
    CHECK (network <> 'base' OR asset <> 'USDT')
);
CREATE INDEX diagnostic_jobs_dispatch ON diagnostic_jobs(environment,state,lease_until,created_at);

CREATE TABLE diagnostic_events (
    sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    job_id uuid NOT NULL REFERENCES diagnostic_jobs(id),
    request_id uuid NOT NULL,
    event_type text NOT NULL,
    evidence_mode text NOT NULL DEFAULT 'simulated' CHECK (evidence_mode = 'simulated'),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE worker_heartbeats (
    worker_id uuid PRIMARY KEY,
    environment text NOT NULL CHECK (environment IN ('local','sandbox')),
    last_seen timestamptz NOT NULL DEFAULT now()
);
