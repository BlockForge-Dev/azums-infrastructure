-- Exact staging schema70 delta; retain all earlier grants unchanged.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='30s';
DO $$ BEGIN
 IF current_database()<>'azums_staging'
  OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
  OR (SELECT count(*) FROM _sqlx_migrations WHERE success)<>70
  OR (SELECT max(version) FROM _sqlx_migrations)<>70
 THEN RAISE EXCEPTION 'exact staging schema70 required'; END IF;
END $$;
GRANT SELECT ON public.turnkey_registration_reopens TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_registration_reopens TO azums_staging_wallet_operator;
COMMIT;
