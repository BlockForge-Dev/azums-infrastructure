-- Mutable read scheduling only; wallet identity and balance evidence stay retained.
CREATE TABLE native_wallet_polling (
 organization_id uuid NOT NULL,
 wallet_id uuid PRIMARY KEY,
 next_poll_at timestamptz NOT NULL DEFAULT '-infinity',
 lease_id uuid,
 lease_until timestamptz,
 consecutive_failures integer NOT NULL DEFAULT 0 CHECK(consecutive_failures>=0),
 last_result text CHECK(last_result IN ('observed','provider_deferred','control_changed','binding_changed')),
 last_attempt_at timestamptz,
 FOREIGN KEY(organization_id,wallet_id) REFERENCES native_wallet_accounts(organization_id,id),
 CHECK((lease_id IS NULL)=(lease_until IS NULL))
);
CREATE INDEX native_wallet_polling_due ON native_wallet_polling(next_poll_at,wallet_id);
INSERT INTO native_wallet_polling(organization_id,wallet_id)
 SELECT organization_id,id FROM native_wallet_accounts;
CREATE FUNCTION native_wallet_schedule() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 INSERT INTO native_wallet_polling(organization_id,wallet_id) VALUES(NEW.organization_id,NEW.id);
 RETURN NEW;
END; $$;
CREATE TRIGGER native_wallet_schedule_created AFTER INSERT ON native_wallet_accounts
 FOR EACH ROW EXECUTE FUNCTION native_wallet_schedule();
ALTER TABLE service_heartbeats DROP CONSTRAINT service_heartbeats_detail_code_check;
ALTER TABLE service_heartbeats ADD CONSTRAINT service_heartbeats_detail_code_check
 CHECK(detail_code IN ('poll_complete','provider_deferred','delivery_deferred','not_configured','no_customer_wallets','no_wallets_due','observations_complete'));
