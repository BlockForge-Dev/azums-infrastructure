-- Existing-journal Base sponsorship; no approval, configuration or execution is activated.
-- Existing native_transfers remain the financial source of truth.
ALTER TABLE native_transfers ADD COLUMN base_smart_account_id uuid;
ALTER TABLE native_transfers ADD CONSTRAINT native_transfer_smart_account FOREIGN KEY(organization_id,base_smart_account_id) REFERENCES native_base_smart_accounts(organization_id,id);
ALTER TABLE native_transfers ADD CONSTRAINT native_transfer_smart_kind CHECK(base_smart_account_id IS NULL OR (network='base_sepolia' AND kind='payout' AND cctp_workflow_id IS NULL AND company_fee_payer IS NULL));
DROP INDEX native_nonce_original;
CREATE UNIQUE INDEX native_nonce_original ON native_transfers(COALESCE(base_smart_account_id,wallet_id),nonce) WHERE nonce IS NOT NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned');

CREATE TABLE native_base_gas_approvals (
 id uuid PRIMARY KEY, provider_approval_id uuid NOT NULL,
 document text NOT NULL CHECK(octet_length(document) BETWEEN 100 AND 131072),
 document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TRIGGER native_base_gas_approval_retained BEFORE UPDATE OR DELETE ON native_base_gas_approvals FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_base_gas_policies (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),revision bigint NOT NULL CHECK(revision>0),
 enabled boolean NOT NULL,daily_limit_wei numeric(78,0) NOT NULL CHECK(daily_limit_wei>0 AND daily_limit_wei<=1000000000000000000),
 per_operation_limit_wei numeric(78,0) NOT NULL CHECK(per_operation_limit_wei>0 AND per_operation_limit_wei<=daily_limit_wei AND per_operation_limit_wei<=200000000000000000),
 daily_quote_requests integer NOT NULL CHECK(daily_quote_requests BETWEEN 1 AND 10000),
 expires_at timestamptz NOT NULL,created_at timestamptz NOT NULL DEFAULT clock_timestamp(),created_by uuid NOT NULL REFERENCES iam_users(id),
 idempotency_hash text NOT NULL,request_sha256 text NOT NULL CHECK(request_sha256~'^[a-f0-9]{64}$'),
 UNIQUE(organization_id,id),UNIQUE(organization_id,revision),UNIQUE(organization_id,idempotency_hash),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '24 hours')
);
CREATE TRIGGER native_base_gas_policy_retained BEFORE UPDATE OR DELETE ON native_base_gas_policies FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();

