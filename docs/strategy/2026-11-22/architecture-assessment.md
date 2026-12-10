# Architecture assessment

## Actual architecture

`apps/api` hosts the existing Axum service. `crates/identity` coordinates tenant/session/API-key authorization, financial state transitions, native provider workflows, operational read views and commercial billing. PostgreSQL is the durable financial record. `crates/platform` supplies configuration, deployment identity, database authority and shared bounded admission. The ordinary runtime does not acquire operator or migration authority.

`crates/providers` contains Turnkey/passkey, Alchemy/node observation, native Solana/Base transaction construction/verification, fee sponsorship, CCTP, receipt and webhook adapters. `crates/signer` contains existing signer-oriented controls. Those modules are not interchangeable proof that Azums can authorize a customer's money. Native transfer creation, customer approval/signature, dispatch reservation, reconciliation and finality are separate boundaries.

Local/sandbox fixture workflows and staging native workflows are explicitly separate execution modes within this platform. They are not two new products to be rebuilt. `crates/platform/src/runtime.rs` rejects fixture/fault/signer configuration in real-service environments. Test-only modules and TEST_USDT do not establish official token or real-provider acceptance.

The Lovable-derived React 19/TypeScript frontend is `apps/web`. TanStack Start renders the website and existing customer/internal routes. Its typed clients validate contracts and call Rust. It does not own financial state. Customer session/MFA, staff grants and API keys retain different audiences and permissions. The public payer route remains `/pay/$token`; no sample receiving destination is introduced.

The existing server-side TypeScript SDK is `sdk/typescript`. Its original client covers the historical M30 sandbox contract; the real-service OpenAPI and native browser contracts are different surfaces. The existing webhook verifier is already reusable. Seven typed native GET operations are added only in the isolated candidate, through the same client and explicit staging read-only mode. Native writes retain human MFA requirements.

## Existing source and evidence

The inventory reads all 874 bound source inputs in full, hashes them, indexes declarations/tests/migration objects and records 24 frontend route files. Its 740,140 decoded text lines include generated schemas and historical contracts; this is not 740,140 manually reviewed application lines. Focused semantic review covered authorization, wallet ownership, native admission/orders/transfers/policy, outcomes/assertions, receipt trust, recovery records, SDK transport, staff projections and Lovable screens. This is an engineering assessment, not independent exhaustive security certification.

The current real-service snapshot contains 147 documented operations. The historical SDK contains 148 operation IDs. The native browser metadata contains 77 operations, none present in the historical SDK map. The exact sets and source hashes are recorded in `audit-source-inventory.json`; counts are not claims of full endpoint execution coverage.

RSG-01 passed its executed historical local scope: 275 Rust tests, 165 frontend tests, bounded 1/2/4/8/16/32 workflow cohorts and a 60-minute read/history-growth soak. The later wallet foundation source passed 292 Rust cases, 71 storage checks, 20 startup checks on each platform and the separate restricted-runtime financial harness. Neither packet establishes current hosted capacity or genuine ownership. New strategy source needs its own affected gates; old performance numbers are not silently recertified.

## Decisions

- Retain the Rust/Axum/PostgreSQL financial architecture and existing financial identities.
- Extend the current SDK and existing Lovable screens. Preserve route names, cookies, MFA and wire contracts.
- Fix interpretation defects at the presentation boundary; do not change financial records to make the screen look successful.
- Use the existing obligation, assertion, reconciliation, receipt and webhook systems. Native obligation-allocation strengthening needs a separately reviewed extension of those models, not a parallel ledger.
- Treat provider connection, configured capabilities, tested behavior and production approval as different facts.
- Keep the strategy candidate isolated until review and relevant tests. No release/deployment authorization follows from local PASS.
