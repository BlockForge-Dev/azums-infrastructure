-- Preserve historical fixture records. Real adapters have separate authority
-- and cannot use fixture tables or their simulated outcomes as live evidence.
ALTER TABLE azums_environment DROP CONSTRAINT azums_environment_environment_check;
ALTER TABLE azums_environment ADD CONSTRAINT azums_environment_environment_check
    CHECK (environment IN ('local','sandbox','staging','production'));

ALTER TABLE iam_api_keys DROP CONSTRAINT iam_api_keys_environment_check;
ALTER TABLE iam_api_keys ADD CONSTRAINT iam_api_keys_environment_check
    CHECK (environment IN ('sandbox','staging','production'));

CREATE TABLE deployment_promotions (
    id uuid PRIMARY KEY,
    previous_environment text NOT NULL,
    environment text NOT NULL CHECK(environment IN ('staging','production')),
    backup_sha256 text NOT NULL CHECK(backup_sha256 ~ '^[a-f0-9]{64}$'),
    source_commit text NOT NULL CHECK(source_commit ~ '^[a-f0-9]{40}$'),
    promoted_at timestamptz NOT NULL DEFAULT now(),
    CHECK(previous_environment <> environment)
);
