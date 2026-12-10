-- REVIEWED LOCAL PREPARATION ONLY; live execution requires separate approval.
-- Run once as an isolated database administrator, not as an application.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='60s';
DO $$
BEGIN
 IF current_database()<>'azums_staging' OR NOT EXISTS(SELECT 1 FROM public.azums_environment WHERE singleton AND environment='staging')
 THEN RAISE EXCEPTION 'exact staging database/environment required'; END IF;
 IF EXISTS(SELECT 1 FROM pg_catalog.pg_roles WHERE rolname IN ('azums_staging_owner','azums_staging_migrator','azums_staging_runtime','azums_staging_wallet_operator'))
 THEN RAISE EXCEPTION 'pre-existing deployment roles require reconciliation, not replacement'; END IF;
 IF EXISTS(SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef)
 THEN RAISE EXCEPTION 'unreviewed security-definer function'; END IF;
END $$;
CREATE ROLE azums_staging_owner NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
CREATE ROLE azums_staging_migrator LOGIN PASSWORD NULL NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS CONNECTION LIMIT 1;
CREATE ROLE azums_staging_runtime LOGIN PASSWORD NULL NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS CONNECTION LIMIT 32;
CREATE ROLE azums_staging_wallet_operator LOGIN PASSWORD NULL NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS CONNECTION LIMIT 4;
GRANT azums_staging_owner TO azums_staging_migrator WITH INHERIT FALSE, SET TRUE;
DO $$
DECLARE item record;
BEGIN
 EXECUTE format('ALTER DATABASE %I OWNER TO azums_staging_owner',current_database());
 EXECUTE format('REVOKE ALL ON DATABASE %I FROM PUBLIC',current_database());
 EXECUTE format('GRANT CONNECT ON DATABASE %I TO azums_staging_runtime,azums_staging_wallet_operator,azums_staging_migrator',current_database());
 ALTER SCHEMA public OWNER TO azums_staging_owner;
 REVOKE ALL ON SCHEMA public FROM PUBLIC;
 GRANT USAGE ON SCHEMA public TO azums_staging_runtime,azums_staging_wallet_operator;
 -- Move only objects in this database's public schema. Never REASSIGN OWNED
 -- across a shared cluster or change the legacy administrator's global flags.
 FOR item IN SELECT c.relname FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind IN ('r','p') LOOP
  EXECUTE format('ALTER TABLE public.%I OWNER TO azums_staging_owner',item.relname);
 END LOOP;
 FOR item IN SELECT c.relname FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='S' LOOP
  EXECUTE format('ALTER SEQUENCE public.%I OWNER TO azums_staging_owner',item.relname);
 END LOOP;
 FOR item IN SELECT c.relname FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind='v' LOOP
  EXECUTE format('ALTER VIEW public.%I OWNER TO azums_staging_owner',item.relname);
 END LOOP;
 FOR item IN SELECT p.oid::regprocedure AS signature FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prokind='f' LOOP
  EXECUTE format('ALTER FUNCTION %s OWNER TO azums_staging_owner',item.signature);
 END LOOP;
END $$;
-- No ordinary-service grants until the explicit migrator and post-migration
-- allowlist complete. Passwords are provisioned privately outside this file.
COMMIT;
