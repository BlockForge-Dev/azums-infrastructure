-- Column-only acceptance metadata lookup; never grant audit details or writes.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='30s';
DO $$ BEGIN
 IF current_database()<>'azums_staging'
 OR NOT EXISTS(SELECT 1 FROM azums_environment WHERE singleton AND environment='staging')
 OR (SELECT count(*) FROM _sqlx_migrations WHERE success)<>71
 OR (SELECT max(version) FROM _sqlx_migrations)<>71
 THEN RAISE EXCEPTION 'exact staging schema71 required'; END IF;
END $$;
GRANT SELECT(organization_id,actor_id,action,object_id,created_at)
 ON public.iam_audit TO azums_staging_wallet_operator;
COMMIT;
