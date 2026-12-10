-- Customer-held browser keys are an explicit authorization method. Existing
-- passkey enrollments, transitions, financial state and immutable history stay
-- unchanged. No browser private key or raw signature belongs in these tables.
ALTER TABLE native_wallet_enrollments
 ADD COLUMN authorization_method text NOT NULL DEFAULT 'passkey',
 ADD COLUMN browser_public_key text;
ALTER TABLE native_wallet_enrollments
 ADD CONSTRAINT native_enrollment_authorization_method CHECK(authorization_method IN ('passkey','browser_key')),
 ADD CONSTRAINT native_enrollment_browser_key_context CHECK(
   (authorization_method='passkey' AND browser_public_key IS NULL) OR
   (authorization_method='browser_key' AND browser_public_key IS NOT NULL
     AND browser_public_key ~ '^04[0-9a-f]{128}$'));

-- native_enrollment_guard compares the entire immutable row context, excluding
-- only its existing mutable fields. Both newly added fields are therefore
-- immutable without replacing or weakening that guard. Unverified enrollment
-- keys are deliberately NOT unique: only accepted registration proofs claim a
-- key, so a guessed public key cannot reserve another customer's credential.
CREATE TABLE native_browser_wallet_registrations (
 organization_id uuid NOT NULL,
 enrollment_id uuid NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),
 public_key text NOT NULL CHECK(public_key ~ '^04[0-9a-f]{128}$'),
 public_key_sha256 text NOT NULL CHECK(public_key_sha256 ~ '^[0-9a-f]{64}$'
   AND public_key_sha256=encode(sha256(convert_to(public_key,'UTF8')),'hex')),
 registration_document text NOT NULL CHECK(octet_length(registration_document) BETWEEN 2 AND 32768),
 registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[0-9a-f]{64}$'
   AND registration_sha256=encode(sha256(convert_to(registration_document,'UTF8')),'hex')),
 proof_sha256 text NOT NULL CHECK(proof_sha256 ~ '^[0-9a-f]{64}$'),
 created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
 PRIMARY KEY(organization_id,enrollment_id),
 UNIQUE(public_key),
 UNIQUE(organization_id,enrollment_id,public_key_sha256),
 FOREIGN KEY(organization_id,enrollment_id) REFERENCES native_wallet_enrollments(organization_id,id)
);

CREATE FUNCTION native_browser_registration_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE e native_wallet_enrollments; compressed text;
BEGIN
 SELECT * INTO STRICT e FROM native_wallet_enrollments
  WHERE organization_id=NEW.organization_id AND id=NEW.enrollment_id FOR SHARE;
 compressed=(CASE WHEN right(NEW.public_key,1) IN ('1','3','5','7','9','b','d','f') THEN '03' ELSE '02' END)
   ||substring(NEW.public_key FROM 3 FOR 64);
 IF e.authorization_method<>'browser_key' OR e.created_by<>NEW.created_by
 OR e.browser_public_key IS DISTINCT FROM NEW.public_key
 OR e.credential_id IS DISTINCT FROM compressed
 OR e.attestation_cipher IS NULL
 OR e.attestation_sha256 IS DISTINCT FROM NEW.registration_sha256
 THEN RAISE EXCEPTION 'browser registration must bind the original customer key and verified public registration';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_registration_bound BEFORE INSERT ON native_browser_wallet_registrations
 FOR EACH ROW EXECUTE FUNCTION native_browser_registration_guard();
CREATE TRIGGER native_browser_registration_immutable BEFORE UPDATE OR DELETE ON native_browser_wallet_registrations
 FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_browser_registration_no_truncate BEFORE TRUNCATE ON native_browser_wallet_registrations
 FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();

-- Raw browser assertions are verified by the backend and reduced to their
-- digest. There is no fabricated WebAuthn authenticator counter in this mode.
CREATE TABLE native_browser_wallet_ownership_proofs (
 request_id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 enrollment_id uuid NOT NULL,
 public_key_sha256 text NOT NULL CHECK(public_key_sha256 ~ '^[0-9a-f]{64}$'),
 assertion_sha256 text NOT NULL CHECK(assertion_sha256 ~ '^[0-9a-f]{64}$'),
 verified_at timestamptz NOT NULL DEFAULT statement_timestamp(),
 FOREIGN KEY(organization_id,request_id,enrollment_id,public_key_sha256)
  REFERENCES native_wallet_ownership_requests(organization_id,id,enrollment_id,public_key_sha256),
 FOREIGN KEY(organization_id,enrollment_id,public_key_sha256)
  REFERENCES native_browser_wallet_registrations(organization_id,enrollment_id,public_key_sha256)
);
CREATE FUNCTION native_browser_ownership_proof_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE e native_wallet_enrollments; r native_wallet_ownership_requests; b native_browser_wallet_registrations;
BEGIN
 SELECT * INTO STRICT e FROM native_wallet_enrollments
  WHERE organization_id=NEW.organization_id AND id=NEW.enrollment_id FOR SHARE;
 SELECT * INTO STRICT r FROM native_wallet_ownership_requests
  WHERE organization_id=NEW.organization_id AND id=NEW.request_id;
 SELECT * INTO STRICT b FROM native_browser_wallet_registrations
  WHERE organization_id=NEW.organization_id AND enrollment_id=NEW.enrollment_id;
 IF e.authorization_method<>'browser_key' OR e.state<>'connected'
 OR r.enrollment_id<>e.id OR r.created_by<>e.created_by OR b.created_by<>e.created_by
 OR r.public_key_sha256<>NEW.public_key_sha256 OR b.public_key_sha256<>NEW.public_key_sha256
 OR b.public_key IS DISTINCT FROM e.browser_public_key
 OR r.registration_sha256<>b.registration_sha256 OR e.attestation_sha256 IS DISTINCT FROM b.registration_sha256
 OR r.expires_at<=clock_timestamp() OR NEW.verified_at<r.created_at
 OR NEW.verified_at>clock_timestamp() OR NEW.verified_at>=r.expires_at
 OR NOT EXISTS(SELECT 1 FROM native_wallet_accounts w WHERE w.organization_id=NEW.organization_id
   AND w.id=r.wallet_id AND w.enrollment_id=NEW.enrollment_id)
 THEN RAISE EXCEPTION 'browser ownership proof must bind the live original wallet request and registered customer';END IF;
 RETURN NEW;
END $$;
CREATE TRIGGER native_browser_ownership_proof_bound BEFORE INSERT ON native_browser_wallet_ownership_proofs
 FOR EACH ROW EXECUTE FUNCTION native_browser_ownership_proof_guard();
CREATE TRIGGER native_browser_ownership_proof_immutable BEFORE UPDATE OR DELETE ON native_browser_wallet_ownership_proofs
 FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_browser_ownership_proof_no_truncate BEFORE TRUNCATE ON native_browser_wallet_ownership_proofs
 FOR EACH STATEMENT EXECUTE FUNCTION native_financial_append_only();
