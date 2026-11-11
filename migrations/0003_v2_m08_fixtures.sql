-- Development fixtures only. No balances, customer wallets, keys or asset signing.
CREATE TABLE fixture_transactions (
    environment text NOT NULL CHECK (environment IN ('local', 'sandbox')),
    intent_id uuid NOT NULL,
    intent_digest text NOT NULL,
    fixture_tx_id text NOT NULL,
    intent jsonb NOT NULL,
    PRIMARY KEY (environment, intent_id),
    UNIQUE (environment, fixture_tx_id)
);
CREATE TABLE fixture_events (
    sequence bigserial PRIMARY KEY,
    environment text NOT NULL,
    fixture_tx_id text NOT NULL,
    phase text NOT NULL CHECK (phase IN ('observed','confirmed','finalized','unknown','failed','invalidated')),
    UNIQUE (environment, fixture_tx_id, phase),
    FOREIGN KEY (environment, fixture_tx_id) REFERENCES fixture_transactions (environment, fixture_tx_id)
);
CREATE INDEX fixture_events_environment_sequence ON fixture_events (environment, sequence);
CREATE TABLE fixture_indexer_cursors (
    environment text PRIMARY KEY CHECK (environment IN ('local','sandbox')),
    source_origin text NOT NULL,
    last_sequence bigint NOT NULL DEFAULT 0 CHECK (last_sequence >= 0),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE fixture_observations (
    environment text NOT NULL,
    source_sequence bigint NOT NULL,
    fixture_tx_id text NOT NULL,
    intent_id uuid NOT NULL,
    phase text NOT NULL CHECK (phase IN ('observed','confirmed','finalized','unknown','failed','invalidated')),
    event jsonb NOT NULL,
    PRIMARY KEY (environment, source_sequence),
    UNIQUE (environment, fixture_tx_id, phase)
);