CREATE TABLE native_base_paymaster_requests (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),smart_account_id uuid NOT NULL,wallet_id uuid NOT NULL,
 approval_id uuid NOT NULL REFERENCES native_base_gas_approvals(id),gas_policy_id uuid NOT NULL,financial_policy_id uuid NOT NULL,
 planned_transfer_id uuid NOT NULL UNIQUE,recipient text NOT NULL CHECK(recipient~'^0x[a-f0-9]{40}$'),merchant_reference text NOT NULL,
 amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0 AND amount_raw<=100000000),
 maximum_prefund_wei numeric(78,0) NOT NULL CHECK(maximum_prefund_wei>0 AND maximum_prefund_wei<=200000000000000000),
 budget_day date NOT NULL,request_document text NOT NULL,request_sha256 text NOT NULL CHECK(request_sha256=encode(sha256(convert_to(request_document,'UTF8')),'hex')),
 paymaster_document text NOT NULL,paymaster_document_sha256 text NOT NULL CHECK(paymaster_document_sha256=encode(sha256(convert_to(paymaster_document,'UTF8')),'hex')),
 owner_document text NOT NULL,owner_document_sha256 text NOT NULL CHECK(owner_document_sha256=encode(sha256(convert_to(owner_document,'UTF8')),'hex')),
 state text NOT NULL CHECK(state IN ('prepared','provider_unknown','quoted','expired_unsigned','closed_without_transfer')),
 provider_attempts integer NOT NULL DEFAULT 0 CHECK(provider_attempts BETWEEN 0 AND 1),
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),expires_at timestamptz NOT NULL,
 updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),idempotency_hash text NOT NULL,intent_sha256 text NOT NULL CHECK(intent_sha256~'^[a-f0-9]{64}$'),
 UNIQUE(organization_id,id),UNIQUE(organization_id,idempotency_hash),UNIQUE(organization_id,merchant_reference),
 FOREIGN KEY(organization_id,smart_account_id) REFERENCES native_base_smart_accounts(organization_id,id),
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 FOREIGN KEY(organization_id,gas_policy_id) REFERENCES native_base_gas_policies(organization_id,id),
 FOREIGN KEY(organization_id,financial_policy_id) REFERENCES native_transfer_policies(organization_id,id),
 CHECK(expires_at>created_at AND expires_at<=created_at+interval '60 seconds'),
 CHECK((state='prepared' AND provider_attempts=0) OR (state IN ('provider_unknown','quoted','closed_without_transfer') AND provider_attempts=1) OR (state='expired_unsigned' AND provider_attempts=0))
);
CREATE FUNCTION native_base_paymaster_request_retention() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF TG_OP='DELETE' THEN RAISE EXCEPTION 'original Base sponsorship request cannot be deleted';END IF;
 IF (to_jsonb(NEW)-ARRAY['state','provider_attempts','updated_at']) IS DISTINCT FROM (to_jsonb(OLD)-ARRAY['state','provider_attempts','updated_at'])
 OR NEW.provider_attempts<OLD.provider_attempts
 OR NOT(NEW.state=OLD.state OR OLD.state='prepared' AND NEW.state IN ('provider_unknown','expired_unsigned') OR OLD.state='provider_unknown' AND NEW.state IN ('quoted','closed_without_transfer'))
 THEN RAISE EXCEPTION 'original Base sponsorship request cannot reset or change';END IF;
 IF (NEW.state='quoted' AND NOT EXISTS(SELECT 1 FROM native_base_paymaster_quotes WHERE organization_id=NEW.organization_id AND request_id=NEW.id))
 OR (NEW.state IN ('expired_unsigned','closed_without_transfer') AND EXISTS(SELECT 1 FROM native_base_paymaster_quotes WHERE organization_id=NEW.organization_id AND request_id=NEW.id))
 THEN RAISE EXCEPTION 'admitted original Base quote cannot be detached or invented';END IF;RETURN NEW;
