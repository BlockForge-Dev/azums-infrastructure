-- Customer passkey possession is separate from provider provisioning metadata.
CREATE TABLE native_wallet_ownership_requests (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL, enrollment_id uuid NOT NULL, wallet_id uuid NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id), idempotency_hash text NOT NULL,
 original_body text NOT NULL, body_sha256 text NOT NULL CHECK(body_sha256=encode(sha256(convert_to(original_body,'UTF8')),'hex')), registration_sha256 text NOT NULL CHECK(registration_sha256 ~ '^[a-f0-9]{64}$'),
 public_key_sha256 text NOT NULL CHECK(public_key_sha256 ~ '^[a-f0-9]{64}$'), created_at timestamptz NOT NULL DEFAULT statement_timestamp(),
 expires_at timestamptz NOT NULL DEFAULT statement_timestamp()+interval '5 minutes',
 UNIQUE(organization_id,id), UNIQUE(organization_id,id,enrollment_id,public_key_sha256), UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,enrollment_id) REFERENCES native_wallet_enrollments(organization_id,id),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 CHECK(expires_at>created_at AND expires_at-created_at<=interval '5 minutes')
);
CREATE TABLE native_wallet_ownership_proofs (
 request_id uuid PRIMARY KEY, organization_id uuid NOT NULL, enrollment_id uuid NOT NULL,
 assertion_sha256 text NOT NULL CHECK(assertion_sha256 ~ '^[a-f0-9]{64}$'), public_key_sha256 text NOT NULL,
 authenticator_counter bigint NOT NULL CHECK(authenticator_counter BETWEEN 0 AND 4294967295),
 verified_at timestamptz NOT NULL DEFAULT statement_timestamp(),
 FOREIGN KEY(organization_id,request_id,enrollment_id,public_key_sha256) REFERENCES native_wallet_ownership_requests(organization_id,id,enrollment_id,public_key_sha256),
 FOREIGN KEY(organization_id,enrollment_id) REFERENCES native_wallet_enrollments(organization_id,id)
);
CREATE TRIGGER native_ownership_request_immutable BEFORE UPDATE OR DELETE ON native_wallet_ownership_requests FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_ownership_proof_immutable BEFORE UPDATE OR DELETE ON native_wallet_ownership_proofs FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE INDEX native_ownership_latest ON native_wallet_ownership_requests(organization_id,enrollment_id,created_at DESC,id DESC);
