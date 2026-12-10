-- Apply after all 76 migrations, as the separate schema owner/admin.
-- Include staging-runtime-tables.sql in the SAME transaction before COMMIT.
BEGIN;
SET LOCAL lock_timeout='5s';
SET LOCAL statement_timeout='60s';
DO $$ BEGIN
 IF current_database()<>'azums_staging' OR NOT EXISTS(SELECT 1 FROM public.azums_environment WHERE singleton AND environment='staging')
 THEN RAISE EXCEPTION 'exact staging database/environment required'; END IF;
 IF (SELECT count(*) FROM public._sqlx_migrations WHERE success)<>76 OR (SELECT max(version) FROM public._sqlx_migrations)<>76
 THEN RAISE EXCEPTION 'exact successful migration prefix required'; END IF;
 IF EXISTS(SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef)
 THEN RAISE EXCEPTION 'unreviewed security-definer function'; END IF;
END $$;
GRANT USAGE ON SCHEMA public TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT SELECT ON public._sqlx_migrations,public.azums_environment,public.deployment_promotions,
 public.turnkey_original_case_dispositions,public.turnkey_continuation_approvals,public.turnkey_continuation_intents,
 public.turnkey_oneoff_creations,public.turnkey_oneoff_events,public.turnkey_oneoff_resolutions,public.turnkey_oneoff_watchdog_ticks
 TO azums_staging_runtime;
-- The ordinary watchdog can only close guards through existing immutable
-- transition checks; it cannot insert a creation or create/alter an approval.
GRANT UPDATE(state,closed_at,closure_sha256) ON public.turnkey_oneoff_creations TO azums_staging_runtime;
GRANT INSERT ON public.turnkey_oneoff_events,public.turnkey_oneoff_watchdog_ticks TO azums_staging_runtime;
GRANT SELECT ON public._sqlx_migrations,public.azums_environment,public.organizations,
 public.native_wallet_enrollments,public.native_wallet_accounts,public.turnkey_oneoff_creations,public.turnkey_oneoff_events,
 public.turnkey_oneoff_resolutions,public.turnkey_oneoff_watchdog_ticks,public.turnkey_continuation_approvals,
 public.turnkey_continuation_intents,public.turnkey_original_case_dispositions TO azums_staging_wallet_operator;
GRANT SELECT(id,email_verified,mfa_cipher) ON public.iam_users TO azums_staging_wallet_operator;
GRANT SELECT(organization_id,user_id,role,active) ON public.iam_memberships TO azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_original_case_dispositions,public.turnkey_continuation_approvals,
 public.turnkey_continuation_intents,public.turnkey_oneoff_creations,public.turnkey_oneoff_events,
 public.turnkey_oneoff_resolutions,public.turnkey_oneoff_watchdog_ticks TO azums_staging_wallet_operator;
GRANT UPDATE(state,dispatch_attempts,reserved_at,closed_at,closure_sha256,provider_activity,provider_child,result_sha256)
 ON public.turnkey_oneoff_creations TO azums_staging_wallet_operator;
-- Existing BEFORE triggers acquire organization/guard row locks as invoker.
-- PostgreSQL requires a column UPDATE privilege for SELECT FOR UPDATE. Give
-- only the referenced ID column, not organization status, names or IAM fields.
GRANT UPDATE(id) ON public.organizations,public.turnkey_oneoff_creations TO azums_staging_wallet_operator;
GRANT USAGE,SELECT ON SEQUENCE public.diagnostic_events_sequence_seq,public.iam_audit_sequence_seq,
 public.fixture_events_sequence_seq,public.billing_usage_events_ordinal_seq,public.fixture_risk_cases_sequence_seq,
 public.turnkey_oneoff_events_id_seq,public.native_business_assertions_ordinal_seq,
 public.native_transfer_fee_observations_ordinal_seq TO azums_staging_runtime;
GRANT USAGE,SELECT ON SEQUENCE public.turnkey_oneoff_events_id_seq TO azums_staging_wallet_operator;
-- No TRUNCATE, trigger/DDL, migration-journal write, IAM/grant or financial
-- journal write authority is assigned to the private wallet operator.

GRANT SELECT ON public.turnkey_preparation_abandonments TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_preparation_abandonments TO azums_staging_wallet_operator;

GRANT SELECT ON public.turnkey_registration_reopens TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_registration_reopens TO azums_staging_wallet_operator;

-- Only the acceptance predicate metadata, never audit details.
GRANT SELECT(organization_id,actor_id,action,object_id,created_at) ON public.iam_audit TO azums_staging_wallet_operator;

GRANT SELECT ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows,
 public.turnkey_native_provider_replies TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows,
 public.turnkey_native_provider_replies TO azums_staging_wallet_operator;
GRANT UPDATE(id) ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows TO azums_staging_wallet_operator;
GRANT UPDATE(state,dispatch_attempts,reserved_at,dispatch_started_at,provider_activity,closed_at,closure_sha256)
 ON public.turnkey_native_device_windows TO azums_staging_wallet_operator;
GRANT UPDATE(state,closed_at,closure_sha256) ON public.turnkey_native_device_windows TO azums_staging_runtime;

GRANT SELECT,INSERT ON public.turnkey_native_unused_preparation_reviews TO azums_staging_wallet_operator;

GRANT SELECT,INSERT ON public.turnkey_native_setup_sessions,public.turnkey_native_setup_preparations TO azums_staging_wallet_operator;
