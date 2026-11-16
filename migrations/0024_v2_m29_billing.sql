-- Fixture infrastructure billing only. Never customer token principal or live revenue.
CREATE TABLE billing_accounts (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),environment text NOT NULL CHECK(environment IN ('local','sandbox')),
 started_at timestamptz NOT NULL DEFAULT clock_timestamp(),revision bigint NOT NULL DEFAULT 0,
 dunning_state text NOT NULL DEFAULT 'ACTIVE' CHECK(dunning_state IN ('ACTIVE','GRACE','OVERDUE')),next_due_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE billing_subscriptions (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),revision bigint NOT NULL,
 effective_at timestamptz NOT NULL DEFAULT clock_timestamp(),price_version text NOT NULL,tax_version text NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL,created_by uuid REFERENCES iam_users(id),request_id uuid,
 UNIQUE(organization_id,id),UNIQUE(organization_id,revision)
);
CREATE TABLE billing_admissions (
 organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),month_start bigint NOT NULL,
 source_kind text NOT NULL,source_id uuid NOT NULL,subscription_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(organization_id,source_kind,source_id),FOREIGN KEY(organization_id,subscription_id) REFERENCES billing_subscriptions(organization_id,id)
);
CREATE INDEX billing_admission_month ON billing_admissions(organization_id,month_start);
CREATE TABLE billing_usage_events (
 id uuid PRIMARY KEY,ordinal bigserial NOT NULL,organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),environment text NOT NULL,
 meter text NOT NULL,source_kind text NOT NULL,source_id uuid NOT NULL,source_at timestamptz NOT NULL,month_start bigint NOT NULL,
 subscription_id uuid NOT NULL,quantity bigint NOT NULL CHECK(quantity=1),included_quantity bigint NOT NULL CHECK(included_quantity IN (0,1)),
 document text NOT NULL,document_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,meter,source_kind,source_id),
 FOREIGN KEY(organization_id,subscription_id) REFERENCES billing_subscriptions(organization_id,id)
);
CREATE INDEX billing_usage_month ON billing_usage_events(organization_id,month_start,ordinal);
CREATE TABLE billing_cost_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),source_kind text NOT NULL,source_id uuid NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,source_kind,source_id)
);
CREATE TABLE billing_invoices (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),environment text NOT NULL,
 idempotency_hash text NOT NULL,input_sha256 text NOT NULL,month_start bigint NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL,total_minor numeric(38,0) NOT NULL CHECK(total_minor>=0),tax_minor numeric(38,0) NOT NULL CHECK(tax_minor>=0),
 currency text NOT NULL CHECK(currency='USD'),due_at timestamptz NOT NULL,grace_until timestamptz NOT NULL,
 state text NOT NULL CHECK(state IN ('OPEN_FIXTURE','NO_PAYMENT_DUE','PAID_FIXTURE','CREDITED_FIXTURE')),revision bigint NOT NULL DEFAULT 0,
 created_by uuid NOT NULL REFERENCES iam_users(id),request_id uuid NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash)
);
CREATE TABLE billing_invoice_usage (
 organization_id uuid NOT NULL,invoice_id uuid NOT NULL,usage_id uuid NOT NULL,
 PRIMARY KEY(organization_id,usage_id),FOREIGN KEY(organization_id,invoice_id) REFERENCES billing_invoices(organization_id,id),
 FOREIGN KEY(organization_id,usage_id) REFERENCES billing_usage_events(organization_id,id)
);
CREATE TABLE billing_credit_notes (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,invoice_id uuid NOT NULL,idempotency_hash text NOT NULL,input_sha256 text NOT NULL,
 amount_minor numeric(38,0) NOT NULL CHECK(amount_minor>0),tax_minor numeric(38,0) NOT NULL CHECK(tax_minor>=0 AND tax_minor<=amount_minor),
 document text NOT NULL,document_sha256 text NOT NULL,created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,idempotency_hash),FOREIGN KEY(organization_id,invoice_id) REFERENCES billing_invoices(organization_id,id)
);
CREATE TABLE billing_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),subject_id uuid NOT NULL,event_type text NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX billing_event_timeline ON billing_events(organization_id,subject_id,created_at,id);
CREATE TABLE billing_collection_attempts (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,invoice_id uuid NOT NULL,idempotency_hash text NOT NULL,input_sha256 text NOT NULL,
 request_document text NOT NULL,request_sha256 text NOT NULL,scenario text NOT NULL,
 state text NOT NULL CHECK(state IN ('QUEUED','DISPATCHING','UNKNOWN','DECLINED_FIXTURE','CONFIRMED_FIXTURE','BLOCKED_AUTHORITY')),
 dispatches integer NOT NULL DEFAULT 0 CHECK(dispatches IN (0,1)),lookup_requested boolean NOT NULL DEFAULT false,
 lease_owner uuid,lease_until timestamptz,created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),FOREIGN KEY(organization_id,invoice_id) REFERENCES billing_invoices(organization_id,id)
);
CREATE UNIQUE INDEX billing_collection_active ON billing_collection_attempts(organization_id,invoice_id) WHERE state IN ('QUEUED','DISPATCHING','UNKNOWN','CONFIRMED_FIXTURE');
CREATE TABLE billing_provider_events (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,attempt_id uuid NOT NULL,invoice_id uuid NOT NULL,
 document text NOT NULL,document_sha256 text NOT NULL,signature text NOT NULL,received_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,attempt_id) REFERENCES billing_collection_attempts(organization_id,id),FOREIGN KEY(organization_id,invoice_id) REFERENCES billing_invoices(organization_id,id)
);
CREATE TABLE billing_fixture_receipts (
 attempt_id uuid PRIMARY KEY,organization_id uuid NOT NULL,document text NOT NULL,document_sha256 text NOT NULL,signature text NOT NULL,
 effect_count integer NOT NULL CHECK(effect_count IN (0,1)),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,attempt_id) REFERENCES billing_collection_attempts(organization_id,id)
);
CREATE TABLE billing_journals (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES billing_accounts(organization_id),invoice_id uuid NOT NULL,
 source_kind text NOT NULL,source_id uuid NOT NULL,currency text NOT NULL CHECK(currency='USD'),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,id),UNIQUE(organization_id,source_kind,source_id),FOREIGN KEY(organization_id,invoice_id) REFERENCES billing_invoices(organization_id,id)
);
CREATE TABLE billing_ledger_entries (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL,journal_id uuid NOT NULL,
 account text NOT NULL CHECK(account IN ('accounts_receivable','product_revenue','tax_payable','fixture_cash')),
 direction text NOT NULL CHECK(direction IN ('DEBIT','CREDIT')),amount_minor numeric(38,0) NOT NULL CHECK(amount_minor>=0),
 FOREIGN KEY(organization_id,journal_id) REFERENCES billing_journals(organization_id,id)
);
CREATE FUNCTION billing_balance_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE n bigint; balance numeric; j uuid;

