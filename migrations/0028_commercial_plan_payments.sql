-- Genuine Azums membership purchases. These records are separate from historical
-- simulated USD receivables and never represent customer stablecoin principal.
CREATE TABLE commercial_catalogs (
    version text PRIMARY KEY,
    document text NOT NULL,
    document_sha256 text NOT NULL CHECK(document_sha256 ~ '^[a-f0-9]{64}$'),
    published_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE commercial_checkouts (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    buyer_id uuid NOT NULL REFERENCES iam_users(id),
    environment text NOT NULL CHECK(environment IN ('staging','production')),
    catalog_version text NOT NULL REFERENCES commercial_catalogs(version),
    plan_id text NOT NULL,
    plan_document text NOT NULL,
    plan_sha256 text NOT NULL CHECK(plan_sha256 ~ '^[a-f0-9]{64}$'),
    amount_minor numeric(20,0) NOT NULL CHECK(amount_minor>0 AND amount_minor<=18446744073709551615),
    currency text NOT NULL CHECK(currency IN ('NGN','USD','GHS','ZAR','KES')),
    buyer_email text NOT NULL,
    provider_reference text NOT NULL UNIQUE,
    idempotency_hash text NOT NULL,
    request_sha256 text NOT NULL,
    state text NOT NULL CHECK(state IN ('initializing','ready','initialization_unknown','pending','paid','failed','reversed')),
    authorization_cipher bytea,
    lease_owner uuid,
    lease_until timestamptz,
    next_verify_at timestamptz NOT NULL DEFAULT now()+interval '30 seconds',
    last_code text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE(organization_id,environment,idempotency_hash),
    UNIQUE(organization_id,id,provider_reference,amount_minor,currency),
    CHECK((lease_owner IS NULL)=(lease_until IS NULL))
);
CREATE UNIQUE INDEX commercial_one_unresolved_checkout ON commercial_checkouts(organization_id)
    WHERE state IN ('initializing','ready','initialization_unknown','pending');
CREATE INDEX commercial_verify_due ON commercial_checkouts(next_verify_at)
    WHERE state NOT IN ('failed','reversed');

CREATE TABLE commercial_payment_receipts (
    id uuid PRIMARY KEY,
    checkout_id uuid NOT NULL UNIQUE,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    provider_transaction_id text NOT NULL UNIQUE CHECK(provider_transaction_id ~ '^[1-9][0-9]{0,19}$' AND provider_transaction_id::numeric<=18446744073709551615),
    provider_reference text NOT NULL UNIQUE,
    amount_minor numeric(20,0) NOT NULL CHECK(amount_minor>0),
    currency text NOT NULL,
    fees_minor numeric(20,0) CHECK(fees_minor>=0 AND fees_minor<=amount_minor),
    evidence_sha256 text NOT NULL,
    verified_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE(organization_id,id),
    UNIQUE(organization_id,id,currency),
    FOREIGN KEY(organization_id,checkout_id,provider_reference,amount_minor,currency)
        REFERENCES commercial_checkouts(organization_id,id,provider_reference,amount_minor,currency)
);
CREATE TABLE commercial_access_grants (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    receipt_id uuid NOT NULL UNIQUE,
    plan_document text NOT NULL,
    plan_sha256 text NOT NULL,
    valid_from timestamptz NOT NULL,
    valid_until timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY(organization_id,receipt_id) REFERENCES commercial_payment_receipts(organization_id,id),
    CHECK(valid_until>valid_from)
);
CREATE TABLE commercial_access_revocations (
    grant_id uuid PRIMARY KEY REFERENCES commercial_access_grants(id),
    reason text NOT NULL CHECK(reason='provider_payment_reversed'),
    evidence_sha256 text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE commercial_payment_journals (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    receipt_id uuid NOT NULL,
    kind text NOT NULL CHECK(kind IN ('purchase','reversal')),
    currency text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY(organization_id,receipt_id,currency) REFERENCES commercial_payment_receipts(organization_id,id,currency),
    UNIQUE(receipt_id,kind),
    UNIQUE(organization_id,id)
);
CREATE TABLE commercial_payment_entries (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations(id),
    journal_id uuid NOT NULL,
    account text NOT NULL CHECK(account IN ('processor_receivable','processing_fee_expense','deferred_subscription_revenue')),
    direction text NOT NULL CHECK(direction IN ('DEBIT','CREDIT')),
    amount_minor numeric(20,0) NOT NULL CHECK(amount_minor>=0),
    FOREIGN KEY(organization_id,journal_id) REFERENCES commercial_payment_journals(organization_id,id)
);
CREATE TABLE commercial_webhook_inbox (
    id uuid PRIMARY KEY,
    payload_sha256 text NOT NULL UNIQUE,
    payload_cipher bytea NOT NULL,
    signature_scheme text NOT NULL CHECK(signature_scheme IN ('timestamped','legacy')),
    state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','processing','handled','ignored','unknown')),
    attempts integer NOT NULL DEFAULT 0 CHECK(attempts>=0),
    lease_owner uuid,
    lease_until timestamptz,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    received_at timestamptz NOT NULL DEFAULT now(),
    CHECK((lease_owner IS NULL)=(lease_until IS NULL))
);
CREATE INDEX commercial_webhooks_pending ON commercial_webhook_inbox(next_attempt_at)
    WHERE state IN ('pending','processing');

CREATE FUNCTION commercial_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'commercial payment evidence and access history are append only'; END; $$;
DO $$ DECLARE t text; BEGIN
 FOREACH t IN ARRAY ARRAY['commercial_catalogs','commercial_payment_receipts','commercial_access_grants','commercial_access_revocations','commercial_payment_journals','commercial_payment_entries'] LOOP
  EXECUTE format('CREATE TRIGGER commercial_retention BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION commercial_append_only()',t);
 END LOOP;
END; $$;
CREATE FUNCTION commercial_checkout_retention() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'purchase identity is retained'; END IF;
 IF (to_jsonb(NEW)-ARRAY['state','authorization_cipher','lease_owner','lease_until','next_verify_at','last_code','updated_at']) IS DISTINCT FROM
    (to_jsonb(OLD)-ARRAY['state','authorization_cipher','lease_owner','lease_until','next_verify_at','last_code','updated_at'])
 THEN RAISE EXCEPTION 'original purchase identity is immutable'; END IF;
 IF OLD.authorization_cipher IS NOT NULL AND NEW.authorization_cipher IS DISTINCT FROM OLD.authorization_cipher
 THEN RAISE EXCEPTION 'original checkout URL is retained'; END IF;
 IF (OLD.state='paid' AND NEW.state NOT IN ('paid','reversed')) OR (OLD.state='reversed' AND NEW.state<>'reversed')
 THEN RAISE EXCEPTION 'confirmed payment cannot be reset'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER commercial_checkout_history BEFORE UPDATE OR DELETE ON commercial_checkouts FOR EACH ROW EXECUTE FUNCTION commercial_checkout_retention();

CREATE FUNCTION commercial_journal_balanced() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE selected uuid; entries integer; net numeric;
BEGIN
 IF TG_TABLE_NAME='commercial_payment_journals' THEN selected=NEW.id; ELSE selected=NEW.journal_id; END IF;
 SELECT count(*),COALESCE(sum(CASE direction WHEN 'DEBIT' THEN amount_minor ELSE -amount_minor END),0)
 INTO entries,net FROM commercial_payment_entries WHERE journal_id=selected;
 IF entries<2 OR net<>0 THEN RAISE EXCEPTION 'commercial journal is not balanced'; END IF;
 RETURN NULL;
END; $$;
CREATE CONSTRAINT TRIGGER commercial_balanced_entries AFTER INSERT ON commercial_payment_entries
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION commercial_journal_balanced();
CREATE CONSTRAINT TRIGGER commercial_balanced_journals AFTER INSERT ON commercial_payment_journals
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION commercial_journal_balanced();
