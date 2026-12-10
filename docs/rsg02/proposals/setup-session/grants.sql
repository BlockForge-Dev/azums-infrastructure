BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='30s';
DO $$ BEGIN
 IF current_database()<>'azums_staging'
 OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
 OR (SELECT count(*) FROM _sqlx_migrations WHERE success)<>74
 OR (SELECT max(version) FROM _sqlx_migrations)<>74
 THEN RAISE EXCEPTION 'exact staging schema74 required';END IF;
END $$;
GRANT SELECT ON public.turnkey_native_setup_sessions,public.turnkey_native_setup_preparations TO azums_staging_runtime;
GRANT SELECT,INSERT ON public.turnkey_native_setup_sessions,public.turnkey_native_setup_preparations TO azums_staging_wallet_operator;
COMMIT;
