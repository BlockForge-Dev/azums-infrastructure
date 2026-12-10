-- Separate operator only. No runtime write authority or account grants added.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='30s';
DO $$ BEGIN
 IF current_database()<>'azums_staging'
 OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
 OR (SELECT count(*) FROM _sqlx_migrations WHERE success)<>73
 OR (SELECT max(version) FROM _sqlx_migrations)<>73
 THEN RAISE EXCEPTION 'exact staging schema73 required'; END IF;
END $$;
GRANT SELECT ON public.turnkey_native_unused_preparation_reviews TO azums_staging_runtime;
GRANT SELECT,INSERT ON public.turnkey_native_unused_preparation_reviews TO azums_staging_wallet_operator;
COMMIT;
