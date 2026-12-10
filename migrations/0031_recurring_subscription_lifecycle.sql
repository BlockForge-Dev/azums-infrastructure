-- Fixed-fee recurring consent and verified provider periods. Customer principal
-- and historical fixture billing are not subscription revenue.
ALTER TABLE commercial_checkouts DROP CONSTRAINT commercial_checkouts_currency_check;
ALTER TABLE commercial_checkouts ADD CONSTRAINT commercial_checkouts_currency_check
 CHECK(currency IN ('NGN','USD','GHS','ZAR','KES','XOF'));
ALTER TABLE commercial_checkouts ADD CONSTRAINT commercial_checkout_tenant_identity UNIQUE(organization_id,id);
ALTER TABLE iam_mail_outbox DROP CONSTRAINT iam_mail_outbox_kind_check;
ALTER TABLE iam_mail_outbox ADD CONSTRAINT iam_mail_outbox_kind_check CHECK(kind IN ('verify_email','invitation','billing_payment_failed'));

CREATE TABLE commercial_subscription_offers (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment='staging'),
 created_by uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL,
 request_sha256 text NOT NULL,
 catalog_version text NOT NULL,
 plan_document text NOT NULL,
 plan_sha256 text NOT NULL,
 document text NOT NULL,
 provider_plan_code text NOT NULL,
 provider_integration bigint NOT NULL CHECK(provider_integration>0),
 created_at timestamptz NOT NULL DEFAULT now(),
 expires_at timestamptz NOT NULL DEFAULT now()+interval '10 minutes',
 UNIQUE(organization_id,environment,idempotency_hash),
 UNIQUE(organization_id,id),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '10 minutes')
);
CREATE TABLE commercial_renewal_consents (
 checkout_id uuid PRIMARY KEY REFERENCES commercial_checkouts(id),
 organization_id uuid NOT NULL REFERENCES organizations(id),
 offer_id uuid NOT NULL UNIQUE,
 accepted_by uuid NOT NULL REFERENCES iam_users(id),
 terms_version text NOT NULL CHECK(terms_version='fixed-renewal-v1'),
 terms_document text NOT NULL,
 terms_sha256 text NOT NULL,
 accepted_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,checkout_id) REFERENCES commercial_checkouts(organization_id,id),
 FOREIGN KEY(organization_id,offer_id) REFERENCES commercial_subscription_offers(organization_id,id),
 UNIQUE(organization_id,checkout_id)
);
CREATE TABLE commercial_subscription_dispatches (
 checkout_id uuid PRIMARY KEY REFERENCES commercial_renewal_consents(checkout_id),
 organization_id uuid NOT NULL,
 customer_code text NOT NULL,
 authorization_sha256 text NOT NULL,
 provider_plan_code text NOT NULL,
 provider_integration bigint NOT NULL CHECK(provider_integration>0),
 start_at timestamptz NOT NULL,
 dispatch_at timestamptz NOT NULL DEFAULT now(),
 state text NOT NULL CHECK(state IN ('dispatching','unknown','connected','rejected','cancelled_before_dispatch')),
 provider_subscription_code text UNIQUE,
 FOREIGN KEY(organization_id,checkout_id) REFERENCES commercial_renewal_consents(organization_id,checkout_id)
);
CREATE TABLE commercial_subscriptions (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 checkout_id uuid NOT NULL UNIQUE,
 provider_subscription_code text NOT NULL UNIQUE,
 customer_code text NOT NULL,
 authorization_sha256 text NOT NULL,
 provider_plan_code text NOT NULL,
 provider_integration bigint NOT NULL CHECK(provider_integration>0),
 cancellation_token_cipher bytea NOT NULL,
 created_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,checkout_id) REFERENCES commercial_renewal_consents(organization_id,checkout_id),
 UNIQUE(organization_id,id)
);
CREATE TABLE commercial_subscription_observations (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 subscription_id uuid NOT NULL,
 provider_status text NOT NULL CHECK(provider_status IN ('active','non-renewing','attention','completed','complete','cancelled')),
 evidence_sha256 text NOT NULL,
 next_payment_at timestamptz,
 observed_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,subscription_id) REFERENCES commercial_subscriptions(organization_id,id)
);
CREATE TABLE commercial_subscription_cancellations (
 subscription_id uuid PRIMARY KEY REFERENCES commercial_subscriptions(id),
 organization_id uuid NOT NULL,
 requested_by uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL,
 state text NOT NULL CHECK(state IN ('dispatching','unknown','confirmed')),
 requested_at timestamptz NOT NULL DEFAULT now(),
 confirmed_at timestamptz,
 FOREIGN KEY(organization_id,subscription_id) REFERENCES commercial_subscriptions(organization_id,id),
 CHECK((state='confirmed')=(confirmed_at IS NOT NULL))
);
CREATE TABLE commercial_subscription_invoices (
 id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 subscription_id uuid NOT NULL,
 provider_invoice_code text NOT NULL UNIQUE,
 provider_invoice_id text NOT NULL UNIQUE,
 period_start timestamptz NOT NULL,
 period_end timestamptz NOT NULL,
 amount_minor numeric(20,0) NOT NULL CHECK(amount_minor>0),
 currency text NOT NULL,
 outcome text NOT NULL CHECK(outcome IN ('pending','failed','paid','reversed')),
 receipt_id uuid,
 evidence_sha256 text NOT NULL,
 observed_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,subscription_id) REFERENCES commercial_subscriptions(organization_id,id),
 FOREIGN KEY(organization_id,receipt_id) REFERENCES commercial_payment_receipts(organization_id,id),
 CHECK(period_end>period_start),
 CHECK((outcome IN ('paid','reversed'))=(receipt_id IS NOT NULL)),
 UNIQUE(subscription_id,period_start),
 UNIQUE(organization_id,id)
);
CREATE TABLE commercial_billing_notifications (
 invoice_id uuid PRIMARY KEY REFERENCES commercial_subscription_invoices(id),
 organization_id uuid NOT NULL,
 grace_until timestamptz NOT NULL,
 mail_outbox_id uuid NOT NULL UNIQUE REFERENCES iam_mail_outbox(id),
 created_at timestamptz NOT NULL DEFAULT now(),
 FOREIGN KEY(organization_id,invoice_id) REFERENCES commercial_subscription_invoices(organization_id,id)
);
DO $$ DECLARE t text; BEGIN
 FOREACH t IN ARRAY ARRAY['commercial_subscription_offers','commercial_renewal_consents','commercial_subscriptions','commercial_subscription_observations','commercial_billing_notifications'] LOOP
  EXECUTE format('CREATE TRIGGER commercial_recurring_retention BEFORE UPDATE OR DELETE ON %I FOR EACH ROW EXECUTE FUNCTION commercial_append_only()',t);
 END LOOP;
