-- Closure of an original, externally cancelled TEST dispatch that was never
-- accepted as a subscription. No receipt, entitlement or invoice is created.
ALTER TABLE commercial_subscription_dispatches DROP CONSTRAINT commercial_subscription_dispatches_state_check;
ALTER TABLE commercial_subscription_dispatches ADD CONSTRAINT commercial_subscription_dispatches_state_check
 CHECK(state IN ('dispatching','unknown','connected','rejected','cancelled_before_dispatch','cancelled_unaccepted'));
ALTER TABLE commercial_subscription_dispatches ADD CONSTRAINT commercial_dispatch_tenant_identity UNIQUE(organization_id,checkout_id);

CREATE TABLE commercial_unaccepted_subscription_closures (
 checkout_id uuid PRIMARY KEY,
 organization_id uuid NOT NULL,
 provider_subscription_code text NOT NULL UNIQUE,
 provider_status text NOT NULL CHECK(provider_status IN ('non-renewing','cancelled')),
 accepted_amount_minor numeric(20,0) NOT NULL CHECK(accepted_amount_minor>0 AND accepted_amount_minor<=18446744073709551615),
 observed_amount_minor numeric(20,0) NOT NULL CHECK(observed_amount_minor>0 AND observed_amount_minor<=18446744073709551615),
 currency text NOT NULL,
 evidence_sha256 text NOT NULL CHECK(evidence_sha256 ~ '^[0-9a-f]{64}$'),
 observed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,checkout_id) REFERENCES commercial_subscription_dispatches(organization_id,checkout_id)
);
CREATE TRIGGER commercial_unaccepted_closure_retention BEFORE UPDATE OR DELETE ON commercial_unaccepted_subscription_closures
 FOR EACH ROW EXECUTE FUNCTION commercial_append_only();

CREATE FUNCTION commercial_unaccepted_closure_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE dispatch_state text;
BEGIN
 IF TG_OP='INSERT' THEN
  SELECT state INTO dispatch_state FROM commercial_subscription_dispatches WHERE checkout_id=NEW.checkout_id FOR UPDATE;
 END IF;
 IF TG_TABLE_NAME='commercial_subscriptions' THEN
  IF dispatch_state='cancelled_unaccepted'
   THEN RAISE EXCEPTION 'cancelled unaccepted dispatch cannot grant a subscription'; END IF;
  RETURN NEW;
 END IF;
 IF TG_OP='INSERT' THEN
  IF NOT EXISTS(SELECT 1 FROM commercial_subscription_dispatches d
   WHERE d.checkout_id=NEW.checkout_id AND d.organization_id=NEW.organization_id
    AND d.provider_subscription_code=NEW.provider_subscription_code AND d.state IN ('dispatching','unknown'))
   OR NOT EXISTS(SELECT 1 FROM commercial_checkouts c WHERE c.id=NEW.checkout_id AND c.organization_id=NEW.organization_id
     AND c.amount_minor=NEW.accepted_amount_minor AND c.currency=NEW.currency AND c.environment='staging')
   OR EXISTS(SELECT 1 FROM commercial_subscriptions s WHERE s.checkout_id=NEW.checkout_id)
   THEN RAISE EXCEPTION 'only the original unaccepted dispatch may close'; END IF;
 ELSE
  IF OLD.state='cancelled_unaccepted' AND NEW IS DISTINCT FROM OLD
   THEN RAISE EXCEPTION 'cancelled unaccepted dispatch cannot reopen'; END IF;
  IF NEW.state='cancelled_unaccepted' AND NOT EXISTS(SELECT 1 FROM commercial_unaccepted_subscription_closures c
   WHERE c.checkout_id=NEW.checkout_id AND c.organization_id=NEW.organization_id
    AND c.provider_subscription_code=NEW.provider_subscription_code)
   THEN RAISE EXCEPTION 'verified retained cancellation evidence required'; END IF;
 END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER commercial_unaccepted_closure_binding BEFORE INSERT ON commercial_unaccepted_subscription_closures
 FOR EACH ROW EXECUTE FUNCTION commercial_unaccepted_closure_guard();
CREATE TRIGGER commercial_unaccepted_dispatch_terminal BEFORE UPDATE ON commercial_subscription_dispatches
 FOR EACH ROW EXECUTE FUNCTION commercial_unaccepted_closure_guard();
CREATE TRIGGER commercial_unaccepted_cannot_activate BEFORE INSERT ON commercial_subscriptions
 FOR EACH ROW EXECUTE FUNCTION commercial_unaccepted_closure_guard();
