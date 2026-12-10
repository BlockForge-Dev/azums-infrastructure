-- Additive asset accounting for an explicitly isolated local test token.
-- No profile is seeded and no provider, wallet or execution permission is enabled.
CREATE TABLE native_local_test_asset_profiles (
 organization_id uuid PRIMARY KEY REFERENCES organizations(id),environment text NOT NULL CHECK(environment='staging'),
 asset text NOT NULL CHECK(asset='TEST_USDT'),network text NOT NULL CHECK(network='solana_devnet'),
 mint text NOT NULL CHECK(mint='C9cmcgqgaD1P1wGjyHpc1SLsHCiD8VHJCKyGciPrGyDe'),decimals integer NOT NULL CHECK(decimals=6),
 issuer text NOT NULL CHECK(issuer='isolated_local_test_system_not_tether'),
 created_by uuid NOT NULL REFERENCES iam_users(id),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 expires_at timestamptz NOT NULL CHECK(expires_at>created_at AND expires_at<=created_at+interval '24 hours'),
 UNIQUE(organization_id,asset)
);
CREATE TRIGGER native_local_asset_profile_retained BEFORE UPDATE OR DELETE ON native_local_test_asset_profiles FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
ALTER TABLE native_transfers ADD COLUMN asset text NOT NULL DEFAULT 'USDC' CHECK(asset IN ('USDC','TEST_USDT'));
CREATE FUNCTION native_transfer_asset_identity() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF TG_OP='UPDATE' AND NEW.asset IS DISTINCT FROM OLD.asset THEN RAISE EXCEPTION 'original native asset cannot change';END IF;
 IF TG_OP='INSERT' AND NEW.asset='TEST_USDT' AND (NEW.network='solana_devnet' AND NEW.cctp_workflow_id IS NULL AND NEW.base_smart_account_id IS NULL
 AND NEW.kind IN ('payout','batch_item','treasury') AND NEW.plan_document::jsonb->>'network'='solana_devnet'
 AND NEW.plan_document::jsonb#>>'{transfer,asset}'='TEST_USDT'
 AND EXISTS(SELECT 1 FROM native_local_test_asset_profiles p WHERE p.organization_id=NEW.organization_id AND p.expires_at>clock_timestamp())) IS NOT TRUE
 THEN RAISE EXCEPTION 'explicit isolated local test asset profile required';END IF;
 IF NEW.asset='USDC' AND COALESCE(NEW.plan_document::jsonb#>>'{transfer,asset}','USDC')<>'USDC'
 THEN RAISE EXCEPTION 'native transfer asset differs from original plan';END IF;
 RETURN NEW;
END;$$;
CREATE TRIGGER native_transfer_asset_identity BEFORE INSERT OR UPDATE ON native_transfers FOR EACH ROW EXECUTE FUNCTION native_transfer_asset_identity();
ALTER TABLE native_receiving_accounts DROP CONSTRAINT native_receiving_accounts_asset_check;
ALTER TABLE native_receiving_accounts ADD CONSTRAINT native_receiving_asset_supported CHECK(asset IN ('USDC','TEST_USDT'));
CREATE OR REPLACE FUNCTION native_receiving_identity() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM native_wallet_accounts a WHERE a.id=NEW.wallet_id AND a.organization_id=NEW.organization_id
 AND a.environment=NEW.environment AND a.network=NEW.network
 AND CASE WHEN a.network='base_sepolia' THEN lower(a.address)=NEW.owner_address AND NEW.address=NEW.owner_address ELSE a.address=NEW.owner_address END)
 OR NOT(NEW.asset='USDC' AND (NEW.network='base_sepolia' AND NEW.token_identifier='0x036CbD53842c5426634e7929541eC2318f3dCF7e'
 OR NEW.network='solana_devnet' AND NEW.token_identifier='4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU')
 OR NEW.asset='TEST_USDT' AND NEW.network='solana_devnet' AND EXISTS(SELECT 1 FROM native_local_test_asset_profiles p WHERE p.organization_id=NEW.organization_id AND p.mint=NEW.token_identifier AND p.expires_at>clock_timestamp()))
 THEN RAISE EXCEPTION 'native receiving identity does not match customer wallet and exact asset';END IF;
 RETURN NEW;
