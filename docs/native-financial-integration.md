# Native financial integration

Current unpublished local wallet-control proof, failed-finality recovery and native Overview integration are described in [local-financial-acceptance.md](local-financial-acceptance.md). Migrations 0046/0047 and their local acceptance do not supersede the historical hosted evidence below. No deployment was performed for these changes.

This change implements a genuine-provider USDC path in the existing Rust/Axum service and PostgreSQL database. The original fixture models remain isolated. Lovable React/TypeScript presentation components are reused; no alternate backend, authentication provider or customer ledger is introduced.

**Implementation is not provider acceptance.** The first customer-owned wallet has not been accepted, native payment execution is not activated, and the full twelve-service platform is not production complete. The earlier founder wallet creation allowance stays consumed and closed. No replacement creation, funding or passkey approval is performed by this change.

## Implemented dependency chain

```mermaid
flowchart LR
    A[Accepted customer-controlled wallet] --> B[Verify existing USDC receiving account]
    B --> C[Persist dedicated order and expiry]
    C --> D[Read finalized original transfers]
    D --> E[Retain exact immutable evidence]
    E --> F[Partial / paid / overpaid / late / review]
    A --> G[Policy and balance admission]
    G --> H[Customer reviews exact frozen transfer]
    H --> I[Customer passkey authorizes original signing request]
    I --> J[One durable dispatch fence]
    J --> K[Reconcile original signed transaction]
    K --> L[Settlement evidence and unique usage event]
```

The first node is still an external acceptance prerequisite. No sample accounts, balances, destinations, successful payments or staff clearances are seeded on staging.

| Module | Implemented behavior | Acceptance still outstanding |
| --- | --- | --- |
| Collections | Register a verified existing customer-bound receiving account; exact official USDC mint/contract and six decimals; durable scan cursors and original transaction lookup; immutable deduplicated transfer facts. | First genuine customer wallet/account and deposit; sustained backfill/load measurements; external webhook delivery acceptance. |
| Merchant checkout | Dedicated address per original obligation; opaque encrypted link; backend expiry; partial, on-time, late, overpaid and conflict projections; actual QR; verified payer status and safe refresh. | Real payer demonstration; wallet-compatible Solana payment requests; wrong-token investigation notifications; independent finality certification. |
| Payouts | Exact native message preparation; immutable policy versions and tenant-locked daily/asset/fee admission; customer WebAuthn stamp; verified original signature; persistent one-use signing/dispatch counters; read-only original reconciliation. | Customer signing and testnet funding demonstration; dispatch activation; finalized failed-transaction recovery and genuine customer-activity read acceptance. |
| Batches | Durable immutable ordered membership; deterministic original child identities; explicit per-item preparation; independent signature, state and reservation. | Multi-recipient genuine provider run; measured throughput. There is no claim of all-or-nothing batch execution. |
| Treasury | Register another business-controlled native wallet; verify source and destination control; same-network sweep preparation through the payout kernel; destination control rechecked before submission. | First genuine controlled destination and sweep. No automatic sweeps or gas sponsorship. |
| Outcomes/recovery | Tenant-scoped immutable event references, settlement counts and unresolved original transfers; customer pages and bounded existing staff projections. | Signed outcome certification, attributed business assertions and approved active recovery procedures. Evidence digests are not receipt signatures. |

## Actual HTTP contracts

The additive contract is `docs/contracts/real-service.openapi.json`, version **1.11.0**. Existing historical M30 contracts remain unchanged. `tools/native_financial_contract.py` describes actual Rust handlers and generates `provider-generated.ts` plus browser validation metadata `native-contract.json` through the existing generators. Browser code is `apps/web/src/api/native-financial.ts`.

All organization paths below start with `/v1/organizations/{org}/native/`. Every request requires the existing organization authorization. Reads accept appropriately scoped existing API keys. Mutations require an existing verified human MFA session; an API key cannot borrow a human cookie.

| Path | Methods | Required product permissions |
| --- | --- | --- |
| `collections`, `collections/{id}` | GET | `collections:read` |
| `collections` | POST + original Idempotency-Key | `collections:read`, `collections:write` |
| `collections/{id}/observe` | POST transaction identity only | `collections:read`, `collections:write` |
| `orders`, `orders/{id}` | GET | `orders:read` |
| `orders` | POST + original Idempotency-Key | `orders:read`, `orders:write` |
| `policy` | GET / POST | Read: `payouts:read`; change additionally `payouts:write`, `payouts:approve` |
| `payouts`, `payouts/{id}` | GET | `payouts:read` |
| `payouts` | POST + original Idempotency-Key | `payouts:read`, `payouts:write` |
| `payouts/{id}/signing-request` | GET | `payouts:read` |
| `payouts/{id}/sign`, `/signature`, `/dispatch` | POST | `payouts:read`, `payouts:write`, `payouts:approve` |
| `payouts/{id}/cancel`, `/reconcile`, `/signing-reconcile` | POST | `payouts:read`, `payouts:write` |
| `batches`, `batches/{id}` | GET | `payouts:read` |
| `batches` | POST + original Idempotency-Key | `payouts:read`, `payouts:write` |
| `batches/{id}/items/{index}/prepare` | POST | `payouts:read`, `payouts:write` |
| `treasury` | GET / POST | Read: `payouts:read`; register additionally `payouts:write`, `payouts:approve` |
| `treasury/{id}/sweep` | POST + original Idempotency-Key | `payouts:read`, `payouts:write`, `payouts:approve` |
| `records` | GET | `outcomes:read` |

