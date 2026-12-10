-- Canonical native completions, separate from historical simulation billing.
-- Checkout parents absorb their deposits and any same-workspace transfer leg.
CREATE VIEW native_completed_operations AS
 SELECT u.organization_id,'checkout'::text AS kind,o.id AS source_id,u.recorded_at AS completed_at,r.wallet_id,r.network
 FROM native_usage_events u JOIN native_payment_orders o ON o.id=u.source_id AND o.organization_id=u.organization_id
 JOIN native_receiving_accounts r ON r.id=o.receiving_id AND r.organization_id=o.organization_id
 JOIN native_receiving_polling p ON p.receiving_id=r.id
 WHERE u.source_kind='checkout' AND u.service='checkout' AND p.last_result<>'evidence_conflict'
 UNION ALL
 SELECT t.organization_id,t.kind,t.id,u.recorded_at,t.wallet_id,t.network
 FROM native_transfers t JOIN native_usage_events u ON u.organization_id=t.organization_id AND u.source_id=t.id AND u.source_kind='transfer'
 WHERE t.state='finalized' AND t.finalized_evidence IS NOT NULL
 AND NOT EXISTS(SELECT 1 FROM native_payment_orders o JOIN native_receiving_accounts r ON r.organization_id=o.organization_id AND r.id=o.receiving_id
  WHERE o.organization_id=t.organization_id AND r.network=t.network
  AND CASE WHEN t.network='base_sepolia' THEN lower(r.address)=lower(t.recipient)
      ELSE r.address=t.plan_document::jsonb->'transfer'->'destination'->>'address' END)
 UNION ALL
 SELECT d.organization_id,'collection',d.id,d.observed_at,r.wallet_id,d.network
 FROM native_deposits d JOIN native_receiving_accounts r ON r.id=d.receiving_id AND r.organization_id=d.organization_id
 JOIN native_receiving_polling p ON p.receiving_id=r.id
 WHERE p.last_result<>'evidence_conflict'
 AND NOT EXISTS(SELECT 1 FROM native_payment_orders o WHERE o.organization_id=d.organization_id AND o.receiving_id=d.receiving_id)
 AND NOT EXISTS(SELECT 1 FROM native_transfers t WHERE t.organization_id=d.organization_id AND t.network=d.network AND t.transaction_id=d.transaction_id);
CREATE TABLE commercial_native_usage_invoices (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id), environment text NOT NULL CHECK(environment='staging'),
 created_by uuid NOT NULL REFERENCES iam_users(id), idempotency_hash text NOT NULL, request_sha256 text NOT NULL,
 period text NOT NULL CHECK(period ~ '^[0-9]{4}-(0[1-9]|1[0-2])$'), plan_id text NOT NULL CHECK(plan_id IN ('launch','growth','scale')),
 pricing_version text NOT NULL, usage_sha256 text NOT NULL CHECK(usage_sha256 ~ '^[a-f0-9]{64}$'),
 document text NOT NULL, document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 state text NOT NULL DEFAULT 'proposed' CHECK(state='proposed'), created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id), UNIQUE(organization_id,idempotency_hash), UNIQUE(organization_id,period,plan_id,pricing_version,usage_sha256)
);
CREATE TRIGGER native_usage_invoice_immutable BEFORE UPDATE OR DELETE ON commercial_native_usage_invoices FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
