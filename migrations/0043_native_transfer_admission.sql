-- Customer-authorized native USDC operations. No customer private keys or
-- provider signing credentials, no mainnet, no dispatch enabled by migration.
CREATE TABLE native_transfer_policies (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id), revision bigint NOT NULL CHECK(revision>0),
 enabled boolean NOT NULL, max_operation_raw numeric(78,0) NOT NULL CHECK(max_operation_raw>0 AND max_operation_raw<=100000000),
 max_daily_raw numeric(78,0) NOT NULL CHECK(max_daily_raw>=max_operation_raw AND max_daily_raw<=1000000000),
 recipients jsonb NOT NULL CHECK(jsonb_typeof(recipients)='array' AND jsonb_array_length(recipients) BETWEEN 1 AND 100),
 wallet_ids jsonb NOT NULL CHECK(jsonb_typeof(wallet_ids)='array' AND jsonb_array_length(wallet_ids) BETWEEN 1 AND 100),
 testnet_unscreened_acknowledged boolean NOT NULL CHECK(testnet_unscreened_acknowledged),
 created_by uuid NOT NULL REFERENCES iam_users(id), created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 expires_at timestamptz NOT NULL, UNIQUE(organization_id,id), UNIQUE(organization_id,revision),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '24 hours')
);
CREATE TRIGGER native_policy_immutable BEFORE UPDATE OR DELETE ON native_transfer_policies FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_transfer_batches (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id), created_by uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL, request_sha256 text NOT NULL, request_document text NOT NULL,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id), UNIQUE(organization_id,idempotency_hash)
);
CREATE TRIGGER native_batch_immutable BEFORE UPDATE OR DELETE ON native_transfer_batches FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_batch_items (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, batch_id uuid NOT NULL, ordinal integer NOT NULL CHECK(ordinal BETWEEN 0 AND 19),
 input_document text NOT NULL, request_sha256 text NOT NULL, idempotency_hash text NOT NULL,
 UNIQUE(organization_id,idempotency_hash), UNIQUE(batch_id,ordinal),
 FOREIGN KEY(organization_id,batch_id) REFERENCES native_transfer_batches(organization_id,id)
);
CREATE TRIGGER native_batch_item_immutable BEFORE UPDATE OR DELETE ON native_batch_items FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_treasury_destinations (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, wallet_id uuid NOT NULL, label text NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id), created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id), UNIQUE(organization_id,wallet_id),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id)
);
CREATE TRIGGER native_treasury_destination_immutable BEFORE UPDATE OR DELETE ON native_treasury_destinations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_transfers (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, wallet_id uuid NOT NULL,
 environment text NOT NULL CHECK(environment='staging'), network text NOT NULL CHECK(network IN ('base_sepolia','solana_devnet')),
 kind text NOT NULL CHECK(kind IN ('payout','treasury','batch_item')),
 merchant_reference text NOT NULL, recipient text NOT NULL,
 amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0 AND amount_raw<=100000000),
 max_fee_raw numeric(78,0) NOT NULL CHECK(max_fee_raw>0),
 policy_id uuid NOT NULL, batch_id uuid,
 plan_document text NOT NULL, plan_sha256 text NOT NULL CHECK(plan_sha256~'^[a-f0-9]{64}$'),
 unsigned_hex text NOT NULL, customer_request text NOT NULL, credential_id text NOT NULL,
 nonce bigint, source_token_account text,
 asset_balance_raw numeric(78,0) NOT NULL, native_balance_raw numeric(78,0) NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id), idempotency_hash text NOT NULL, request_sha256 text NOT NULL,
 state text NOT NULL CHECK(state IN ('awaiting_signature','signing','signing_unknown','signed','dispatching','unknown_outcome','finalized','cancelled_unsigned','expired_unsigned')),
 signing_attempts integer NOT NULL DEFAULT 0 CHECK(signing_attempts BETWEEN 0 AND 1),
 dispatch_attempts integer NOT NULL DEFAULT 0 CHECK(dispatch_attempts BETWEEN 0 AND 1),
 signature_cipher bytea, transaction_id text, finalized_evidence text,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(), expires_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 FOREIGN KEY(organization_id,policy_id) REFERENCES native_transfer_policies(organization_id,id),
 FOREIGN KEY(organization_id,batch_id) REFERENCES native_transfer_batches(organization_id,id),
 UNIQUE(organization_id,id), UNIQUE(organization_id,idempotency_hash), UNIQUE(organization_id,merchant_reference),
 UNIQUE(network,transaction_id),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '5 minutes'),
 CHECK((signature_cipher IS NULL)=(transaction_id IS NULL)),
 CHECK(dispatch_attempts=0 OR signature_cipher IS NOT NULL),
 CHECK(state<>'finalized' OR (signature_cipher IS NOT NULL AND finalized_evidence IS NOT NULL)),
 CHECK(state NOT IN ('cancelled_unsigned','expired_unsigned') OR (signature_cipher IS NULL AND signing_attempts=0 AND dispatch_attempts=0)),
 CHECK(state<>'awaiting_signature' OR (signature_cipher IS NULL AND signing_attempts=0 AND dispatch_attempts=0)),
 CHECK(state NOT IN ('signing','signing_unknown') OR (signature_cipher IS NULL AND signing_attempts=1 AND dispatch_attempts=0)),
 CHECK(state<>'signed' OR (signature_cipher IS NOT NULL AND dispatch_attempts=0)),
 CHECK(state NOT IN ('dispatching','unknown_outcome') OR (signature_cipher IS NOT NULL AND dispatch_attempts=1))
);
-- A Solana source may have one unsettled original message. Different recent
-- blockhashes cannot be used to evade the original intent's retained reservation.
CREATE UNIQUE INDEX native_solana_unsettled ON native_transfers(wallet_id) WHERE network='solana_devnet' AND state NOT IN ('finalized','cancelled_unsigned','expired_unsigned');
CREATE FUNCTION native_transfer_retention() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE k text;
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'native transfer evidence is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','signing_attempts','dispatch_attempts','signature_cipher','transaction_id','finalized_evidence','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','signing_attempts','dispatch_attempts','signature_cipher','transaction_id','finalized_evidence','updated_at']) THEN RAISE EXCEPTION 'original native intent cannot change'; END IF;
 IF NEW.signing_attempts<OLD.signing_attempts OR NEW.dispatch_attempts<OLD.dispatch_attempts THEN RAISE EXCEPTION 'native dispatch fences cannot reset'; END IF;
 FOREACH k IN ARRAY ARRAY['signature_cipher','transaction_id','finalized_evidence'] LOOP
  IF to_jsonb(OLD)->k<>'null'::jsonb AND (to_jsonb(NEW)->k) IS DISTINCT FROM (to_jsonb(OLD)->k) THEN RAISE EXCEPTION 'original native result cannot change'; END IF;
 END LOOP;
 IF NOT (NEW.state=OLD.state OR
  OLD.state='awaiting_signature' AND NEW.state IN ('signing','signed','cancelled_unsigned','expired_unsigned') OR
  OLD.state='signing' AND NEW.state IN ('signing_unknown','signed') OR
  OLD.state='signing_unknown' AND NEW.state='signed' OR
  OLD.state='signed' AND NEW.state IN ('dispatching','finalized') OR
  OLD.state='dispatching' AND NEW.state IN ('unknown_outcome','finalized') OR
  OLD.state='unknown_outcome' AND NEW.state='finalized') THEN RAISE EXCEPTION 'invalid native financial transition'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_transfer_retention BEFORE UPDATE OR DELETE ON native_transfers FOR EACH ROW EXECUTE FUNCTION native_transfer_retention();
CREATE INDEX native_transfers_tenant ON native_transfers(organization_id,created_at DESC,id DESC);
CREATE UNIQUE INDEX native_nonce_original ON native_transfers(wallet_id,nonce) WHERE nonce IS NOT NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned');
