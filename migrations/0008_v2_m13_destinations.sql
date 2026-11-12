-- Fixture-only attribution. No receiving addresses, token accounts or financial credits.
CREATE TABLE fixture_deposit_destinations (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 wallet_id uuid NOT NULL,
 customer_reference text NOT NULL,
 network_id text NOT NULL,
 asset_id text NOT NULL,
 asset_version text NOT NULL,
 token_identifier text NOT NULL,
 provider_wallet_reference text NOT NULL CHECK(provider_wallet_reference ~ '^fixture_provisioned_[0-9a-f]{32}$'),
 model text NOT NULL CHECK(model='fixture_wallet_asset'),
 idempotency_hash text NOT NULL,
 input_digest text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 actor_key_id uuid REFERENCES iam_api_keys(id),
 request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,idempotency_hash),
 UNIQUE(organization_id,wallet_id,asset_id,asset_version),
 UNIQUE(organization_id,network_id,provider_wallet_reference,token_identifier),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES customer_wallets(organization_id,id)
);
CREATE TABLE fixture_deposit_observations (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 destination_id uuid NOT NULL,
 event_id uuid NOT NULL,
 input_digest text NOT NULL,
 amount_raw text NOT NULL CHECK(amount_raw ~ '^[1-9][0-9]*$'),
 account_status text NOT NULL CHECK(account_status IN ('fixture_funded','fixture_unfunded','fixture_rent_required')),
 status text NOT NULL CHECK(status IN ('attributed_fixture','blocked_fixture_unfunded','blocked_fixture_rent_required')),
 created_by uuid NOT NULL REFERENCES iam_users(id),
 actor_key_id uuid REFERENCES iam_api_keys(id),
 request_id uuid NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 UNIQUE(organization_id,id),
 UNIQUE(organization_id,event_id),
 FOREIGN KEY(organization_id,destination_id) REFERENCES fixture_deposit_destinations(organization_id,id)
);
CREATE FUNCTION fixture_destination_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'fixture destination mapping and observations are retained and immutable'; END;
$$;
CREATE TRIGGER fixture_destination_guard BEFORE UPDATE OR DELETE ON fixture_deposit_destinations FOR EACH ROW EXECUTE FUNCTION fixture_destination_immutable();
CREATE TRIGGER fixture_observation_guard BEFORE UPDATE OR DELETE ON fixture_deposit_observations FOR EACH ROW EXECUTE FUNCTION fixture_destination_immutable();