`GET /v1/native-checkout/{token}` is a minimal public payer projection. It never returns tenant IDs, customer passkeys, provider credentials, signing requests or internal errors. Its token is an unguessable backend-issued capability, not a caller-selected organization.

## Financial boundaries

- Networks are **Solana Devnet and Base Sepolia only**. Native USDC uses the exact existing registered testnet mint/contract. USDT is not silently substituted with a test token.
- Inputs and outputs use canonical integer strings. USDC has six decimals; network fees retain lamports or wei. Frontend input conversion uses integer arithmetic and rejects rounding and exponents.
- A receiving address is permanently assigned to at most one order. It is never recycled after expiry or payment. This conservative V1 restriction requires more accepted addresses for subsequent invoices; scalable invoice addressing remains separate work.
- Transfers before receiving activation are rejected. Deposits predating the order, including ambiguous same-second timestamps, require review. Finalized observations never create customer ledger credit or assert merchant fulfillment.
- Solana registration uses an already-existing, undelegated, initialized USDC token account. Account creation and associated-account derivation are not invented. Its QR **shares the genuine checkout URL**, explicitly labeled; it is not a Solana Pay owner-address instruction. The token-account destination is labeled for clients that support it. Base QR encodes the genuine receiving address. Neither QR proves payment.
- Evidence is a **single-provider-reported finalized observation**, not independently certified chain finality. Transaction acknowledgment, submitted signature, complete obligation and business fulfillment remain distinct facts.
- Payout preparation rechecks exact source/destination/token identities, actual balances and fee ceilings. The existing suspension and subscription/grace checks run inside new admission and signing/dispatch. Monitoring and original evidence reads remain available. Tenant locking enforces policy versions, daily reservations, fee liabilities and original request replay. An immutable nonce reservation prevents competing Base originals; one unsettled Solana original per wallet prevents replacing an uncertain blockhash.
- Each request is bounded to 100 USDC; policies cannot exceed 1,000 USDC per UTC day or 24 hours. Frontend defaults are reviewed inputs, not authoritative entitlements. Batch membership is limited to 20 items; database and HTTP lists are bounded to 100 records.
- Only the customer credential stamps the frozen Turnkey request. Azums's platform key cannot sign the customer's transaction. Signatures are verified against the frozen native bytes before being retained encrypted; they never appear in list projections.
- Signing is fenced before forwarding the customer stamp. Dispatch is fenced **before** the provider call. A timeout, rejection or lost acknowledgment stays uncertain. Background work only reads the original transaction; it never re-signs or re-broadcasts it.
- Only a genuinely unsigned, undispatched original may expire or cancel and release its reservation. Once a signature may exist, elapsed time never grants retry permission. Failed finalized transaction classification is still an explicit gap, so these cases conservatively retain uncertainty.
- Submission additionally requires `AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED=true`. It defaults closed and is not activated by migrations or this change. Existing staged provider configuration and all live-money restrictions stay in force.
- Native usage events are unique observational completion records. They do not authorize an invoice, variable fee collection, gas sponsorship charge or activation of proposed tariffs. Standalone collection billing and full tariff/invoice reconciliation still require integration.

## Persistence, monitoring and deployment

Migrations **0042 through 0045** are registered in the existing platform migration registry. They add native evidence, scanning, order, transfer, policy, batch and treasury records. Historical fixture identities and financial records are not promoted, deleted or reset. Updates to original native financial identities and evidence are rejected by database triggers. Mutable worker scheduling lives in separate rows.

The existing native observer processes bounded receiving scans and original transfer reconciliation. Lease expiry fences scan checkpoints; original transaction lookups can safely repeat because they are read-only. Provider errors retain pending evidence and backoff. Polling currently processes one receiving account and at most two original lookups per cycle; this is not a measured production throughput or detection-lag guarantee.

The existing restricted staff Payments page reads genuine SaaS purchases, native transfer requests and native checkout orders with explicit currencies. Customer Outcomes/Recovery read native facts and unresolved original identities. No staff write, impersonation, policy grant or signing endpoint is added. The old unified activity projection still covers wallet enrollment and SaaS billing; native settlement has its own scoped views.