END; $$;
CREATE FUNCTION commercial_recurring_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'recurring identity is retained'; END IF;
 IF TG_TABLE_NAME='commercial_subscription_dispatches' THEN
  IF (to_jsonb(NEW)-ARRAY['state','provider_subscription_code']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','provider_subscription_code'])
   OR (OLD.provider_subscription_code IS NOT NULL AND NEW.provider_subscription_code IS DISTINCT FROM OLD.provider_subscription_code)
   OR (OLD.state='connected' AND NEW.state<>'connected') THEN RAISE EXCEPTION 'original subscription dispatch is immutable'; END IF;
 ELSIF TG_TABLE_NAME='commercial_subscription_cancellations' THEN
  IF (to_jsonb(NEW)-ARRAY['state','confirmed_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','confirmed_at'])
   OR (OLD.state='confirmed' AND NEW.state<>'confirmed') THEN RAISE EXCEPTION 'original cancellation is immutable'; END IF;
 ELSE
  IF (to_jsonb(NEW)-ARRAY['outcome','receipt_id','evidence_sha256','observed_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['outcome','receipt_id','evidence_sha256','observed_at'])
   OR (OLD.receipt_id IS NOT NULL AND NEW.receipt_id IS DISTINCT FROM OLD.receipt_id)
   OR (OLD.outcome='paid' AND NEW.outcome NOT IN ('paid','reversed'))
   OR (OLD.outcome='reversed' AND NEW.outcome<>'reversed') THEN RAISE EXCEPTION 'original invoice identity is immutable'; END IF;
 END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER commercial_subscription_dispatch_history BEFORE UPDATE OR DELETE ON commercial_subscription_dispatches FOR EACH ROW EXECUTE FUNCTION commercial_recurring_identity();
CREATE TRIGGER commercial_subscription_cancel_history BEFORE UPDATE OR DELETE ON commercial_subscription_cancellations FOR EACH ROW EXECUTE FUNCTION commercial_recurring_identity();
CREATE TRIGGER commercial_subscription_invoice_history BEFORE UPDATE OR DELETE ON commercial_subscription_invoices FOR EACH ROW EXECUTE FUNCTION commercial_recurring_identity();
