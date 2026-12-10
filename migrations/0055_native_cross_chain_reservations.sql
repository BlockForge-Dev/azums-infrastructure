-- Economic cross-chain parents share the existing native transfer journal.
-- This does not enable a route, sign, dispatch, or accept client financial facts.
CREATE TABLE native_cctp_workflows (
 id uuid PRIMARY KEY, organization_id uuid NOT NULL REFERENCES organizations(id),
 environment text NOT NULL CHECK(environment='staging'),
 source_wallet_id uuid NOT NULL, destination_wallet_id uuid NOT NULL,
 source_network text NOT NULL CHECK(source_network IN ('base_sepolia','solana_devnet')),
 destination_network text NOT NULL CHECK(destination_network IN ('base_sepolia','solana_devnet')),
 merchant_reference text NOT NULL, destination_token_account text,
 amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0 AND amount_raw<=100000000),
 max_protocol_fee_raw numeric(78,0) NOT NULL CHECK(max_protocol_fee_raw>=0 AND max_protocol_fee_raw<amount_raw),
 source_fee_budget_raw numeric(78,0) NOT NULL CHECK(source_fee_budget_raw>0),
 destination_fee_budget_raw numeric(78,0) NOT NULL CHECK(destination_fee_budget_raw>0),
 policy_id uuid NOT NULL, created_by uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL, request_sha256 text NOT NULL CHECK(request_sha256~'^[a-f0-9]{64}$'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(), source_authorization_expires_at timestamptz NOT NULL,
 UNIQUE(organization_id,id), UNIQUE(organization_id,idempotency_hash), UNIQUE(organization_id,merchant_reference),
 FOREIGN KEY(organization_id,source_wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 FOREIGN KEY(organization_id,destination_wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 FOREIGN KEY(organization_id,policy_id) REFERENCES native_transfer_policies(organization_id,id),
 CHECK(source_wallet_id<>destination_wallet_id AND source_network<>destination_network),
 CHECK((destination_network='solana_devnet')=(destination_token_account IS NOT NULL)),
 CHECK(source_authorization_expires_at>created_at AND source_authorization_expires_at<=created_at+interval '5 minutes'),
 CHECK(source_fee_budget_raw<=CASE source_network WHEN 'base_sepolia' THEN 200000000000000000 ELSE 10000000 END),
 CHECK(destination_fee_budget_raw<=CASE destination_network WHEN 'base_sepolia' THEN 200000000000000000 ELSE 10000000 END)
);
CREATE TRIGGER native_cctp_intent_retained BEFORE UPDATE OR DELETE ON native_cctp_workflows FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_wallet_binding() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF NOT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.organization_id=NEW.organization_id AND a.id=NEW.source_wallet_id AND a.network=NEW.source_network AND a.environment=NEW.environment AND e.state='connected')
 OR NOT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.organization_id=NEW.organization_id AND a.id=NEW.destination_wallet_id AND a.network=NEW.destination_network AND a.environment=NEW.environment AND e.state='connected')
 THEN RAISE EXCEPTION 'cross-chain wallets must belong to the same connected tenant and exact networks'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_wallet_binding BEFORE INSERT ON native_cctp_workflows FOR EACH ROW EXECUTE FUNCTION native_cctp_wallet_binding();

ALTER TABLE native_transfers ADD COLUMN cctp_workflow_id uuid;
ALTER TABLE native_transfers ADD CONSTRAINT native_cctp_transfer_parent FOREIGN KEY(organization_id,cctp_workflow_id) REFERENCES native_cctp_workflows(organization_id,id);
ALTER TABLE native_transfers ADD CONSTRAINT native_cctp_original_nonce CHECK(cctp_workflow_id IS NULL OR (network='base_sepolia')=(nonce IS NOT NULL));
ALTER TABLE native_transfers DROP CONSTRAINT native_transfers_kind_check;
ALTER TABLE native_transfers ADD CONSTRAINT native_transfers_kind_check CHECK(kind IN ('payout','treasury','batch_item','cctp_approval','cctp_burn','cctp_mint'));
ALTER TABLE native_transfers DROP CONSTRAINT native_transfers_amount_raw_check;
ALTER TABLE native_transfers ADD CONSTRAINT native_transfers_amount_raw_check CHECK(
 (cctp_workflow_id IS NULL AND kind IN ('payout','treasury','batch_item') AND amount_raw>0 AND amount_raw<=100000000)
 OR (cctp_workflow_id IS NOT NULL AND kind IN ('cctp_approval','cctp_burn','cctp_mint') AND amount_raw=0 AND batch_id IS NULL AND company_fee_payer IS NULL)
);
-- Burn failure consumes its original nonce; it never permits a second burn.
CREATE UNIQUE INDEX native_cctp_original_burn ON native_transfers(cctp_workflow_id) WHERE kind='cctp_burn' AND state NOT IN ('cancelled_unsigned','expired_unsigned');
CREATE UNIQUE INDEX native_cctp_open_leg ON native_transfers(cctp_workflow_id,kind) WHERE cctp_workflow_id IS NOT NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized_failed');
CREATE INDEX native_cctp_parent_legs ON native_transfers(organization_id,cctp_workflow_id);