Deployment remains the existing separate TanStack Start renderer, Rust API and worker containers on Hostinger, with the same PostgreSQL database and Cloudflare/Caddy boundary. Production/public website deployment and existing email behavior are outside this staging change. Before staging activation: pass local gates, commit exact source, verify package hashes, take/inspect a database backup, preserve old migration checksums and original financial values, then inspect health internally and test hosted authentication and isolation. Hosted CI is a distinct acceptance claim.

## Remaining platform work

These items are **not finished by this implementation**:

1. Fresh, explicitly reviewed customer-controlled wallet creation/device approval, followed by genuine token-account and deposit acceptance. The consumed creation guard cannot be reopened.
2. Genuine customer signature, funded testnet payout, reconciliation, treasury and multi-item batch demonstrations before execution activation.
3. External financial webhook endpoint configuration, real end-to-end acceptance and customer-side deduplication. Signed infrastructure, isolated TLS, retry/replay and dead-letter checks are implemented separately; see [webhook delivery](native-webhook-delivery.md).
4. Certified native-USDC CCTP burn/attestation/mint orchestration. No USDT bridging or timeout reburn.
5. Genuine Solana fee-payer/Base paymaster sponsorship and separately approved fee budgets/provider terms.
6. Supported-network external screening and authorized compliance reviews. AnChain's configured mainnet intelligence is not Base/testnet clearance; testnet policy acknowledgment is explicitly unscreened testing.
7. Signed Verified Outcomes, business assertion attribution, active recovery and customer signing-activity read acceptance. Durable original-activity reconciliation is implemented without repeating signing; a provider permission failure retains uncertainty.
8. Standalone collection metering, complete invoice integration, Paystack renewal lifecycle acceptance and founder/provider-approved tariffs before production purchases.
9. Production certification, measured reliability targets, independent review and full disaster-recovery acceptance.

## Acceptance checklist

- [ ] First customer wallet proof accepted without reusable platform signing authority.
- [ ] Actual USDC deposit observed on each supported testnet, exactly once.
- [ ] Public checkout partial, exact, overpaid, late and expired behaviors demonstrated with real observations.
- [ ] Genuine customer passkey authorizes the exact frozen message; incompatible signatures are rejected.
- [ ] One dispatched original reconciles; lost acknowledgment cannot create another dispatch.
- [ ] Batch children and treasury sweeps complete independently without changing original obligations.
- [ ] Hosted customer/staff scopes, missing MFA, foreign tenant and environment isolation verified.
- [x] Rust, PostgreSQL concurrency, TypeScript, browser QR, builds, contract drift and secret-pattern gates pass.
- [x] Staging-only deployment preserves old financial records, migration checksums, production and provider activation flags.
- [ ] External webhook/CCTP/sponsorship/compliance/billing gaps above accepted separately before claiming full platform completion.

Local isolated tests are protocol evidence, not genuine provider acceptance. Final deployment/test evidence is recorded separately alongside the source commit.

## Hosted acceptance

Release `real_20261120T113531Z_09c8897a` runs backend commit `0b3cf3f158c65d879f945cac605dc59b345fe396` and frontend commit `09c8897a2a699423b96f06d295fda4746ae26e6f`, with identical backend build inputs. [Earlier native acceptance](../evidence/native-financial/2026-11-20/README.md) includes authenticated native reads, foreign-tenant/anonymous rejection, exact served OpenAPI, seven real Lovable page captures, all three disposable DB suites, backups and production preservation.

The webhook release and its isolated, migration and hosted checks are recorded separately in [webhook evidence](../evidence/native-webhooks/2026-11-20/README.md). External destinations remain unconfigured.

The hosted test uses the task-owned QA account and real empty native records. It performs no provider financial action. Native wallets and deposits remain zero; the one-off creation guard stays closed. This verifies the presentation and API wiring, not the outstanding provider acceptance described above. GitHub CI could not start and remains a separate gap.


## Webhooks and original signing recovery

Migration 0044 adds the transactional native-event outbox, encrypted endpoint secrets, fenced delivery leases, append-only attempt history and retained dead letters. Only operator-approved HTTPS destinations are eligible. External destinations remain unconfigured at the founder's request until an actual staging receiver exists. Isolated test receivers validate infrastructure without becoming staging financial destinations. See [delivery, signature verification and acceptance](native-webhook-delivery.md).

Migration 0045 retains an original Turnkey activity ID only when its provider organization, activity type and intent exactly match the persisted customer signing request. Observations cannot replace the original activity or request. Reconciliation reads that original activity only; completed signatures still undergo native cryptographic verification against the frozen transaction. Provider read permissions are not expanded; inability to read, missing activity IDs, rejection and uncertain results do not grant permission to re-sign, release reservations or transfer funds. List APIs expose status/ID, never signature material. Background reconciliation is bounded to one eligible original per cycle. The existing native observer heartbeat reports delivery/signing failures; it is not a separate throughput or uptime guarantee.
