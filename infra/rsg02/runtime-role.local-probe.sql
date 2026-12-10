-- LOCAL LAB ONLY. This is not a staging migration or an approved grant script.
DO $$ BEGIN
  IF current_database() <> 'azums_rsg02_restore' THEN
    RAISE EXCEPTION 'isolated local restore database required';
  END IF;
END $$;
CREATE ROLE azums_rsg02_runtime_probe LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE
    NOINHERIT NOREPLICATION NOBYPASSRLS CONNECTION LIMIT 8 PASSWORD NULL;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO azums_rsg02_runtime_probe;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO azums_rsg02_runtime_probe;
REVOKE INSERT, UPDATE, DELETE ON public._sqlx_migrations FROM azums_rsg02_runtime_probe;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO azums_rsg02_runtime_probe;
