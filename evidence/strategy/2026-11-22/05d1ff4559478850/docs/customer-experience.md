# Existing experience audit and isolated improvements

## Preserved product

The implementation extends the existing Lovable React/TypeScript source. Existing typography, styles, layout primitives, authentication, session hooks, TanStack route files, payer route and backend contracts are retained. No replacement UI directory is introduced into the active application. The separate `.local/strategy` tree is a review candidate, not a second deployed application.

## Website

- Hero and metadata use “Stablecoin Infrastructure Built for Financial Correctness.” The supporting copy explains wallets, collections, checkout, payouts, treasury, risk, evidence and recovery.
- The existing `/site/solutions/marketplaces` and `/site/solutions/fintech` slugs become the two focused kit experiences. Other existing solution routes remain available.
- Both journeys link existing products and include evidence/recovery. They are integration guidance, not fabricated transaction status or automatic entitlement.
- Replace the unsupported 400-seller single-batch example with the accepted 20-item bound. Replace generic signer portability with explicit supported capabilities.
- Clarify that provider configuration is not accepted screening and that production access requires actual acceptance. Remove an unverified fixed launch-date promise.
- Preserve beta request forms/confirmation/email behavior and backend-owned pricing. No production publishing occurs.

## Customer dashboard

A “Solution guides” panel uses existing Lovable `panel`, typography and link conventions inside Overview. Marketplace and fintech steps link existing customer pages. Links follow current read permissions; the panel issues no API calls and grants no new permission. Backend access, MFA and signer controls remain authoritative. It does not convert unavailable balance/throughput metrics into invented zeros or success data.

## Internal Command Center

Correct mixed payment source labels and preserve backend decimal display amounts without a second minor-unit conversion. Billing keeps its separate minor-unit basis. A proposed variable statement is not displayed as a verified collection. Remove an unsupported payout success percentage; expose only finalized loaded payout records when those records are actually loaded. Rename the mixed outcome/recovery total so signed receipts are not counted as unresolved incidents.

The projection remains a bounded read view, not an all-platform financial ledger or token-identity attestation. Backend aggregates and explicit asset/unit/source fields are deferred for reviewed contract work. Staff pages, recent MFA, grants and restriction permissions are preserved. No new privileged endpoint, signing authority or automatic enforcement is introduced.

## Review and limits

Unit/DOM tests cover permissions, existing destinations, no requests from the guide, pending/unknown payout states, exact large/6-decimal strings and proposed-invoice labels. Existing frontend and SDK regressions, type checks, lint and a local production build are required. Local screenshots may demonstrate presentation only; they cannot prove provider connection, real customer sessions or financial execution.

No hosted or user-session screenshot is obtained during this assignment. Any public preview runs on loopback only, with external requests blocked. The website is not published, and the accepted RSG-02 image still contains its original SDK assets. Before integration, rebuild/package the new SDK/download assets and affected application image from the final reviewed source; never claim a source-only change already updated the live download.