BEGIN
 IF TG_TABLE_NAME='billing_journals' THEN j:=NEW.id; ELSE j:=NEW.journal_id; END IF;
 SELECT count(*),COALESCE(sum(CASE WHEN direction='DEBIT' THEN amount_minor ELSE -amount_minor END),0) INTO n,balance FROM billing_ledger_entries WHERE journal_id=j AND organization_id=NEW.organization_id;
 IF n<2 OR balance<>0 THEN RAISE EXCEPTION 'billing journal must balance in exact currency minor units'; END IF;
 RETURN NEW;
END; $$;
CREATE CONSTRAINT TRIGGER billing_balance AFTER INSERT ON billing_ledger_entries DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION billing_balance_guard();
CREATE CONSTRAINT TRIGGER billing_journal_balance AFTER INSERT ON billing_journals DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION billing_balance_guard();
CREATE FUNCTION billing_retention_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'billing history retained'; END IF;
 IF TG_TABLE_NAME='billing_accounts' THEN
  IF (NEW.organization_id,NEW.environment,NEW.started_at) IS DISTINCT FROM (OLD.organization_id,OLD.environment,OLD.started_at) OR NEW.revision<OLD.revision OR NEW.revision>OLD.revision+1 THEN RAISE EXCEPTION 'billing account identity/revision retained'; END IF;
 ELSIF TG_TABLE_NAME='billing_invoices' THEN
  IF (to_jsonb(NEW)-ARRAY['state','revision']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','revision']) OR NEW.revision<>OLD.revision+1 THEN RAISE EXCEPTION 'issued invoice snapshot retained'; END IF;
  IF OLD.state IN ('PAID_FIXTURE','CREDITED_FIXTURE','NO_PAYMENT_DUE') AND NEW.state<>OLD.state THEN RAISE EXCEPTION 'terminal invoice evidence retained'; END IF;
  IF NEW.state='NO_PAYMENT_DUE' AND NEW.total_minor<>0 THEN RAISE EXCEPTION 'positive invoice cannot become free'; END IF;
  IF NEW.state='CREDITED_FIXTURE' AND NEW.total_minor>COALESCE((SELECT sum(amount_minor) FROM billing_credit_notes WHERE organization_id=NEW.organization_id AND invoice_id=NEW.id),0) THEN RAISE EXCEPTION 'credit evidence required'; END IF;
  IF NEW.state='PAID_FIXTURE' AND NOT EXISTS(SELECT 1 FROM billing_provider_events e WHERE e.organization_id=OLD.organization_id AND e.invoice_id=OLD.id AND e.document::jsonb->>'result'='succeeded_fixture') THEN RAISE EXCEPTION 'authenticated fixture provider evidence required'; END IF;
 ELSIF TG_TABLE_NAME='billing_collection_attempts' THEN
  IF (to_jsonb(NEW)-ARRAY['state','dispatches','lookup_requested','lease_owner','lease_until']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','dispatches','lookup_requested','lease_owner','lease_until']) OR NEW.dispatches<OLD.dispatches THEN RAISE EXCEPTION 'collection identity/dispatch retained'; END IF;
 ELSE RAISE EXCEPTION 'billing evidence append only'; END IF;
 RETURN NEW;
END; $$;
DO $$ DECLARE t text; BEGIN
 FOREACH t IN ARRAY ARRAY['billing_accounts','billing_subscriptions','billing_admissions','billing_usage_events','billing_cost_events','billing_invoices','billing_invoice_usage','billing_credit_notes','billing_events','billing_collection_attempts','billing_provider_events','billing_fixture_receipts','billing_journals','billing_ledger_entries'] LOOP
  EXECUTE format('CREATE TRIGGER billing_retention BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION billing_retention_guard()',t);
 END LOOP;
END; $$;
