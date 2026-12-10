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

## Final local closure interpretation (source 56d13ddd2f251780)

The former bounded 1/2/4 gap is extended to 8/16/32. The shared financial pool remains 16; observed total connections include other harness pools. At 16 workflows, 144 canonical operations completed in 75.717 seconds (about 1.90 op/s). At 32, 292 completed in 174.002 seconds (1.678 op/s), including four crash-recovery completions, with 12 peak sampled lock waiters and 22 observed database connections. More concurrency did not produce linear throughput. These windows include the mandatory checkout-expiry wait and simulated provider work; they are not sustainable financial TPS or chain capacity.

The API and financial harness share the unchanged 32-request nonqueued ingress guard. Native work/recovery limits, tenant bounds, signing, finality, budgets and financial uniqueness are unchanged. No Kafka/Redis/replacement database, replacement auth or parallel financial backend was introduced.

### Crash and timeout coverage boundaries

Five OS crash boundaries were repeated within the 32-cohort controller. Only `before_signing_fence` recorded active peer overlap (88 peer handler completions); the later four recorded zero. They must not all be described as under-load crash proofs. Gateway-timeout/lost-acknowledgement responses were exercised by the funded workflows. True delayed creation/signing transport deadlines are separately covered by the isolated financial fault gate. This is selected-case evidence, not every timeout/crash combination at every concurrency. One original fenced dispatch remains explicitly uncertain, is retained, and cannot be replaced by a new dispatch.

### Measured read regressions

| Profile | Previous read/s | Current read/s | Previous p95 ms | Current p95 ms |
| --- | ---: | ---: | ---: | ---: |
| A_startup | 30.507 | 15.368 | 567.921 | 1270.354 |
| B_growth | 24.994 | 12.965 | 1312.039 | 1927.418 |
| C_stress_100 | 26.607 | 22.296 | 1263.407 | 1618.071 |
| C_stress_500 | 40.184 | 16.715 | 890.514 | 2481.895 |

These are real observed regressions and remain flagged in the packet. The same CPU, RAM, Docker allocation and database limits are verified, but a single shared-host run does not establish causation or variance. Accepted endpoint subsets can differ in overloaded profiles; A_startup accepted all 100 requests in both runs, so its regression is still a meaningful signal. Its API CPU work was approximately unchanged (2.250 old vs 2.203 current CPU seconds), while elapsed time increased (3.278 vs 6.507 seconds). Additional wait/scheduling or I/O is an inference; the specific cause is not proven. No safety control was loosened to improve the numbers. No production latency/throughput SLO is accepted by this packet.

Additional host observations: `.local\rsg01\final-557f3ef64005\read-regression-context.json`, SHA-256 `5a624f635195a40fae11a0f9bedd5437ef097c49cbbed6d999e74677c8948498`. They are later contextual samples, not measurements of the earlier baseline.

### Operation-level comparison

Compared 81 matching operation groups from the 1/2/4 profiles; 45 have p95 over 25% above the old single-run value. Sample counts are small and remain explicit. Largest absolute increases follow; the full data is retained privately at `.local\rsg01\final-557f3ef64005\operation-regression-comparison.json` with SHA-256 `1e7c0a93f3fd0b373ddc7c6683bac5725d7aa0eea445f00ff90db09aacb17dd4` and can be recomputed by joining the archived financial-writes.json files on profile and operation. These supplemental route signals are distinct from the aggregate flag count in performance-comparison.json.

