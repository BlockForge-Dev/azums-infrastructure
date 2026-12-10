-- Staging schema69 delta only. Do not reapply or widen other runtime grants.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='30s';
DO $$ BEGIN
 IF current_database()<>'azums_staging'
  OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
  OR (SELECT count(*) FROM _sqlx_migrations WHERE success)<>69
  OR (SELECT max(version) FROM _sqlx_migrations)<>69
 THEN RAISE EXCEPTION 'exact staging schema69 required'; END IF;
END $$;
GRANT SELECT ON public.turnkey_preparation_abandonments TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_preparation_abandonments TO azums_staging_wallet_operator;
COMMIT;
