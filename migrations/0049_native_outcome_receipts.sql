-- Company evidence signatures do not grant customer signing or ledger authority.
CREATE TABLE native_business_assertions (
 ordinal bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),
 source_kind text NOT NULL CHECK(source_kind IN ('checkout','transfer','deposit')),source_id uuid NOT NULL,
 created_by uuid NOT NULL REFERENCES iam_users(id),idempotency_hash text NOT NULL,request_sha256 text NOT NULL,
 kind text NOT NULL CHECK(kind IN ('customer_ledger_credit','business_fulfillment')),
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 supersedes uuid,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),UNIQUE(supersedes),
 FOREIGN KEY(organization_id,supersedes) REFERENCES native_business_assertions(organization_id,id)
);
CREATE TABLE native_outcome_receipts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),environment text NOT NULL CHECK(environment='staging'),
 source_kind text NOT NULL CHECK(source_kind IN ('checkout','transfer','deposit')),source_id uuid NOT NULL,
 source_sha256 text NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL,request_sha256 text NOT NULL,issuer_key_id text NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),UNIQUE(organization_id,source_kind,source_id,source_sha256,issuer_key_id)
);
CREATE INDEX native_receipt_source ON native_outcome_receipts(organization_id,source_kind,source_id,created_at DESC);
CREATE TRIGGER native_assertion_immutable BEFORE UPDATE OR DELETE ON native_business_assertions FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_receipt_immutable BEFORE UPDATE OR DELETE ON native_outcome_receipts FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
