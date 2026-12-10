# Wallet device transport defect — 23 November 2026

The schema71 backend repair is installed on staging, with the existing Lovable
UI, original database records and sequences preserved. It does not establish a
successful customer wallet creation or ownership proof.

Candidate `314db30e-3943-47f9-9409-8db7f479451b` consumed its single reservation.
The native helper reached its attempted-submit branch and returned
`unknown_outcome`, without a provider activity ID. The finite session then
closed the original allowance and removed its owned watchdog. Do not reset this
guard, erase the record, resubmit the helper, or substitute another customer.

The following read-only check made six authenticated provider queries. Within
the complete bounded inventory it found five activities, one unchanged child,
no matching creation activity and no binding of this customer's credential.
That is evidence of non-acceptance at the observation time, not permission for a
new attempt and not a database disposition. No customer ownership assertion was
performed. The inherited inspector's `case_source` label mentions 20 November;
this run actually loaded the frozen **23 November candidate above**. Preserve
the raw result and use this explicit correction when interpreting it.

## Confirmed transport incompatibility

A public unauthenticated HEAD of `https://app.turnkey.com/users` returned an
enforced `connect-src` policy that permits its own origin and listed third
parties, but excludes `https://api.turnkey.com`. The helper targets that excluded
API origin. The original console/network denial was not retained before normal
navigation. Therefore the current CSP explains the incompatibility; do not
represent it as a captured original-request failure trace or rewrite the
uncertain financial record from this inference.

The origin/console preflight missed this restriction. No browser policy was
changed or bypassed. A normal full-input copy verified the helper exactly before
Enter; Chrome's accessibility ValuePattern exposed only its final line. The
manual full-readback execution record preserves that distinction.

Official public dashboard asset `/assets/index-D0I4Smry.js`, SHA-256
`f4301a50c5dd2e247482a2562f4399fbd24a28b234ef66725873e9cba4f9d241`,
contains native dashboard paths under `/tkhq/api/v1/` and SDK API paths under
`/public/v1/`. This does **not** prove those transports interchangeable. No
undocumented submission endpoint has been invoked or invented.

## Required next engineering work

1. Verify a provider-supported native approval and submission arrangement,
   including CSP/CORS, exact-body binding, expiry and one-use admission.
2. Validate the actual transport before asking for a device approval. A public
   CSP permission alone is insufficient. The local controller now rejects
   missing, CSP-only or security-bypass transport evidence before reserving an
   SSH session or opening a timer.
3. Reconcile the consumed original request conclusively through the applicable
   evidence policy. Keep it held until that gate is satisfied.
4. Only then prepare a separately journaled attempt within the authorized scope,
   using the retained customer registration and genuine native approval.
5. Require positive Rust result reconciliation, customer-only root inspection,
   exactly one expected child delta, two real account records and the customer's
   ownership assertion before declaring wallet acceptance.

There is no production acceptance, funded workflow, transaction signing,
reusable creation policy, or completed RSG-02 claim from this run.
