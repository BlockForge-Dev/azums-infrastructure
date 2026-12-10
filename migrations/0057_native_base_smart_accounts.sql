-- Registration of existing customer-controlled Base smart accounts only.
-- No deployment, signing, gas coverage, transfer or default permission.
CREATE TABLE native_base_code_reviews (
 id uuid PRIMARY KEY,environment text NOT NULL CHECK(environment='staging'),
 document text NOT NULL CHECK(octet_length(document) BETWEEN 2 AND 8192),
 document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 issued_at timestamptz NOT NULL,expires_at timestamptz NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 CHECK(expires_at>issued_at AND expires_at<=issued_at+interval '24 hours'),
 CHECK((document::jsonb->>'purpose'='azums_base_light_v2_code_review'
  AND document::jsonb->>'environment'=environment AND document::jsonb->>'approval_id'=id::text
  AND document::jsonb->>'light_account_release'='dd4187d1d50751cd2b7a6d6079d87c3114b32f98'
  AND document::jsonb->>'factory_code_sha256'~'^[a-f0-9]{64}$'
  AND document::jsonb->>'implementation_code_sha256'~'^[a-f0-9]{64}$'
  AND document::jsonb->>'proxy_code_sha256'~'^[a-f0-9]{64}$'
  AND document::jsonb->>'entry_point_code_sha256'~'^[a-f0-9]{64}$'
  AND to_timestamp((document::jsonb->>'issued_at_epoch')::double precision)=issued_at
  AND to_timestamp((document::jsonb->>'expires_at_epoch')::double precision)=expires_at) IS TRUE)
);
CREATE TRIGGER native_base_code_review_retained BEFORE UPDATE OR DELETE ON native_base_code_reviews FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();

CREATE TABLE native_base_smart_accounts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),
 wallet_id uuid NOT NULL,environment text NOT NULL CHECK(environment='staging'),
 address text NOT NULL CHECK(address~'^0x[a-f0-9]{40}$' AND address<>'0x0000000000000000000000000000000000000000'),
 owner_address text NOT NULL CHECK(owner_address~'^0x[a-f0-9]{40}$' AND owner_address<>'0x0000000000000000000000000000000000000000'),
 salt text NOT NULL CHECK(salt~'^(0|[1-9][0-9]*)$' AND length(salt)<=20 AND salt::numeric<=18446744073709551615),
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 idempotency_hash text NOT NULL,request_sha256 text NOT NULL CHECK(request_sha256~'^[a-f0-9]{64}$'),
 UNIQUE(organization_id,id),UNIQUE(address),UNIQUE(organization_id,wallet_id,salt),UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 CHECK(address<>owner_address)
);
CREATE TRIGGER native_base_smart_account_retained BEFORE UPDATE OR DELETE ON native_base_smart_accounts FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_base_smart_account_binding() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF NOT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id
  WHERE a.id=NEW.wallet_id AND a.organization_id=NEW.organization_id AND a.environment=NEW.environment
  AND a.network='base_sepolia' AND lower(a.address)=NEW.owner_address AND e.state='connected')
 THEN RAISE EXCEPTION 'smart account must retain its original connected customer EOA';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_base_smart_account_binding BEFORE INSERT ON native_base_smart_accounts FOR EACH ROW EXECUTE FUNCTION native_base_smart_account_binding();

CREATE TABLE native_base_account_observations (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,smart_account_id uuid NOT NULL,
 code_review_id uuid NOT NULL REFERENCES native_base_code_reviews(id),
 document text NOT NULL CHECK(octet_length(document) BETWEEN 2 AND 8192),
 document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(smart_account_id,document_sha256),
 FOREIGN KEY(organization_id,smart_account_id) REFERENCES native_base_smart_accounts(organization_id,id)
);
CREATE TRIGGER native_base_account_observation_retained BEFORE UPDATE OR DELETE ON native_base_account_observations FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_base_account_observation_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a native_base_smart_accounts;r native_base_code_reviews;d jsonb;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO a FROM native_base_smart_accounts WHERE organization_id=NEW.organization_id AND id=NEW.smart_account_id;
 SELECT * INTO r FROM native_base_code_reviews WHERE id=NEW.code_review_id;d=NEW.document::jsonb;
 IF (d->>'network'='base_sepolia' AND d->>'account'=a.address AND d->>'owner'=a.owner_address AND d->>'salt'=a.salt
  AND d->>'code_approval_id'=r.id::text AND d->>'code_approval_sha256'=r.document_sha256
  AND d->>'asset'='USDC' AND d->>'decimals'='6' AND d->>'ownership_verified'='true'
  AND d->>'provider_sponsorship_verified'='false' AND d->>'financial_admission_authorized'='false'
  AND d->>'signing_authorization_granted'='false' AND d->>'independent_finality_certified'='false'
  AND d->>'basis'='single_provider_finalized_account_code_and_owner'
  AND d->>'nonce'~'^(0|[1-9][0-9]*)$' AND length(d->>'nonce')<=20 AND (d->>'nonce')::numeric<=18446744073709551615
  AND d->>'usdc_raw'~'^(0|[1-9][0-9]*)$' AND length(d->>'usdc_raw')<=78 AND (d->>'usdc_raw')::numeric<=115792089237316195423570985008687907853269984665640564039457584007913129639935
  AND d->>'native_wei_raw'~'^(0|[1-9][0-9]*)$' AND length(d->>'native_wei_raw')<=78 AND (d->>'native_wei_raw')::numeric<=115792089237316195423570985008687907853269984665640564039457584007913129639935
  AND (d->>'position')::numeric>0 AND d->>'block_hash'~'^0x[a-f0-9]{64}$'
  AND (d->>'observed_at_epoch')::numeric BETWEEN extract(epoch FROM clock_timestamp())-60 AND extract(epoch FROM clock_timestamp())+1
  AND r.issued_at<=clock_timestamp() AND r.expires_at>clock_timestamp()) IS NOT TRUE
 THEN RAISE EXCEPTION 'smart account observation differs from its exact reviewed original';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_base_account_observation_binding BEFORE INSERT ON native_base_account_observations FOR EACH ROW EXECUTE FUNCTION native_base_account_observation_binding();

-- An attached account cannot exist without a corresponding accepted observation.
CREATE FUNCTION native_base_account_requires_observation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_base_account_observations o WHERE o.organization_id=NEW.organization_id AND o.smart_account_id=NEW.id)
 THEN RAISE EXCEPTION 'exact original smart account observation required';END IF;RETURN NEW;
END; $$;
CREATE CONSTRAINT TRIGGER native_base_account_requires_observation AFTER INSERT ON native_base_smart_accounts DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION native_base_account_requires_observation();
