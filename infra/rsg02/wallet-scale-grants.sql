-- Layer after the reviewed staging runtime and one-wallet provisioner grants.
-- Budget windows are inserted by the database owner in a separate review.
DO $$ BEGIN
 IF NOT EXISTS(SELECT 1 FROM public.azums_environment WHERE singleton AND environment='staging')
 THEN RAISE EXCEPTION 'staging environment binding required for scaled wallet grants'; END IF;
END $$;

REVOKE ALL ON public.native_wallet_scale_limits,public.native_wallet_scale_provider_budgets,
 public.native_wallet_scale_batches,public.native_wallet_scale_jobs,public.native_wallet_scale_dispatches,
 public.native_wallet_scale_resolutions
 FROM PUBLIC,azums_staging_runtime,azums_staging_wallet_operator,azums_staging_wallet_provisioner;

GRANT SELECT ON public.native_wallet_scale_limits,public.native_wallet_scale_provider_budgets TO azums_staging_runtime;
GRANT SELECT,INSERT ON public.native_wallet_scale_batches,public.native_wallet_scale_jobs TO azums_staging_runtime;
-- The API only needs to distinguish a held dispatch from ordinary queue work.
GRANT SELECT(job_id,organization_id) ON public.native_wallet_scale_dispatches,public.native_wallet_scale_resolutions
 TO azums_staging_runtime;
-- The historical operator can enforce the shared reference fence if it inserts
-- a canonical enrollment. Provider documents and mutation privileges are absent.
GRANT SELECT(id,organization_id,customer_reference) ON public.native_wallet_scale_jobs TO azums_staging_wallet_operator;

GRANT SELECT ON public.native_wallet_scale_limits,public.native_wallet_scale_provider_budgets,
 public.native_wallet_scale_batches,public.native_wallet_scale_jobs,public.native_wallet_scale_dispatches,
 public.native_wallet_scale_resolutions TO azums_staging_wallet_provisioner;
GRANT INSERT ON public.native_wallet_scale_dispatches,public.native_wallet_scale_resolutions TO azums_staging_wallet_provisioner;