```json
[
  {
    "profile": "A_funded",
    "operation": "wallet POST wallet-enrollments/{id}/credential",
    "previous_calls": 3,
    "current_calls": 3,
    "previous_p95_us": 460517,
    "current_p95_us": 1216382,
    "ratio": 2.641340059107481,
    "flagged_over_25_percent": true
  },
  {
    "profile": "A_funded",
    "operation": "financial POST payouts/{id}/dispatch",
    "previous_calls": 9,
    "current_calls": 9,
    "previous_p95_us": 327479,
    "current_p95_us": 932980,
    "ratio": 2.848976575597214,
    "flagged_over_25_percent": true
  },
  {
    "profile": "A_funded",
    "operation": "financial POST payouts",
    "previous_calls": 11,
    "current_calls": 11,
    "previous_p95_us": 481192,
    "current_p95_us": 979512,
    "ratio": 2.035594939234235,
    "flagged_over_25_percent": true
  },
  {
    "profile": "C_funded",
    "operation": "wallet POST wallet-enrollments/{id}/credential",
    "previous_calls": 12,
    "current_calls": 12,
    "previous_p95_us": 415367,
    "current_p95_us": 836094,
    "ratio": 2.0129042509395307,
    "flagged_over_25_percent": true
  },
  {
    "profile": "B_funded",
    "operation": "financial POST payouts/{id}/sign",
    "previous_calls": 18,
    "current_calls": 18,
    "previous_p95_us": 434292,
    "current_p95_us": 849830,
    "ratio": 1.9568170723844787,
    "flagged_over_25_percent": true
  },
  {
    "profile": "B_funded",
    "operation": "financial POST payouts",
    "previous_calls": 22,
    "current_calls": 22,
    "previous_p95_us": 440746,
    "current_p95_us": 803546,
    "ratio": 1.8231498414052538,
    "flagged_over_25_percent": true
  },
  {
    "profile": "B_funded",
    "operation": "wallet POST wallets/{id}/ownership",
    "previous_calls": 4,
    "current_calls": 4,
    "previous_p95_us": 250202,
    "current_p95_us": 563310,
    "ratio": 2.251420851951623,
    "flagged_over_25_percent": true
  },
  {
    "profile": "C_funded",
    "operation": "financial POST collections/{id}/observe",
    "previous_calls": 12,
    "current_calls": 12,
    "previous_p95_us": 547406,
    "current_p95_us": 827712,
    "ratio": 1.5120623449505486,
    "flagged_over_25_percent": true
  },
  {
    "profile": "A_funded",
    "operation": "financial POST collections/{id}/observe",
    "previous_calls": 3,
    "current_calls": 3,
    "previous_p95_us": 346390,
    "current_p95_us": 623146,
    "ratio": 1.7989722567048703,
    "flagged_over_25_percent": true
  },
  {
    "profile": "C_funded",
    "operation": "wallet POST wallets/{id}/ownership-request",
    "previous_calls": 8,
    "current_calls": 8,
    "previous_p95_us": 164306,
    "current_p95_us": 430684,
    "ratio": 2.6212311175489633,
    "flagged_over_25_percent": true
  },
  {
    "profile": "A_funded",
    "operation": "financial POST payouts/{id}/reconcile",
    "previous_calls": 14,
    "current_calls": 14,
    "previous_p95_us": 179843,
    "current_p95_us": 446208,
    "ratio": 2.4810974016225265,
    "flagged_over_25_percent": true
  },
  {
    "profile": "B_funded",
    "operation": "financial POST batches/{id}/items/0/prepare",
    "previous_calls": 2,
    "current_calls": 2,
    "previous_p95_us": 287603,
    "current_p95_us": 545225,
    "ratio": 1.8957556075562494,
    "flagged_over_25_percent": true
  }
]
```

### Timing and stability scope

Independent raw node streams used 1/2/4 actual OS worker processes, 43 Solana and 47 Base events, durable checkpoints and unique verified deposits. Read due-times were accelerated in that fixture; the observed processing rate is not the real one-minute polling schedule or external RPC capacity. Production lease/finality/signing/budget rules were unchanged. The 60-minute soak samples normal API reads and synthetic history growth, not an hour of funded execution, active provider indexing, frontend SSR or indefinite leak freedom. Existing indexer-observation age in that soak is not active detection latency; the separate stream gate records simulated-finality-to-canonical-observation delay. External acceptance and hosted operations remain mandatory prerequisites.

### Interpretation of the 16 versus 32 cohort rates

The 32-workflow cohort includes five sequential crash/recovery probes; the 16-workflow cohort does not. Its completion window and numerator therefore include extra fault work. The lower measured rate at 32 is not a pure concurrency regression and does not establish 16 as an optimal production setting. Lock contention is directly observed, but its contribution is not isolated by this experiment. Like-for-like regression criteria use the legacy 1/2/4 cohorts and the explicitly qualified HTTP profiles.
