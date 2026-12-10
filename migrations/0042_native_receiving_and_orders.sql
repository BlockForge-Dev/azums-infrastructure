-- Native provider evidence inside the existing identity/financial database.
-- No fixture promotion, customer ledger credit, signing or money authority.
CREATE TABLE native_receiving_accounts (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, wallet_id uuid NOT NULL,
 environment text NOT NULL CHECK(environment='staging'),
 network text NOT NULL CHECK(network IN ('solana_devnet','base_sepolia')),
 asset text NOT NULL CHECK(asset='USDC'), token_identifier text NOT NULL, decimals integer NOT NULL CHECK(decimals=6),
 address text NOT NULL, owner_address text NOT NULL, activation_position bigint NOT NULL CHECK(activation_position>=0),
 proof_document text NOT NULL, proof_sha256 text NOT NULL CHECK(proof_sha256~'^[a-f0-9]{64}$'),
 created_by uuid NOT NULL REFERENCES iam_users(id), idempotency_hash text NOT NULL, request_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id), UNIQUE(organization_id,environment,idempotency_hash),
 UNIQUE(environment,network,address), UNIQUE(organization_id,wallet_id,asset),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id)
);
CREATE TABLE native_receiving_polling (
 receiving_id uuid PRIMARY KEY REFERENCES native_receiving_accounts(id),
 next_poll_at timestamptz NOT NULL DEFAULT clock_timestamp(), lease_id uuid, lease_until timestamptz,
 last_position bigint, last_signature text, scan_before text, pending_head text,
 last_result text NOT NULL DEFAULT 'not_checked', last_success_at timestamptz, failures integer NOT NULL DEFAULT 0,
 CHECK((lease_id IS NULL)=(lease_until IS NULL))
);
CREATE FUNCTION native_receiving_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_wallet_accounts a WHERE a.id=NEW.wallet_id AND a.organization_id=NEW.organization_id
  AND a.environment=NEW.environment AND a.network=NEW.network
  AND CASE WHEN a.network='base_sepolia' THEN lower(a.address)=NEW.owner_address AND NEW.address=NEW.owner_address
      ELSE a.address=NEW.owner_address END)
 OR (NEW.network='base_sepolia' AND NEW.token_identifier<>'0x036CbD53842c5426634e7929541eC2318f3dCF7e')
 OR (NEW.network='solana_devnet' AND NEW.token_identifier<>'4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU')
 THEN RAISE EXCEPTION 'native receiving identity does not match customer wallet and exact asset'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_receiving_identity BEFORE INSERT ON native_receiving_accounts FOR EACH ROW EXECUTE FUNCTION native_receiving_identity();
CREATE TABLE native_deposit_lookups (
 organization_id uuid NOT NULL, receiving_id uuid NOT NULL, transaction_id text NOT NULL,
 state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','verified','no_matching_transfer')),
 attempts integer NOT NULL DEFAULT 0, next_lookup_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(receiving_id,transaction_id),
 FOREIGN KEY(organization_id,receiving_id) REFERENCES native_receiving_accounts(organization_id,id)
);
CREATE TABLE native_deposits (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, receiving_id uuid NOT NULL,
 network text NOT NULL, transaction_id text NOT NULL, event_index text NOT NULL,
 sender text NOT NULL, recipient text NOT NULL, token_identifier text NOT NULL,
 amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0 AND amount_raw<=115792089237316195423570985008687907853269984665640564039457584007913129639935),
 decimals integer NOT NULL CHECK(decimals=6), position bigint NOT NULL CHECK(position>0),
 block_hash text, block_time bigint NOT NULL CHECK(block_time>0),
 evidence_sha256 text NOT NULL CHECK(evidence_sha256~'^[a-f0-9]{64}$'),
 evidence_document text NOT NULL, observed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id), UNIQUE(network,transaction_id,event_index),
 FOREIGN KEY(organization_id,receiving_id) REFERENCES native_receiving_accounts(organization_id,id)
);
CREATE TABLE native_payment_orders (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, receiving_id uuid NOT NULL UNIQUE,
 created_by uuid NOT NULL REFERENCES iam_users(id), environment text NOT NULL CHECK(environment='staging'),
 merchant_reference text NOT NULL, title text NOT NULL,
 amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0 AND amount_raw<=115792089237316195423570985008687907853269984665640564039457584007913129639935),
 public_token_hash text NOT NULL UNIQUE, public_token_cipher bytea NOT NULL,
 idempotency_hash text NOT NULL, request_sha256 text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(), expires_at timestamptz NOT NULL,
 UNIQUE(organization_id,id), UNIQUE(organization_id,merchant_reference), UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,receiving_id) REFERENCES native_receiving_accounts(organization_id,id),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '24 hours')
);
CREATE TABLE native_financial_events (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id),
 source_kind text NOT NULL, source_id uuid NOT NULL, event_type text NOT NULL,
 document text NOT NULL, document_sha256 text NOT NULL CHECK(document_sha256~'^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id), UNIQUE(organization_id,source_kind,source_id,event_type,document_sha256)
);
CREATE TABLE native_usage_events (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id),
 source_kind text NOT NULL, source_id uuid NOT NULL, service text NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,source_kind,source_id)
);
CREATE FUNCTION native_financial_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'native financial identity and evidence are immutable'; END; $$;
DO $$ DECLARE t text; BEGIN
 FOREACH t IN ARRAY ARRAY['native_receiving_accounts','native_deposits','native_payment_orders','native_financial_events','native_usage_events'] LOOP
  EXECUTE format('CREATE TRIGGER native_append_only BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION native_financial_append_only()',t);
 END LOOP;
END; $$;
CREATE FUNCTION native_deposit_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_receiving_accounts r WHERE r.id=NEW.receiving_id AND r.organization_id=NEW.organization_id
  AND r.network=NEW.network AND r.address=NEW.recipient AND r.token_identifier=NEW.token_identifier AND r.decimals=NEW.decimals
  AND NEW.position>r.activation_position) THEN RAISE EXCEPTION 'native deposit does not match original receiving account'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_deposit_identity BEFORE INSERT ON native_deposits FOR EACH ROW EXECUTE FUNCTION native_deposit_identity();
CREATE INDEX native_deposits_receiving ON native_deposits(organization_id,receiving_id,position);
CREATE INDEX native_receiving_due ON native_receiving_polling(next_poll_at,receiving_id);
CREATE INDEX native_lookup_due ON native_deposit_lookups(next_lookup_at) WHERE state='pending';
