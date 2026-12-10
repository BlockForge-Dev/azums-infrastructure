-- Manual customer review is distinct from external provider clearance.
CREATE TABLE native_compliance_cases (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,wallet_id uuid NOT NULL,
 network text NOT NULL CHECK(network IN ('solana_devnet','base_sepolia')),
 recipient text,reason text NOT NULL CHECK(length(reason) BETWEEN 16 AND 1000),
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 idempotency_hash text NOT NULL,request_sha256 text NOT NULL,
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id)
);
CREATE TABLE native_compliance_reviews (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,case_id uuid NOT NULL,
 revision bigint NOT NULL CHECK(revision=1),disposition text NOT NULL CHECK(disposition='released'),
 reason text NOT NULL CHECK(length(reason) BETWEEN 16 AND 1000),
 reviewed_by uuid NOT NULL REFERENCES iam_users(id),reviewed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 idempotency_hash text NOT NULL,request_sha256 text NOT NULL,
 UNIQUE(case_id,revision),UNIQUE(organization_id,idempotency_hash),
 FOREIGN KEY(organization_id,case_id) REFERENCES native_compliance_cases(organization_id,id)
);
CREATE TRIGGER native_compliance_case_immutable BEFORE UPDATE OR DELETE ON native_compliance_cases FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_compliance_review_immutable BEFORE UPDATE OR DELETE ON native_compliance_reviews FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE VIEW native_compliance_case_states AS SELECT c.*,
 COALESCE(r.revision,0) AS revision,COALESCE(r.disposition,'held') AS disposition
 FROM native_compliance_cases c LEFT JOIN LATERAL(SELECT revision,disposition FROM native_compliance_reviews WHERE organization_id=c.organization_id AND case_id=c.id ORDER BY revision DESC LIMIT 1)r ON true;
CREATE INDEX native_compliance_wallet ON native_compliance_cases(organization_id,wallet_id);
