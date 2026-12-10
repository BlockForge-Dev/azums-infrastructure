-- Apply only as database admin/schema owner in the reviewed schema77/grants
-- transaction. If SET ROLE owner is used, create the role as admin first.
-- A distinct credential/process owns bounded creation. This file neither grants
-- a Turnkey policy nor enables a service, and it never modifies real IAM grants.
-- Provision the LOGIN password privately; do not give this role memberships.
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_catalog.pg_roles WHERE rolname='azums_staging_wallet_provisioner') THEN
  CREATE ROLE azums_staging_wallet_provisioner LOGIN PASSWORD NULL NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS CONNECTION LIMIT 2;
 END IF;
 IF EXISTS(SELECT 1 FROM pg_catalog.pg_roles r WHERE r.rolname='azums_staging_wallet_provisioner'
   AND(r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolinherit OR r.rolreplication OR r.rolbypassrls))
  OR EXISTS(SELECT 1 FROM pg_catalog.pg_auth_members m JOIN pg_catalog.pg_roles r ON r.oid=m.member WHERE r.rolname='azums_staging_wallet_provisioner')
 THEN RAISE EXCEPTION 'separate unprivileged provisioner role required';END IF;
END $$;
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM public.azums_environment WHERE singleton AND environment='staging')
 THEN RAISE EXCEPTION 'staging environment binding required for provisioner connection';END IF;
 EXECUTE format('GRANT CONNECT ON DATABASE %I TO azums_staging_wallet_provisioner',current_database());
END $$;
GRANT USAGE ON SCHEMA public TO azums_staging_wallet_provisioner;
REVOKE ALL ON public.native_browser_provisioner_dispatches,public.native_browser_provisioner_resolutions
 FROM PUBLIC,azums_staging_runtime,azums_staging_wallet_operator,azums_staging_wallet_provisioner;
GRANT SELECT(enrollment_id,organization_id) ON public.native_browser_provisioner_dispatches,public.native_browser_provisioner_resolutions
 TO azums_staging_runtime;
-- Existing native/operator guards need readback to enforce the cross-path fence;
-- they gain no ability to create or amend the service-user dispatch/resolution.
GRANT SELECT ON public.native_browser_provisioner_dispatches,public.native_browser_provisioner_resolutions
 TO azums_staging_wallet_operator,azums_staging_wallet_provisioner;
GRANT INSERT ON public.native_browser_provisioner_dispatches,public.native_browser_provisioner_resolutions
 TO azums_staging_wallet_provisioner;
GRANT SELECT ON public._sqlx_migrations,public.azums_environment,public.organizations,public.organization_financial_admission,
 public.native_wallet_enrollments,public.native_browser_wallet_registrations,
 public.native_wallet_accounts,public.turnkey_oneoff_creations,public.native_browser_oneoff_scopes,
 public.native_browser_oneoff_resolutions TO azums_staging_wallet_provisioner;
GRANT SELECT(id,email_verified,mfa_cipher) ON public.iam_users TO azums_staging_wallet_provisioner;
GRANT SELECT(organization_id,user_id,role,active) ON public.iam_memberships TO azums_staging_wallet_provisioner;
-- PostgreSQL SELECT FOR UPDATE requires UPDATE on at least one column. Grant
-- only id; unchanged row guards still forbid identity mutation.
GRANT UPDATE(id) ON public.organizations,public.native_wallet_enrollments TO azums_staging_wallet_provisioner;
GRANT INSERT ON public.native_wallet_accounts TO azums_staging_wallet_provisioner;
-- The existing AFTER INSERT account trigger schedules read-only observations.
GRANT INSERT(organization_id,wallet_id) ON public.native_wallet_polling TO azums_staging_wallet_provisioner;
GRANT UPDATE(state,provider_suborganization,provider_wallet,provider_customer_root,provider_activity,last_code,updated_at)
 ON public.native_wallet_enrollments TO azums_staging_wallet_provisioner;
REVOKE ALL ON public.native_browser_oneoff_scopes,public.native_browser_oneoff_replies,public.native_browser_oneoff_resolutions
 FROM azums_staging_wallet_provisioner;
GRANT SELECT ON public.native_browser_oneoff_scopes,public.native_browser_oneoff_resolutions TO azums_staging_wallet_provisioner;
-- The founder exception rechecks only original timestamps/closure and absence
-- of a reply; it cannot read device envelopes or mutate historical approvals.
GRANT SELECT(scope_id) ON public.native_browser_oneoff_replies TO azums_staging_wallet_provisioner;
GRANT SELECT(attempt_id,expires_epoch,closed_at) ON public.turnkey_native_device_windows TO azums_staging_wallet_provisioner;
GRANT SELECT(id,attempt_id,expires_epoch) ON public.turnkey_native_setup_sessions TO azums_staging_wallet_provisioner;
GRANT SELECT(session_id,expires_epoch) ON public.turnkey_native_setup_preparations TO azums_staging_wallet_provisioner;
-- Reuse the existing read-only subscription/developer/grace admission checks.
-- Payment secrets, buyer contact fields and billing write authority are absent.
GRANT SELECT(organization_id,id,checkout_id) ON public.commercial_subscriptions TO azums_staging_wallet_provisioner;
GRANT SELECT(organization_id,checkout_id) ON public.commercial_renewal_consents TO azums_staging_wallet_provisioner;
GRANT SELECT(id,organization_id,checkout_id) ON public.commercial_payment_receipts TO azums_staging_wallet_provisioner;
GRANT SELECT(id,organization_id,environment) ON public.commercial_checkouts TO azums_staging_wallet_provisioner;
GRANT SELECT(id,organization_id,valid_from,valid_until,plan_document,plan_sha256,receipt_id)
 ON public.commercial_access_grants TO azums_staging_wallet_provisioner;
GRANT SELECT(grant_id) ON public.commercial_access_revocations TO azums_staging_wallet_provisioner;
GRANT SELECT(organization_id,invoice_id,grace_until) ON public.commercial_billing_notifications TO azums_staging_wallet_provisioner;
GRANT SELECT(id,subscription_id,outcome,period_start,receipt_id)
 ON public.commercial_subscription_invoices TO azums_staging_wallet_provisioner;
-- No native scope/resolution writes, financial/signing authority, sequences,
-- owner/migrator membership or security-definer functions are granted.
