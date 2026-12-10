-- Prepared for a separately reviewed staging upgrade. Never run on import.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='30s';
DO $$ BEGIN
 IF current_database()<>'azums_staging'
 OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
 OR (SELECT count(*) FROM _sqlx_migrations WHERE success)<>72
 OR (SELECT max(version) FROM _sqlx_migrations)<>72
 THEN RAISE EXCEPTION 'exact staging schema72 required'; END IF;
END $$;
GRANT SELECT ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows,
 public.turnkey_native_provider_replies TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows,
 public.turnkey_native_provider_replies TO azums_staging_wallet_operator;
GRANT UPDATE(id) ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows TO azums_staging_wallet_operator;
GRANT UPDATE(state,dispatch_attempts,reserved_at,dispatch_started_at,provider_activity,closed_at,closure_sha256)
 ON public.turnkey_native_device_windows TO azums_staging_wallet_operator;
GRANT UPDATE(state,closed_at,closure_sha256) ON public.turnkey_native_device_windows TO azums_staging_runtime;
COMMIT;
