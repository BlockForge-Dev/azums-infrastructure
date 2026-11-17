# Current roadmap — V2 M00–M35

Updated: 17 November 2026. Source: [V2 roadmap](../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), version 2.0.

Active: [V2 M30 Developer platform, public pages and consent-scoped support](../v2/m30/README.md), locally verified engineering slice. Three independent developer usability sessions, hosted delivery, real provider/security/production acceptance and full M30 remain open.

| V2 milestone | Required result | Current state |
| --- | --- | --- |
| M00 | Founder charter, company category and ownership | PLANNING APPROVED — FORMAL SIGNATURE PENDING |
| M01 | Buyer discovery and paid-pilot design | DEFERRED BY USER - preparation retained; real customer evidence open |
| M02 | Incorporation, finance and legal entity formation | DEFERRED BY USER - acceptance open |
| M03 | Jurisdiction, product compliance and non-custodial legal opinion | DEFERRED BY USER - acceptance open |
| M04 | Competitive product scope and parity matrix | DEFERRED BY USER - acceptance open |
| M05 | BRD, PRD, API contracts and financial threat model | DEFERRED BY USER - formal review/acceptance open |
| M06 | Signing, RPC, gas, KYT and PSP provider selection | DEFERRED BY USER - real provider selection/acceptance open |
| M07 | Revenue model, tariffs, subscription and unit economics | DEFERRED BY USER - acceptance open |
| M08 | Greenfield repository, CI/CD and secure environments | LOCAL ENGINEERING VERIFIED - 13 Rust tests; 15 foundation, 12 worker, 12 IAM and 6 browser check groups pass. Hosted/formal acceptance open. |
| M09 | Multitenancy, team access, KYB and onboarding | LOCAL ENGINEERING VERIFIED - 16 Rust tests; 11 onboarding API, 9 final onboarding browser, 15 foundation, 12 worker, 12 IAM and 6 final legacy browser check groups pass. Real KYB, future financial-object isolation and hosted/formal acceptance open. |
| M10 | Asset and network registry + source connection | LOCAL ENGINEERING VERIFIED - 20 Rust tests; 83 API/runtime/browser groups, 39 HTTP source cases and four public metadata observations pass. Manifest approval signature, real dual-provider and hosted/formal acceptance open. |
| M11 | External non-custodial signer adapter and key-boundary proof | LOCAL ADAPTER VERIFIED - 24 Rust tests and 103 runtime/browser groups pass. Real signer/key-control certification required; full milestone not done. |
| M12 | Programmable customer wallet provisioning (Solana + Base) | LOCAL FIXTURE VERIFIED - 26 Rust tests and 124 runtime/browser groups pass; 100 simulated customer wallets map without collision. M11 certification and real provider-backed paths on both chains remain open; full milestone not done. |
| M13 | Dedicated deposit destinations and user attribution | LOCAL FIXTURE VERIFIED - 28 Rust tests, 144 runtime/browser groups and 100 synthetic customer deposits across three assets. Real receiving addresses, ATA/rent verification, Base allocation and deposits remain open; full milestone not done. |
| M14 | Solana USDC and USDT indexer and finality | LOCAL RPC-FIXTURE VERIFIED - 33 Rust tests, 167 runtime/browser groups and 100 exact USDC/USDT observations; disconnect/backfill, retained forks and fixture finality tested. Live transport, independent RPCs, actual signatures/finality and customer deposit binding remain open; full milestone not done. |
| M15 | Base USDC indexer and finality | LOCAL RPC-FIXTURE VERIFIED - 38 Rust tests, 191 runtime/browser groups and 100 exact Base USDC log observations; distinct unsafe/safe/finalized states, replacement history and replay recovery tested. Live provider transport, ordinary/system transaction compatibility, actual receipt/signature/L1 finality and customer deposit binding remain open; full milestone not done. |
| M16 | Collection API, deposit detection, webhooks and unmatched queue | LOCAL FIXTURE VERIFIED - 40 Rust tests, 217 runtime/browser groups, 200 exact three-asset events and 100 concurrent duplicate HTTP deliveries; worker crash, outage, lost ACK, unmatched/conflict, immutable mappings and signed outbox/inbox tested. Real deposit.verified, financial credits and external receiver acceptance remain open; full milestone not done. |
| M17 | Payment order and hosted stablecoin checkout | LOCAL CHECKOUT FIXTURE VERIFIED - 44 Rust tests and 247 runtime/browser groups; immutable three-asset quotes, branding/asset snapshots, exact expiry/allocation states, minimal payer links, 100 admission retries and signed notification recovery tested. Real address/QR, payer wallet, verified payment, invoice settlement and hosted acceptance remain open; full milestone not done. |
| M18 | Payout transaction engine for Solana and Base | LOCAL DEVELOPMENT PAYOUT VERIFIED - 46 Rust tests and 273 runtime/browser groups. Immutable customer-approved payout envelopes, native-unit fee caps, source sequence reservation, durable dispatch and uncertainty-preserving lookup. No native transaction, actual payout verification or live broadcast; full milestone open. |
| M19 | Batch payout orchestration and partial success | LOCAL BATCH ORCHESTRATION VERIFIED - 50 Rust tests and 301 runtime/browser groups. Independent child approvals, exact outcome counts, safe unsigned re-preparation, immutable attempt/snapshot history and deterministic fixture accounting. Native payout, real fee/billing and hosted acceptance remain open; full milestone not done. |
| M20 | Financial authorization, policies and budgets | LOCAL FINANCIAL GATES VERIFIED - 54 Rust tests and 329 runtime/browser groups. Atomic fixture reservations, immutable policy digests, one-use dispatch, exact budget/rate limits and monitor-only bypass disclosure. Certified signer and real financial acceptance remain open; full milestone not done. |
| M21 | Solana gas fee payer sponsorship | LOCAL SOLANA FEE OBLIGATIONS VERIFIED - 58 Rust tests and 357 runtime/browser groups. Separate company/customer signatures, atomic fee liabilities, tenant/day caps, halt and conservative cost recovery. Actual SOL spend/rent and certified live paths remain open; full milestone not done. |
| M22 | Base sponsored gas on certified smart-account path | LOCAL BASE SMART-ACCOUNT BOUNDARY VERIFIED - 62 Rust tests and 151 selected runtime/browser groups. Explicit fixture eligibility, EOA/relay rejection, exact ETH fee liabilities and customer/company protocol signatures. Native smart-account/paymaster execution, funding and certification remain open; full milestone not done. |
| M23 | Customer treasury registration and auto-sweeping | LOCAL MANUAL TREASURY BOUNDARY VERIFIED - 63 Rust tests and 145 selected runtime/browser groups. Protocol ownership challenges, exact deposit allocations, reviewed payouts, cap/gas decisions and recovery. Native ownership/balances, restricted delegation, live sweeping and full M23 remain open. |
| M24 | KYT, sanctions, KYB and risk control integration | LOCAL FIXTURE BOUNDARY VERIFIED - 65 Rust tests; 200 selected API/browser groups. Current KYB, four-subject screening, independent review, immutable evidence and dispatch fences. Vendor/legal/native/full acceptance open. |
| M25 | USDC CCTP transfer orchestration on Solana and Base | LOCAL FIXTURE BOUNDARY VERIFIED - 68 Rust tests; 197 selected API/browser groups. Separate burn/attestation/mint states, two customer authorizations, immutable nonce/dispatch identities and recovery without reburn. Circle/native/independent/full acceptance open. |
| M26 | Verified Outcomes: orders, invoices, payout obligations | LOCAL FIXTURE BOUNDARY VERIFIED - 71 Rust tests; 158 selected API/browser groups. Conserved 1:N/N:1 allocations, separate movement/business truth, exact customer assertions, disputes and changed-evidence withdrawal. Native/ERP/customer/finance/full acceptance open. |
| M27 | Proof receipts, reconciliation exports and evidence verifier | LOCAL ISSUER/FIXTURE BOUNDARY VERIFIED - 74 Rust tests; 113 selected API/browser groups; 30 regular-auditor API reconstructions. Separate Ed25519 as-of issuer statements, original protocol/source checks, trust labels and exact JSON/CSV exports. Native/ERP/vendor/independent/hosted/full acceptance open. |
| M28 | Recovery engine and Financial Failure Lab | LOCAL RECOVERY/FIXTURE BOUNDARY VERIFIED - 77 Rust tests; 136 selected API/browser groups; 18 repeatable fault scripts. Assigned immutable evidence cases, revision-fenced actions, original-identity lookup, safe outbox replay and unknown-preserving escalation. Native/provider/ERP/independent/hosted/full acceptance open. |
| M29 | Subscriptions, metering and full billing ledger | LOCAL BILLING SLICE VERIFIED - 81 Rust tests; 90 selected API/browser groups; 10,000 canonical event replays. Versioned tariffs, transactional quotas, exact invoices/credits, balanced ledger, authenticated fixture callbacks and dunning with recovery retained. Finance, real PSP, hosted/independent/full acceptance open. |
| M30 | Dashboard, API docs, SDK, website and customer support | LOCAL DX/SUPPORT SLICE VERIFIED - 84 Rust tests; 77 selected SDK/API/browser groups; three scripted asset journeys. 148-operation typed SDK, 255-operation reference, public availability/help pages, cross-product transaction tracing and revocable support exports. Independent developers 0; hosted/provider/full acceptance open. |
| M31 | Independent signing, treasury, product and billing security assessment | NOT STARTED UNDER V2 |
| M32 | Production SRE, provider redundancy, backup/restore and customer support | NOT STARTED UNDER V2 |
| M33 | Pilot customers, comparator benchmark and pricing feedback | NOT STARTED UNDER V2 |
| M34 | Full finance, legal and go-to-market launch readiness | NOT STARTED UNDER V2 |
| M35 | Founder launch certificate and gated private beta | NOT STARTED UNDER V2 |

## Historical implementation mapping

| Historical label | Overlapping V2 work | Boundary |
| --- | --- | --- |
| V1 M06 engineering foundation | V2 M08 | Existing Rust/API/worker/PostgreSQL/Compose and local tests; V2 fake signer/indexer, delivery/environment/hosted gates still need review. |
| V1 M07 identity sandbox | V2 M09 | Existing organizations, roles, MFA, keys and UI; KYB, pricing-plan/legal eligibility and isolation of future financial objects remain open. |
| V1 next M08 asset registry | V2 M10 | Not implemented; V2 M06 provider dependencies must be tracked. |

The existing code, database, SQL migration bytes, tags and evidence are preserved. Old test counts certify only their recorded local scope. No V2 milestone becomes complete through renumbering. No deployment, provider contract, customer interview, legal approval or live payment is implied by this planning reset.
