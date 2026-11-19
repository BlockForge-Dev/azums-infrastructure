# Provider-connected acceptance, 19 November 2026

This is genuine-provider evidence plus an integration repair, not certification
of all financial products. The only frontend is `apps/web` (React/TypeScript).
The original Lovable layout and the existing Rust/PostgreSQL authority remain.
Real-money execution and production Paystack collections remain disabled.

## Refreshed provider matrix

| Provider | Configured | Genuine checks this run | Customer workflow acceptance | Production approved |
| --- | --- | --- | --- | --- |
| Alchemy | Yes | Solana Devnet and Base Sepolia identity, finalized/head reads, WebSocket subscription/notification/closure, USDC decimals, transaction and receipt retrieval | Read-only observations tested. No customer payment or transfer inferred from public network activity. | No |
| Turnkey | Yes; non-root platform identity | Authenticated identity read passed | Customer-bound creation still closed: manual passkey handoff and independent timeout watchdog are incomplete. No creation, signing or funds movement attempted. | No |
| Paystack | Yes; TEST only | Authenticated provider access; QA session confirms the original paid NGN checkout, one exact verified receipt and one paid-term grant | Initial purchase verified previously and rechecked. Recurring acceptance fails: subscription amount 13,392,100 differs from consent/plan 13,392,111 minor units. Original provider artifact was disabled; new reconciliation records its verified closure without accepting it. New purchases remain closed. | No |
| AnChain Data API | Yes | One authenticated Ethereum-mainnet reference-address request returned valid address evidence and a fresh score | Intelligence only. No customer screening, sanctions clearance, Base coverage or testnet clearance accepted. | No |
| Circle CCTP | No accepted native workflow | No burn, attestation or mint attempted | Incomplete | No |

The fresh AnChain query used the public USDC Ethereum contract as reference data,
not customer data. It was issued once with a durable dispatch marker and no
automatic retry. Existing credit usage was bounded to one score request (the
provider documents 10 credits). A score is never substituted for Azums's risk
decision, sanctions review or transfer authorization. Staff page refreshes do not
spend screening credits. AnChain is now a distinct provider in the existing
typed readiness contract and Lovable provider table; it is not labelled KYT
clearance. The optional staging overlay mounts its existing credential read-only.

## Subscription repair

`azums-api subscription-close-unaccepted <original-checkout-id>` is a private,
staging-only operator action. It reads the original durable dispatch and issues
authenticated GETs for its exact plan and subscription. It checks the TEST
account, full-plan terms, subscription code, customer, authorization hash and
disabled-renewal status. Missing nested account metadata may be tolerated only
for this closure; contradictory metadata is rejected. Subscription acceptance
validation is unchanged and still rejects the amount mismatch.

Additive migration 0038 stores append-only closure evidence, both exact amounts,
currency and response digest. Closure and subscription activation serialize on
the original dispatch row. Concurrent closure is idempotent. A closed dispatch
cannot reopen or subsequently activate a subscription. No new receipt, invoice,
journal, charge, refund, consent or access grant is produced. Paid access remains
through its existing term. A fresh invoice is not invented for the initial receipt.

The billing UI accepts the new terminal state and stops presenting cancelled or
rejected renewal setup as pending. Readiness now distinguishes an expired TEST
checkout acceptance window from an open one. Neither change enables purchases.

## Evidence and checks

Sanitized evidence is under `evidence/provider-workflows/2026-11-19/`.
`hosted-provider-reads.json` records exact network identities, public testnet
transaction references, subscription notifications and unchanged hosted financial
row counts. `anchain-intelligence.json` records the real response fingerprint and
the explicit intelligence-only boundaries. `existing-checkout-before-reconciliation.json`
records an authenticated QA read without a new payment attempt.

Disposable PostgreSQL tests exercise exact amounts, payment and webhook replay,
cross-tenant rejection, duplicate/reversal handling, grace and paid-term rules,
API key and seat controls, original one-off creation fencing, concurrent closure,
immutable evidence and rejection of later activation. Local synthetic provider
responses test failure branches; these are not presented as hosted provider proof.
Migration registration and byte identity are checked separately. Frontend checks
cover the real TypeScript contracts, exact billing formatting and terminal-state
presentation. Deployment and hosted results are recorded separately after execution.

## Remaining acceptance gates

- Turnkey: complete the customer-controlled manual passkey handoff and independently
  verified timeout fence, display the exact one-off intent and effective expiry,
  then obtain the founder's device approval. Preserve the approved one-workspace
  limit, complete before/after child snapshots and retained activity evidence.
  No reusable creation permission may be installed in the application.
- Paystack: resolve exact fixed-fee subscription behavior with the provider; never
  round an already accepted fee. Validate customer/account evidence independently
  if response nesting differs from the documented contract. Any new settlement
  quote requires explicit consent. Accept creation, renewal, failure/grace,
  cancellation, invoice reconciliation and authenticated webhook replay before
  reopening a bounded TEST purchase cohort. Proposed tariffs and production gates
  remain separate.
- Compliance: validate supported-network coverage and the required screening and
  sanctions products, then connect authoritative risk decisions. An Ethereum score
  does not certify Base or either test network.
- Native collections, checkout, payouts, treasury, sponsorship, USDT, CCTP,
  Verified Outcomes and recovery need their genuine execution/observation workflows
  and acceptance evidence. Provider credentials alone cannot activate them.

References: [Paystack subscription API](https://paystack.com/docs/api/subscription/),
[AnChain provider-maintained endpoint definitions](https://github.com/AnChainAI/anchain-data-mcp),
[Turnkey create-suborganization API](https://docs.turnkey.com/api-reference/activities/create-sub-organization).

## Executed staging result

Release `real_20261119T131201Z_d91cb0f0` is deployed on staging from application
commit `d91cb0f014ec1a213caf003b8984d6deda46636d`, with backend and frontend built
from the same source. Migration 0038 applied; all 37 earlier checksums and original
financial values were preserved. A private database backup was created and its
archive listing verified; a full backup restoration was not performed this run.
Production containers and the public production contract remained unchanged.

The original Paystack TEST dispatch is now `cancelled_unaccepted`, backed by a
fresh authenticated `non-renewing` response. Accepted amount remains 13,392,111
NGN minor units; observed mismatched subscription amount remains 13,392,100.
Repeated closure returns retained evidence without another provider request.
The one original receipt and paid-term grant remain; no subscription or renewal
invoice was accepted. No wallet, provider workspace, signature or payment was
created during this repair.

Local verification passed: 128 Rust workspace tests; the two database tests that
the workspace normally ignores were run separately and passed in disposable
databases; 78 frontend tests in 15 files; TypeScript; both packaged frontend
builds; gateway/renderer/website checks and generated API contracts.

Hosted verification passed: exact published OpenAPI and frontend assets;
anonymous rejection; authenticated reads for membership, access, integrations,
wallet capabilities and billing; cross-tenant and staff-audience rejection;
short-lived read-only QA API-key creation, scope checks, rotation and revocation;
metadata excludes the key secrets. All QA keys were revoked. The initial key test
incorrectly expected HTTP 200 for creation; the API correctly returned 201. That
original test key was reconciled and revoked before the corrected test ran.

Actual Overview, Wallets, Billing, Developers and Team screens were captured with
the task-created QA session, without response interception or mock data. There
were no uncaught browser errors. Billing shows the original exact verified
receipt and paid term and no longer shows the cancelled setup as pending.

GitHub Actions did **not** execute its jobs: GitHub's annotation reports failed
account payments or an insufficient spending limit. Hosted CI is not a pass and
remains separate from the executed local and staging evidence.
