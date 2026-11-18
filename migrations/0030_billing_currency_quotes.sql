-- Reference quotes never grant payment, renewal or token-signing authorization.
CREATE TABLE commercial_fx_observations (
 id uuid PRIMARY KEY,
 source text NOT NULL CHECK(source='exchangerate-api-open-usd'),
 source_epoch bigint NOT NULL CHECK(source_epoch>0),
 document text NOT NULL CHECK(octet_length(document)<=262144),
 document_sha256 text NOT NULL CHECK(document_sha256 ~ '^[a-f0-9]{64}$'),
 observed_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX commercial_fx_latest ON commercial_fx_observations(observed_at DESC);
CREATE TABLE commercial_currency_quotes (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 created_by uuid NOT NULL REFERENCES iam_users(id),
 environment text NOT NULL CHECK(environment IN ('staging','production')),
 idempotency_hash text NOT NULL CHECK(idempotency_hash ~ '^[a-f0-9]{64}$'),
 request_sha256 text NOT NULL CHECK(request_sha256 ~ '^[a-f0-9]{64}$'),
 catalog_version text NOT NULL,
 plan_id text NOT NULL CHECK(plan_id IN ('launch','growth','scale')),
 interval text NOT NULL CHECK(interval IN ('monthly','annually')),
 catalog_currency text NOT NULL CHECK(catalog_currency='USD'),
 catalog_amount_minor numeric(20,0) NOT NULL CHECK(catalog_amount_minor>0),
 currency text NOT NULL CHECK(currency IN ('USD','NGN','GHS','ZAR','KES','XOF')),
 provider_amount_minor numeric(20,0) NOT NULL CHECK(provider_amount_minor>0 AND provider_amount_minor<=18446744073709551615),
 rate_numerator text NOT NULL CHECK(rate_numerator ~ '^[1-9][0-9]*$'),
 rate_denominator text NOT NULL CHECK(rate_denominator ~ '^[1-9][0-9]*$'),
 fx_observation_id uuid REFERENCES commercial_fx_observations(id),
 document text NOT NULL,
 document_sha256 text NOT NULL CHECK(document_sha256 ~ '^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT now(),
 expires_at timestamptz NOT NULL DEFAULT now()+interval '10 minutes',
 UNIQUE(organization_id,environment,idempotency_hash),
 UNIQUE(organization_id,id),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '10 minutes'),
 CHECK(currency<>'XOF' OR mod(provider_amount_minor,100)=0),
 CHECK((currency='USD')=(fx_observation_id IS NULL))
);
CREATE TRIGGER commercial_fx_retention BEFORE UPDATE OR DELETE ON commercial_fx_observations FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();
CREATE TRIGGER commercial_quote_retention BEFORE UPDATE OR DELETE ON commercial_currency_quotes FOR EACH ROW EXECUTE FUNCTION native_provider_append_only();