CREATE TABLE native_cctp_closures (
 organization_id uuid NOT NULL, workflow_id uuid PRIMARY KEY,
 reason text NOT NULL CHECK(reason='closed_before_burn'),
 created_by uuid NOT NULL REFERENCES iam_users(id), created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id)
);
CREATE TRIGGER native_cctp_closure_retained BEFORE UPDATE OR DELETE ON native_cctp_closures FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_close_unsigned() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 IF EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=NEW.organization_id AND cctp_workflow_id=NEW.workflow_id AND kind IN ('cctp_burn','cctp_mint') AND (state NOT IN ('cancelled_unsigned','expired_unsigned') OR signing_attempts<>0 OR dispatch_attempts<>0 OR signature_cipher IS NOT NULL))
 OR EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=NEW.organization_id AND cctp_workflow_id=NEW.workflow_id AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed'))
 THEN RAISE EXCEPTION 'signed or uncertain cross-chain originals cannot release their parent'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_close_unsigned BEFORE INSERT ON native_cctp_closures FOR EACH ROW EXECUTE FUNCTION native_cctp_close_unsigned();

CREATE TABLE native_cctp_completions (
 organization_id uuid NOT NULL, workflow_id uuid PRIMARY KEY,
 source_transfer_id uuid NOT NULL UNIQUE, destination_transfer_id uuid NOT NULL UNIQUE,
 net_amount_raw numeric(78,0) NOT NULL CHECK(net_amount_raw>0), protocol_fee_raw numeric(78,0) NOT NULL CHECK(protocol_fee_raw>=0),
 document text NOT NULL, document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 completed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,workflow_id) REFERENCES native_cctp_workflows(organization_id,id),
 FOREIGN KEY(organization_id,source_transfer_id) REFERENCES native_transfers(organization_id,id),
 FOREIGN KEY(organization_id,destination_transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TRIGGER native_cctp_completion_retained BEFORE UPDATE OR DELETE ON native_cctp_completions FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE FUNCTION native_cctp_completion_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_workflows;s native_transfers;d native_transfers;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_workflows WHERE id=NEW.workflow_id AND organization_id=NEW.organization_id;
 SELECT * INTO s FROM native_transfers WHERE id=NEW.source_transfer_id AND organization_id=NEW.organization_id;
 SELECT * INTO d FROM native_transfers WHERE id=NEW.destination_transfer_id AND organization_id=NEW.organization_id;
 IF (s.cctp_workflow_id=w.id AND d.cctp_workflow_id=w.id AND s.kind='cctp_burn' AND d.kind='cctp_mint'
 AND s.state='finalized' AND d.state='finalized' AND s.wallet_id=w.source_wallet_id AND d.wallet_id=w.destination_wallet_id
 AND NEW.net_amount_raw+NEW.protocol_fee_raw=w.amount_raw AND NEW.protocol_fee_raw<=w.max_protocol_fee_raw
 AND NEW.document::jsonb->>'native_workflow_settlement_observed'='true'
 AND NEW.document::jsonb->>'amount_raw'=w.amount_raw::text
 AND NEW.document::jsonb->>'net_amount_raw'=NEW.net_amount_raw::text
 AND NEW.document::jsonb->>'protocol_fee_raw'=NEW.protocol_fee_raw::text
 AND NEW.document::jsonb->'source_burn'=s.finalized_evidence::jsonb->'cctp_observation'
 AND NEW.document::jsonb->'destination_mint'=d.finalized_evidence::jsonb->'cctp_observation'
 AND NEW.document::jsonb->'source_burn'->>'source_transaction_id'=s.transaction_id
 AND NEW.document::jsonb->'destination_mint'->>'destination_transaction_id'=d.transaction_id) IS NOT TRUE
 OR EXISTS(SELECT 1 FROM native_cctp_closures WHERE workflow_id=w.id)
 THEN RAISE EXCEPTION 'cross-chain completion requires both exact original finalized legs and conserved principal'; END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_completion_binding BEFORE INSERT ON native_cctp_completions FOR EACH ROW EXECUTE FUNCTION native_cctp_completion_binding();

-- A parent reserves principal once, with both native-unit budgets held across
-- allowance, source finality, attestation and destination recovery. Known costs
-- reduce the remaining budget only when the full original fee is reconciled.
CREATE VIEW native_cctp_reservations AS
 WITH costs AS (
 SELECT w.id,
 COALESCE(sum(CASE WHEN t.wallet_id=w.source_wallet_id AND f.value->>'complete'='true' THEN (f.value->>'total_raw')::numeric+COALESCE((t.finalized_evidence::jsonb->>'rent_lamports_raw')::numeric,0) ELSE 0 END),0) AS source_spent,
 COALESCE(sum(CASE WHEN t.wallet_id=w.destination_wallet_id AND f.value->>'complete'='true' THEN (f.value->>'total_raw')::numeric+COALESCE((t.finalized_evidence::jsonb->>'rent_lamports_raw')::numeric,0) ELSE 0 END),0) AS destination_spent,
 count(t.id) FILTER(WHERE t.state NOT IN ('cancelled_unsigned','expired_unsigned') AND COALESCE(f.value->>'complete','false')<>'true') AS unclosed_fees,
 bool_or(t.kind='cctp_burn' AND t.state='finalized') AS burned,
 bool_or(t.kind='cctp_burn' AND t.state='finalized_failed') AS failed_source
 FROM native_cctp_workflows w LEFT JOIN native_transfers t ON t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id
 LEFT JOIN LATERAL (SELECT native_network_fee(t.organization_id,t.id) AS value) f ON true GROUP BY w.id
 ) SELECT w.*,c.source_spent,c.destination_spent,c.unclosed_fees,
 COALESCE(c.burned,false) AS source_burned,
 COALESCE(c.failed_source,false) AS source_failed,
 x.workflow_id IS NOT NULL AS closed_before_burn,z.workflow_id IS NOT NULL AS completed,
 CASE WHEN x.workflow_id IS NULL AND NOT COALESCE(c.burned OR c.failed_source,false) THEN w.amount_raw ELSE 0 END AS principal_held,
 CASE WHEN (x.workflow_id IS NOT NULL OR z.workflow_id IS NOT NULL OR COALESCE(c.failed_source,false)) AND c.unclosed_fees=0 THEN 0 ELSE GREATEST(w.source_fee_budget_raw-c.source_spent,0) END AS source_fee_held,
 CASE WHEN (x.workflow_id IS NOT NULL OR z.workflow_id IS NOT NULL OR COALESCE(c.failed_source,false)) AND c.unclosed_fees=0 THEN 0 ELSE GREATEST(w.destination_fee_budget_raw-c.destination_spent,0) END AS destination_fee_held,
 c.source_spent>w.source_fee_budget_raw OR c.destination_spent>w.destination_fee_budget_raw AS fee_budget_exceeded
 FROM native_cctp_workflows w JOIN costs c ON c.id=w.id LEFT JOIN native_cctp_closures x ON x.workflow_id=w.id LEFT JOIN native_cctp_completions z ON z.workflow_id=w.id;

CREATE FUNCTION native_cctp_leg_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE w native_cctp_reservations;
BEGIN
 IF NEW.cctp_workflow_id IS NULL THEN RETURN NEW;END IF;
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO w FROM native_cctp_reservations WHERE organization_id=NEW.organization_id AND id=NEW.cctp_workflow_id;
 IF w.closed_before_burn OR w.completed OR w.source_failed OR w.fee_budget_exceeded
 OR EXISTS(SELECT 1 FROM native_transfers WHERE cctp_workflow_id=w.id AND state NOT IN ('cancelled_unsigned','expired_unsigned') AND (state NOT IN ('finalized','finalized_failed') OR COALESCE(native_network_fee(organization_id,id)->>'complete','false')<>'true'))
 THEN RAISE EXCEPTION 'original cross-chain leg or fee must be reconciled before another leg';END IF;
 IF (NEW.kind IN ('cctp_approval','cctp_burn') AND (NEW.wallet_id<>w.source_wallet_id OR NEW.network<>w.source_network OR NEW.max_fee_raw>w.source_fee_held OR w.source_burned OR w.source_authorization_expires_at<=clock_timestamp()))
 OR (NEW.kind='cctp_mint' AND (NEW.wallet_id<>w.destination_wallet_id OR NEW.network<>w.destination_network OR NEW.max_fee_raw>w.destination_fee_held OR NOT w.source_burned))
 OR (NEW.kind='cctp_approval' AND NEW.network<>'base_sepolia')
 THEN RAISE EXCEPTION 'cross-chain leg differs from its original parent and remaining native budget';END IF;
 RETURN NEW;
END; $$;
CREATE TRIGGER native_cctp_leg_binding BEFORE INSERT ON native_transfers FOR EACH ROW EXECUTE FUNCTION native_cctp_leg_binding();

CREATE VIEW native_wallet_liabilities AS
 SELECT organization_id,wallet_id,sum(principal_raw) AS principal_raw,sum(native_raw) AS native_raw,sum(unsettled) AS unsettled
 FROM (
 SELECT organization_id,wallet_id,amount_raw AS principal_raw,CASE WHEN company_fee_payer IS NULL THEN max_fee_raw ELSE 0 END AS native_raw,1::bigint AS unsettled
 FROM native_transfers WHERE cctp_workflow_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed')
 UNION ALL SELECT organization_id,source_wallet_id,principal_held,source_fee_held,1 FROM native_cctp_reservations WHERE principal_held>0 OR source_fee_held>0
 UNION ALL SELECT organization_id,destination_wallet_id,0,destination_fee_held,1 FROM native_cctp_reservations WHERE destination_fee_held>0
 ) r GROUP BY organization_id,wallet_id;

CREATE VIEW native_daily_principal_admissions AS
 SELECT organization_id,created_at,amount_raw FROM native_transfers WHERE cctp_workflow_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned')
 UNION ALL SELECT organization_id,created_at,amount_raw FROM native_cctp_reservations WHERE NOT closed_before_burn;

-- Approval, burn and mint are internal legs, regardless of stray leg usage.
CREATE OR REPLACE VIEW native_completed_operations AS
 SELECT u.organization_id,'checkout'::text AS kind,o.id AS source_id,u.recorded_at AS completed_at,r.wallet_id,r.network
 FROM native_usage_events u JOIN native_payment_orders o ON o.id=u.source_id AND o.organization_id=u.organization_id
 JOIN native_receiving_accounts r ON r.id=o.receiving_id AND r.organization_id=o.organization_id JOIN native_receiving_polling p ON p.receiving_id=r.id
 WHERE u.source_kind='checkout' AND u.service='checkout' AND p.last_result<>'evidence_conflict'
 UNION ALL
 SELECT t.organization_id,t.kind,t.id,u.recorded_at,t.wallet_id,t.network FROM native_transfers t
 JOIN native_usage_events u ON u.organization_id=t.organization_id AND u.source_id=t.id AND u.source_kind='transfer'
 WHERE t.cctp_workflow_id IS NULL AND t.state='finalized' AND t.finalized_evidence IS NOT NULL
 AND NOT EXISTS(SELECT 1 FROM native_payment_orders o JOIN native_receiving_accounts r ON r.organization_id=o.organization_id AND r.id=o.receiving_id WHERE o.organization_id=t.organization_id AND r.network=t.network AND CASE WHEN t.network='base_sepolia' THEN lower(r.address)=lower(t.recipient) ELSE r.address=t.plan_document::jsonb->'transfer'->'destination'->>'address' END)
 UNION ALL
 SELECT d.organization_id,'collection',d.id,d.observed_at,r.wallet_id,d.network FROM native_deposits d
 JOIN native_receiving_accounts r ON r.id=d.receiving_id AND r.organization_id=d.organization_id JOIN native_receiving_polling p ON p.receiving_id=r.id
 WHERE p.last_result<>'evidence_conflict' AND NOT EXISTS(SELECT 1 FROM native_payment_orders o WHERE o.organization_id=d.organization_id AND o.receiving_id=d.receiving_id)
 AND NOT EXISTS(SELECT 1 FROM native_transfers t WHERE t.organization_id=d.organization_id AND t.network=d.network AND t.transaction_id=d.transaction_id)
 UNION ALL
 SELECT c.organization_id,'cross_chain',c.workflow_id,c.completed_at,w.source_wallet_id,w.source_network FROM native_cctp_completions c
 JOIN native_cctp_workflows w ON w.organization_id=c.organization_id AND w.id=c.workflow_id;
