-- Add parent workflow evidence without rewriting previously signed snapshots.
ALTER TABLE native_business_assertions DROP CONSTRAINT native_business_assertions_source_kind_check;
ALTER TABLE native_business_assertions ADD CONSTRAINT native_business_assertions_source_kind_check CHECK(source_kind IN ('checkout','transfer','deposit','cross_chain'));
ALTER TABLE native_outcome_receipts DROP CONSTRAINT native_outcome_receipts_source_kind_check;
ALTER TABLE native_outcome_receipts ADD CONSTRAINT native_outcome_receipts_source_kind_check CHECK(source_kind IN ('checkout','transfer','deposit','cross_chain'));

CREATE FUNCTION native_outcome_source_binding() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF (NEW.source_kind='cross_chain' AND NOT EXISTS(SELECT 1 FROM native_cctp_workflows w WHERE w.organization_id=NEW.organization_id AND w.id=NEW.source_id))
 OR (NEW.source_kind='transfer' AND NOT EXISTS(SELECT 1 FROM native_transfers t WHERE t.organization_id=NEW.organization_id AND t.id=NEW.source_id AND t.cctp_workflow_id IS NULL))
 OR (NEW.source_kind='checkout' AND NOT EXISTS(SELECT 1 FROM native_payment_orders o WHERE o.organization_id=NEW.organization_id AND o.id=NEW.source_id))
 OR (NEW.source_kind='deposit' AND NOT EXISTS(SELECT 1 FROM native_deposits d WHERE d.organization_id=NEW.organization_id AND d.id=NEW.source_id))
 THEN RAISE EXCEPTION 'outcome source must be an original tenant payment or cross-chain parent'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_assertion_source_binding BEFORE INSERT ON native_business_assertions FOR EACH ROW EXECUTE FUNCTION native_outcome_source_binding();
CREATE TRIGGER native_receipt_source_binding BEFORE INSERT ON native_outcome_receipts FOR EACH ROW EXECUTE FUNCTION native_outcome_source_binding();