END;$$;

CREATE VIEW native_wallet_asset_liabilities AS
 SELECT organization_id,wallet_id,asset,sum(principal_raw) AS principal_raw FROM (
 SELECT organization_id,wallet_id,asset,amount_raw AS principal_raw FROM native_transfers
 WHERE cctp_workflow_id IS NULL AND base_smart_account_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed')
 UNION ALL SELECT organization_id,source_wallet_id,'USDC',principal_held FROM native_cctp_reservations WHERE principal_held>0
 ) r GROUP BY organization_id,wallet_id,asset;
-- Preserve the old USDC projection; native fees aggregate every asset in one wallet.
CREATE OR REPLACE VIEW native_wallet_liabilities AS
 SELECT organization_id,wallet_id,sum(principal_raw) AS principal_raw,sum(native_raw) AS native_raw,sum(unsettled) AS unsettled FROM (
 SELECT organization_id,wallet_id,CASE WHEN asset='USDC' THEN amount_raw ELSE 0 END AS principal_raw,
 CASE WHEN company_fee_payer IS NULL THEN max_fee_raw ELSE 0 END AS native_raw,1::bigint AS unsettled FROM native_transfers
 WHERE cctp_workflow_id IS NULL AND base_smart_account_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed')
 UNION ALL SELECT organization_id,source_wallet_id,principal_held,source_fee_held,1 FROM native_cctp_reservations WHERE principal_held>0 OR source_fee_held>0
 UNION ALL SELECT organization_id,destination_wallet_id,0,destination_fee_held,1 FROM native_cctp_reservations WHERE destination_fee_held>0
 ) r GROUP BY organization_id,wallet_id;
CREATE VIEW native_daily_asset_admissions AS
 SELECT organization_id,created_at,amount_raw,asset FROM native_transfers WHERE cctp_workflow_id IS NULL AND state NOT IN ('cancelled_unsigned','expired_unsigned')
 UNION ALL SELECT organization_id,created_at,amount_raw,'USDC' FROM native_cctp_reservations WHERE NOT closed_before_burn
 UNION ALL SELECT organization_id,created_at,amount_raw,'USDC' FROM native_base_paymaster_liabilities WHERE transfer_id IS NULL AND state NOT IN ('expired_unsigned','closed_without_transfer');
CREATE OR REPLACE VIEW native_daily_principal_admissions AS SELECT organization_id,created_at,amount_raw FROM native_daily_asset_admissions WHERE asset='USDC';

-- Isolated test evidence only. No real vendor clearance is represented here.
CREATE TABLE native_local_screen_requests (
 id uuid PRIMARY KEY,organization_id uuid NOT NULL REFERENCES organizations(id),wallet_id uuid NOT NULL,
 network text NOT NULL CHECK(network IN ('solana_devnet','base_sepolia')),recipient text NOT NULL,
 asset text NOT NULL CHECK(asset IN ('USDC','TEST_USDT')),amount_raw numeric(78,0) NOT NULL CHECK(amount_raw>0),
 intent_sha256 text NOT NULL CHECK(intent_sha256~'^[a-f0-9]{64}$'),created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 UNIQUE(organization_id,intent_sha256),FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id)
);
CREATE TABLE native_local_screen_results (
 request_id uuid PRIMARY KEY REFERENCES native_local_screen_requests(id),
 decision text NOT NULL CHECK(decision IN ('clear','review','block','unknown')),
 document text NOT NULL,document_sha256 text NOT NULL CHECK(document_sha256~'^[a-f0-9]{64}$'),
 verified_key_sha256 text NOT NULL,expires_epoch bigint NOT NULL,
 recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TRIGGER native_local_screen_request_retained BEFORE UPDATE OR DELETE ON native_local_screen_requests FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
CREATE TRIGGER native_local_screen_result_retained BEFORE UPDATE OR DELETE ON native_local_screen_results FOR EACH ROW EXECUTE FUNCTION native_financial_append_only();
