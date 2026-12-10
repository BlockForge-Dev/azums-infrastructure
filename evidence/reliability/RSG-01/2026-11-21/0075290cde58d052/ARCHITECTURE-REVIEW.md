# RSG-01 architecture review

This is a review of the existing repository and its local execution boundaries. The baseline capture retains the working-tree inventory, commit, source hashes, archive verification, component difference, tool versions and hardware. Source-bound execution results are linked from the executive report.

| Component | Responsibility and review boundary |
| --- | --- |
| `apps/api` | Axum ingress, liveness/readiness, request correlation, body bounds, environment routing and the identity router. Normal financial paths must actually be registered here through `azums_identity::router`; invoking a handler in a test is insufficient. |
| `crates/identity` | Existing IAM/password/MFA, customer/staff session audiences, scopes, tenant isolation, native financial orchestration, billing, support and customer/admin record projections. The explicitly approved restriction lifecycle has a separate staff grant and recent MFA, with no signing or funds authority. |
| `crates/identity/native_financial` | Canonical native receiving/orders, payouts/batches, policy/budgets, treasury proposals, sponsored Solana/Base operations, CCTP source/attestation/destination journals, compliance holds, signed outcomes, usage/invoices, recovery records and native webhooks. |
| `azums-api payment-worker` | Existing verified commercial payment/subscription/renewal reconciliation and service heartbeat. Production provider collections remain governed by existing configuration/approval gates. |
| `azums-api native-observer` | Wallet control/balance reads, receiving scans and pending lookups, original transfer/fee reconciliation, unsigned sweep proposals, original signing observations, native webhook delivery and CCTP attestation work. Workers retain database identities and fenced claims. |
| `azums-api mail-worker` | Durable encrypted email outbox delivery. The checks use isolated local SMTP; no Zoho delivery is exercised by this gate. |
| `apps/worker` | Original diagnostic/fixture job worker, with persisted leases and a fault-injection scenario. It must not be confused with the native financial observer. |
| `apps/indexer`, `apps/signer-fixture`, `apps/simulator`, `apps/lab` | Original local fixture/protocol/diagnostic infrastructure. Their presence does not authorize native provider execution or mainnet behavior. |
| `crates/providers` | Existing Alchemy, Turnkey/passkey, network identity, balances, original transaction/receipt codecs, CCTP, fee/paymaster, signed company evidence and webhook transport. Test transport requires `local-lab`; normal API/worker feature graphs exclude it. |
| `crates/solana`, `crates/base`, `crates/signer`, `crates/registry`, `crates/domain`, `crates/fixtures` | Original protocol, registry, validation and fixture domain modules. Native and fixture namespaces/state labels remain separate. |
| `crates/platform` | SQLx PostgreSQL/core, embedded migrations, finite per-process pools, runtime/environment boundaries, browser trusted ingress and telemetry/correlation support. |
| `migrations` | Durable original identities, finite attempts, tenant foreign keys, financial reservations, leases/cursors, immutable evidence/audit, transactional outbox, canonical usage and commercial receipts/invoices. Historical migration checksums are preserved. |
| `apps/web` | Existing Lovable React/TypeScript design and typed backend clients in `src/api`. Server-authoritative money, permissions, status and billing remain authoritative. RSG adds degradation/precision tests and no replacement UI. |
| `sdk/typescript` | Existing typed developer SDK, original request identities and raw-body webhook verification. The local HTTPS receiver exercises the existing receiver verification protocol. |

## Findings and accepted changes

RSG-D01: `orders::assess_destination` opened a transaction and organization row lock, then called `view`, which independently acquired more pool connections. The one-connection regression failed before the fix. The assessment now uses `view_on` with its existing transaction connection. The corrected focused run completed with one connection; final regression re-exercises it. Financial classification, event identity and usage rules are unchanged.

RSG-D02: native new-work and read/recovery calls shared a persistent 120/minute bucket. The initial load run exhausted that bucket and could obtain no successful follow-on reads. Recovery now has its own bucket and bounded concurrency lane. A fresh-tenant regression exhausts ordinary new-work admission and verifies authorized records remain readable without resetting quota or bypassing security. A per-tenant concurrency bound prevents one authenticated tenant from occupying all native handler capacity; a process-wide bound limits admitted HTTP handler work. These single-process limits do not assert global cluster fairness or worker backlog capacity.

RSG-D03: the published OpenAPI described handlers missing from the actual Axum router: 31 methods across 28 native paths. The normal HTTP compliance probe returned 404 while in-process tests passed. Existing handlers are now registered, preserving their original authentication, signing, budget and state-machine checks. The route-contract gate checks all 74 native methods across 63 paths, and the normal-service HTTP probe tests their authorization boundary. No privileged administrative endpoint was invented.

RSG-D04: a normal HTTP stress run at concurrency 100 recorded one client-side failure under the original 128-handler limit. The original harness did not retain that failure's precise network exception, so its cause is not asserted as a proven socket timeout. Reducing admission to 32 handlers for the eight-connection pool passed the focused 10/50/100/500 profiles, bounded soak and process recovery without relaxing the zero-unexpected-error checks. Rejected overload and successful throughput remain separate; the final source gate reproduced all four profiles, the soak and restarts with zero unexpected client errors.

## Changes deliberately not justified by this evidence

There is no measured reason here to introduce Kafka, Redis, a new backend/database/authentication provider or service decomposition. Existing transactional PostgreSQL journals and outbox remain the source of truth. A broker would not resolve an uncertain external signing/transfer result.

The current evidence does not justify an RPC failover promise, autonomous customer signing, higher batch limits, unlimited worker parallelism, production tariff activation or deleting required financial history. Large fan-out fairness, sustained per-module financial writes and independently surviving provider processes at every crash boundary require additional work identified in the gap register.

The normal service has eight database connections per process with a two-second acquisition deadline. Aggregate connections must be budgeted across API, payment, mail and observer processes before a hosted pilot. The HTTP capacity probe records its precise CPU/database limits and host resources; a fast rejection is not a completed financial operation or external chain throughput.
