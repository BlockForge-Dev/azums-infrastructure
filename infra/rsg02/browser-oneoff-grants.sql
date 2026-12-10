-- Include after migration76 and existing staging grants, in the reviewed
-- migration/grants transaction. This assigns no permission to real IAM users.
REVOKE ALL ON public.native_browser_oneoff_scopes,public.native_browser_oneoff_replies,public.native_browser_oneoff_resolutions FROM azums_staging_runtime;
GRANT SELECT ON public.native_browser_oneoff_scopes,public.native_browser_oneoff_replies,
 public.native_browser_oneoff_resolutions TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.native_browser_oneoff_scopes,public.native_browser_oneoff_replies,
 public.native_browser_oneoff_resolutions TO azums_staging_wallet_operator;
GRANT UPDATE(state,dispatch_attempts,dispatch_started_at,closed_at)
 ON public.native_browser_oneoff_scopes TO azums_staging_wallet_operator;
GRANT SELECT ON public.native_browser_wallet_registrations,public.native_browser_wallet_ownership_proofs,
 public.turnkey_native_device_windows,public.turnkey_native_setup_sessions,public.turnkey_native_setup_preparations TO azums_staging_wallet_operator;
GRANT INSERT ON public.native_wallet_accounts TO azums_staging_wallet_operator;
GRANT UPDATE(state,provider_suborganization,provider_wallet,provider_customer_root,provider_activity,last_code,updated_at)
 ON public.native_wallet_enrollments TO azums_staging_wallet_operator;
-- The runtime has SELECT only on the new operator sidecars. Creation dispatch,
-- timeout closure, acceptance and immutable evidence appends remain private.