END;$$;
CREATE TRIGGER native_base_paymaster_request_retention BEFORE UPDATE OR DELETE ON native_base_paymaster_requests FOR EACH ROW EXECUTE FUNCTION native_base_paymaster_request_retention();
CREATE TABLE native_base_paymaster_quotes (
 organization_id uuid NOT NULL,request_id uuid PRIMARY KEY,transfer_id uuid NOT NULL UNIQUE,
 operation_document text NOT NULL,operation_sha256 text NOT NULL CHECK(operation_sha256=encode(sha256(convert_to(operation_document,'UTF8')),'hex')),
 admission_archive text NOT NULL,admission_archive_sha256 text NOT NULL CHECK(admission_archive_sha256=encode(sha256(convert_to(admission_archive,'UTF8')),'hex')),
 quote_document text NOT NULL,quote_sha256 text NOT NULL CHECK(quote_sha256=encode(sha256(convert_to(quote_document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 FOREIGN KEY(organization_id,request_id) REFERENCES native_base_paymaster_requests(organization_id,id),
 FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TRIGGER native_base_paymaster_quote_retained BEFORE UPDATE OR DELETE ON native_base_paymaster_quotes FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_base_paymaster_archives (
 organization_id uuid NOT NULL,transfer_id uuid PRIMARY KEY,user_operation_hash text NOT NULL UNIQUE CHECK(user_operation_hash~'^0x[a-f0-9]{64}$'),
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TRIGGER native_base_paymaster_archive_retained BEFORE UPDATE OR DELETE ON native_base_paymaster_archives FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TABLE native_base_paymaster_costs (
 organization_id uuid NOT NULL,transfer_id uuid PRIMARY KEY,user_operation_hash text NOT NULL UNIQUE,
 actual_entrypoint_cost_wei numeric(78,0) NOT NULL CHECK(actual_entrypoint_cost_wei>=0),
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256=encode(sha256(convert_to(document,'UTF8')),'hex')),
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),FOREIGN KEY(organization_id,transfer_id) REFERENCES native_transfers(organization_id,id)
);
CREATE TRIGGER native_base_paymaster_cost_retained BEFORE UPDATE OR DELETE ON native_base_paymaster_costs FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();

-- Account/principal and company/prefund reservations stay in separate units.
CREATE VIEW native_base_paymaster_liabilities AS
 SELECT r.*,q.transfer_id,t.state AS transfer_state,c.actual_entrypoint_cost_wei,
 CASE WHEN r.state IN ('expired_unsigned','closed_without_transfer') OR t.state IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed') THEN 0 ELSE r.amount_raw END AS principal_held,
 CASE WHEN r.state IN ('expired_unsigned','closed_without_transfer') OR t.state IN ('cancelled_unsigned','expired_unsigned') OR c.transfer_id IS NOT NULL THEN 0 ELSE r.maximum_prefund_wei END AS prefund_held
 FROM native_base_paymaster_requests r LEFT JOIN native_base_paymaster_quotes q ON q.organization_id=r.organization_id AND q.request_id=r.id
 LEFT JOIN native_transfers t ON t.organization_id=q.organization_id AND t.id=q.transfer_id
 LEFT JOIN native_base_paymaster_costs c ON c.organization_id=t.organization_id AND c.transfer_id=t.id;

-- Extend the shared principal admission view before exposing any new admission.
CREATE OR REPLACE VIEW native_daily_principal_admissions AS
 SELECT organization_id,created_at,amount_raw FROM native_transfers WHERE cctp_workflow_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned')
 UNION ALL SELECT organization_id,created_at,amount_raw FROM native_cctp_reservations WHERE NOT closed_before_burn
 UNION ALL SELECT organization_id,created_at,amount_raw FROM native_base_paymaster_liabilities WHERE transfer_id IS NULL AND state NOT IN ('expired_unsigned','closed_without_transfer');

-- Ordinary EOA principal is separate from smart-account principal. Shared native
-- liabilities still include every ordinary transfer and both CCTP fee budgets.
CREATE OR REPLACE VIEW native_wallet_liabilities AS
 SELECT organization_id,wallet_id,sum(principal_raw) AS principal_raw,sum(native_raw) AS native_raw,sum(unsettled) AS unsettled
 FROM (
 SELECT organization_id,wallet_id,amount_raw AS principal_raw,CASE WHEN company_fee_payer IS NULL THEN max_fee_raw ELSE 0 END AS native_raw,1::bigint AS unsettled
 FROM native_transfers WHERE cctp_workflow_id IS NULL AND base_smart_account_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed')
 UNION ALL SELECT organization_id,source_wallet_id,principal_held,source_fee_held,1 FROM native_cctp_reservations WHERE principal_held>0 OR source_fee_held>0
 UNION ALL SELECT organization_id,destination_wallet_id,0,destination_fee_held,1 FROM native_cctp_reservations WHERE destination_fee_held>0
 ) r GROUP BY organization_id,wallet_id;

CREATE UNIQUE INDEX native_base_one_pending_nonce ON native_base_paymaster_requests(smart_account_id,(request_document::jsonb->>'nonce')) WHERE state IN ('prepared','provider_unknown');
CREATE FUNCTION native_base_request_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s native_base_smart_accounts;d jsonb;o jsonb;p jsonb;a jsonb;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO s FROM native_base_smart_accounts WHERE organization_id=NEW.organization_id AND id=NEW.smart_account_id;
 d=NEW.request_document::jsonb;o=NEW.owner_document::jsonb;p=NEW.paymaster_document::jsonb;
 SELECT document::jsonb INTO a FROM native_base_gas_approvals WHERE id=NEW.approval_id;
 IF (s.wallet_id=NEW.wallet_id AND d->>'network'='base_sepolia' AND d->>'owner'=s.owner_address AND d->>'account'=s.address
 AND d->>'recipient'=NEW.recipient AND d->>'amount_raw'=NEW.amount_raw::text AND d->>'maximum_prefund_wei'=NEW.maximum_prefund_wei::text
 AND d->>'asset'='USDC' AND d->>'decimals'='6' AND d->>'provider_request_admitted'='false' AND d->>'financial_admission_authorized'='false'
 AND o->>'network'='base_sepolia' AND o->>'owner'=s.owner_address AND o->>'account'=s.address AND o->>'nonce'=d->>'nonce'
 AND p->>'network'='base_sepolia' AND p->>'paymaster'=a->>'paymaster' AND p->>'profile'=a->>'paymaster_profile'
 AND p->>'code_sha256'=a->>'paymaster_code_sha256' AND p->>'position'=o->>'position' AND p->>'block_hash'=o->>'block_hash'
 AND to_timestamp((p->>'observed_at_epoch')::bigint) BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()
 AND o->>'ownership_verified'='true' AND o->>'financial_admission_authorized'='false'
 AND to_timestamp((o->>'observed_at_epoch')::bigint) BETWEEN clock_timestamp()-interval '60 seconds' AND clock_timestamp()
 AND to_timestamp((d->>'created_at_epoch')::bigint)<=clock_timestamp() AND to_timestamp((d->>'expires_at_epoch')::bigint)=NEW.expires_at
 AND NEW.state='prepared' AND NEW.provider_attempts=0 AND NEW.budget_day=(clock_timestamp() AT TIME ZONE 'UTC')::date) IS NOT TRUE
 THEN RAISE EXCEPTION 'Base sponsorship request differs from its exact original customer account';END IF;RETURN NEW;
END;$$;
CREATE TRIGGER native_base_request_binding BEFORE INSERT ON native_base_paymaster_requests FOR EACH ROW EXECUTE FUNCTION native_base_request_binding();

CREATE FUNCTION native_base_quote_binding() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE r native_base_paymaster_requests;t native_transfers;d jsonb;b jsonb;
BEGIN
 PERFORM id FROM organizations WHERE id=NEW.organization_id FOR UPDATE;
 SELECT * INTO r FROM native_base_paymaster_requests WHERE organization_id=NEW.organization_id AND id=NEW.request_id;
 SELECT * INTO t FROM native_transfers WHERE organization_id=NEW.organization_id AND id=NEW.transfer_id;
 d=NEW.operation_document::jsonb;b=NEW.quote_document::jsonb;
 IF (r.state='provider_unknown' AND r.provider_attempts=1 AND r.planned_transfer_id=t.id AND t.base_smart_account_id=r.smart_account_id
 AND t.wallet_id=r.wallet_id AND t.network='base_sepolia' AND t.kind='payout' AND t.amount_raw=r.amount_raw AND t.max_fee_raw=r.maximum_prefund_wei
 AND t.state='awaiting_signature' AND t.signing_attempts=0 AND t.dispatch_attempts=0 AND t.merchant_reference=r.merchant_reference AND t.recipient=r.recipient
 AND d=t.plan_document::jsonb->'transfer' AND t.plan_document::jsonb->>'network'='base_sponsored'
 AND d->>'owner'=r.request_document::jsonb->>'owner' AND d->>'account'=r.request_document::jsonb->>'account' AND d->>'nonce'=r.request_document::jsonb->>'nonce'
 AND d->>'recipient'=r.recipient AND d->>'amount_raw'=r.amount_raw::text AND b->>'recipient'=r.recipient AND b->>'amount_raw'=r.amount_raw::text
 AND b->>'owner'=d->>'owner' AND b->>'account'=d->>'account' AND b->>'nonce'=d->>'nonce'
 AND b->>'policy_approval_sha256'=r.request_document::jsonb->>'policy_approval_sha256'
 AND b->>'code_approval_sha256'=r.request_document::jsonb->>'code_approval_sha256'
 AND (b->>'maximum_prefund_wei')::numeric<=r.maximum_prefund_wei AND to_timestamp((b->>'expires_at_epoch')::bigint)=t.expires_at
 AND t.expires_at<=r.expires_at AND t.expires_at>clock_timestamp()) IS NOT TRUE
 THEN RAISE EXCEPTION 'Base quote must retain its original customer intent and independent budget';END IF;RETURN NEW;
END;$$;
CREATE TRIGGER native_base_quote_binding BEFORE INSERT ON native_base_paymaster_quotes FOR EACH ROW EXECUTE FUNCTION native_base_quote_binding();

CREATE FUNCTION native_base_transfer_requires_quote() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NEW.base_smart_account_id IS NOT NULL AND NOT EXISTS(SELECT 1 FROM native_base_paymaster_quotes q WHERE q.organization_id=NEW.organization_id AND q.transfer_id=NEW.id)
 THEN RAISE EXCEPTION 'original admitted Base sponsorship quote required';END IF;RETURN NEW;
END;$$;
CREATE CONSTRAINT TRIGGER native_base_transfer_requires_quote AFTER INSERT ON native_transfers DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION native_base_transfer_requires_quote();

CREATE OR REPLACE FUNCTION native_fee_schedule_original() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NEW.network='base_sepolia' AND NEW.base_smart_account_id IS NULL AND NEW.state IN ('finalized','finalized_failed') THEN
  INSERT INTO native_transfer_fee_scheduling(organization_id,transfer_id) VALUES(NEW.organization_id,NEW.id) ON CONFLICT DO NOTHING;
 END IF;RETURN NEW;
END;$$;

CREATE FUNCTION native_base_archive_binding() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_transfers t JOIN native_base_paymaster_quotes q ON q.organization_id=t.organization_id AND q.transfer_id=t.id WHERE t.organization_id=NEW.organization_id AND t.id=NEW.transfer_id AND t.base_smart_account_id IS NOT NULL AND t.signature_cipher IS NOT NULL AND t.transaction_id=NEW.user_operation_hash)
 THEN RAISE EXCEPTION 'retained Base archive requires its exact original customer signature';END IF;RETURN NEW;
END;$$;
CREATE TRIGGER native_base_archive_binding BEFORE INSERT ON native_base_paymaster_archives FOR EACH ROW EXECUTE FUNCTION native_base_archive_binding();
CREATE FUNCTION native_base_cost_binding() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_transfers t JOIN native_base_paymaster_archives a ON a.organization_id=t.organization_id AND a.transfer_id=t.id WHERE t.organization_id=NEW.organization_id AND t.id=NEW.transfer_id AND t.base_smart_account_id IS NOT NULL AND t.state IN ('finalized','finalized_failed') AND t.transaction_id=NEW.user_operation_hash AND NEW.document::jsonb=t.finalized_evidence::jsonb->'user_operation_observation' AND NEW.document::jsonb->>'user_operation_hash'=NEW.user_operation_hash AND (NEW.document::jsonb->>'actual_paymaster_cost_wei')::numeric=NEW.actual_entrypoint_cost_wei AND NEW.actual_entrypoint_cost_wei<=t.max_fee_raw)
 THEN RAISE EXCEPTION 'Base company cost requires its exact accepted original operation';END IF;RETURN NEW;
END;$$;
CREATE TRIGGER native_base_cost_binding BEFORE INSERT ON native_base_paymaster_costs FOR EACH ROW EXECUTE FUNCTION native_base_cost_binding();

CREATE UNIQUE INDEX native_base_operation_effect_identity ON native_base_paymaster_costs((document::jsonb->>'bundle_transaction_id'),(document::jsonb->>'operation_event_log_index'));
CREATE OR REPLACE FUNCTION native_public_transaction_id(t native_transfers) RETURNS text LANGUAGE sql STABLE AS $$
 SELECT CASE WHEN t.base_smart_account_id IS NOT NULL THEN t.finalized_evidence::jsonb->>'bundle_transaction_id'
 WHEN t.company_fee_payer IS NULL OR t.dispatch_attempts>0 OR t.state IN ('finalized','finalized_failed') THEN t.transaction_id ELSE NULL END
$$;

-- Suppress only this original UserOperation token effect, not other operations
-- sharing its bundler transaction. Existing native/CCTP metering stays unchanged.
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
 AND NOT EXISTS(SELECT 1 FROM native_transfers t WHERE t.organization_id=d.organization_id AND t.network=d.network AND (t.base_smart_account_id IS NULL AND t.transaction_id=d.transaction_id OR t.base_smart_account_id IS NOT NULL AND t.state='finalized' AND t.finalized_evidence::jsonb->>'bundle_transaction_id'=d.transaction_id AND t.finalized_evidence::jsonb#>>'{user_operation_observation,transfer_log_index}'=d.event_index AND lower(t.recipient)=lower(d.recipient) AND t.amount_raw=d.amount_raw))
 UNION ALL
 SELECT c.organization_id,'cross_chain',c.workflow_id,c.completed_at,w.source_wallet_id,w.source_network FROM native_cctp_completions c
 JOIN native_cctp_workflows w ON w.organization_id=c.organization_id AND w.id=c.workflow_id;
