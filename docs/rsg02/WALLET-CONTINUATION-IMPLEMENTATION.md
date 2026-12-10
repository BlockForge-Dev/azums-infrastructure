# Local wallet continuation implementation

Revision note: the accepted 67-migration repair and its fingerprint below are historical. Current work adds migration 68 and the proposed [bounded original-request path](proposals/bounded-original-request-v2/README.md). Its scoped local gate passed on source `699fd20fd9d493662aa43841c9f3089e519d0cfb08501d0fbb2ccc3456a86d37`: 289 default Rust tests, strict Clippy, 63 database checks, 14 helper cases and isolated financial regression. Activation remains disabled and the owner has not supplied a past non-approval witness. [Current results, unresolved real-case hold and scope](ORIGINAL-WALLET-LOCAL-CLOSURE.md). No historical packet is overwritten or relabelled as the new source.

The founder approved [local development only](WALLET-CONTINUATION-LOCAL-APPROVAL.md). Earlier backup/clone/provider evidence remains bound to the accepted RSG-01 source and is sealed at `evidence/reliability/RSG-02/2026-11-22/backup-clone-provider-d388b39c2bb7` (index SHA-256 `751c2b2689c966041069381974ce73eb04d602ebef75c838fc51e394b653f615`). This repair changes working application source after that packet. Do not label the modified source as the unchanged RSG-01 revision or deploy the earlier image as though it includes this repair.

**PASS for the executed local continuation repair only.** Final source fingerprint: `84134c397c811ff55ec634c9628db0b70f0d5963868030e4fc10d857e757d54c`, 862 source inputs, Git base `1e011868d8198afb5e3aa5072ab49f6204822e16`. [Machine-readable manifest](wallet-continuation-manifest.json). No provider request, real wallet, device prompt, live database change, deployment or push occurred during this repair. Full RSG-02 remains IN PROGRESS.

## Preserved authority boundary

No public privileged endpoint or provider submit/signing method is added. Old guard, enrollment, event, request, expiry and reservation records remain untouched. A continuation is a separate, owner/tenant/parent-bound authorization and new candidate. Ordinary services have no new provider policy/credential; private operator reconciliation is disabled unless separately activated. No such activation file/flag has been installed on staging.

Migration 67 adds immutable continuation and exact-intent approval records. The old forever-unique attempt index is replaced by serialized admission plus a one-active-attempt index and one accepted resolution per workspace. An unapproved second attempt still fails. This first scoped implementation permits only one continuation for the exact founder workspace; it is not unrestricted or general-purpose provisioning.

## Accepted no-effect evidence

1. An expired original that never consumed its dispatch reservation, with a complete matching provider inventory, no credential binding and an unchanged child set.
2. A consumed original with exactly one authenticated **REJECTED** creation activity for the exact old intent, parent and original time window, no result, no credential binding and an unchanged complete child set. A direct activity readback must agree with the inventory.

An absent activity alone, FAILED/PENDING/CONSENSUS_NEEDED result, expired approval, clock timeout, incomplete/full inventory page, duplicate/matching additional activity or unexplained child change blocks continuation. Inventory reads are bounded to fewer than 100 activities and fewer than 100 children; a full page is rejected rather than claimed complete. Larger-account pagination acceptance is not asserted by this first-customer workflow.

**The currently retained unknown guard has a consumed reservation and historical evidence of no matching activity. That combination alone remains ineligible under this repair.** No old case is reclassified as no-effect merely to make a test pass. Genuine reconciliation and any later creation still require their own review, provider budget and native customer/device confirmation.

The separately approved [22 November original-wallet readback](WALLET-ORIGINAL-READBACK-RESULTS.md) now adds six fresh authenticated provider queries: no matching activity, unchanged child inventory and no original-credential binding. It corroborates the retained non-submission history, but does not create a new proof kind or alter the accepted two-case gate. No live database closure or continuation was authorized by those reads.

## Sequence

```mermaid
flowchart TD
    A[Retain closed original attempt] --> B[Authenticated complete reconciliation]
    B --> C{Conclusive no effect?}
    C -->|No| D[Hold original; no new dispatch]
    C -->|Yes| E[Fresh founder continuation approval]
    E --> F[New scoped customer enrollment]
    F --> G[Customer passkey and frozen intent]
    G --> H[Fresh exact intent approval and revalidation]
    H --> I[Atomic guard and approval commit]
    I --> J[Reserve once]
    J --> K[Founder provider device approval]
    K --> L[Read original provider result]
    L --> M[Customer ownership proof]
```

No real operation in this sequence is authorized by the local implementation approval. A new customer reference/idempotency key is required for a new enrollment; the old active reference remains retained and cannot silently be recycled. This retains the original customer's history while keeping the same founder user, tenant and provider parent.

The exact-intent approval and guard commit are atomic. The reservation remains one-shot, expiry cannot exceed any approval/customer-registration deadline, and an uncertain result cannot reopen. Backend permissions, customer possession, root-only native device consent and provider readback remain distinct requirements.

## Database authority prerequisite

The two new operator tables revoke PUBLIC privileges and have immutable-history triggers. They do not protect against their owner or a superuser. The observed staging application connections currently use a superuser role; this local repair does not correct that hosted configuration. Before activation, separate the operator/migrator identity from the ordinary service identity and verify that the service cannot insert/update/delete/truncate either continuation table. Do not apply the broad `GRANT ... ON ALL TABLES` in the earlier 66-migration lab role probe to this new schema. Its startup CREATE dependency remains unresolved, and that lab file is not a staging grant script. No service credential or live privilege has changed here.

Local CLI activation is off by default. A continuation's fresh exact-intent approval is checked before provider reads; malformed/missing/expired approval cannot trigger reconciliation as a side effect. No future use is authorized by a successful local regression. Source-controlled code and a private approval-file hash are audit inputs, not proof of current provider authority or an independent customer device signature.

## Verification status

The initial database run `continuation-storage-35a4a942b3` passed 32 named checks. The strengthened run `continuation-storage-8bb3178d3f` passed **38** checks in 334.315 seconds. It races distinct continuation/candidate UUIDs and scope hashes, distinct enrollment UUIDs/idempotency keys/credentials, and approved versus unapproved arming candidates. It also tests one-shot concurrent dispatch, absence/uncertainty rejection, contradictory evidence, unchanged original history, default operator-table privilege denial and the actual Rust status SQL's browser-handoff fields. These are synthetic PostgreSQL checks in a disposable network-disabled container limited to one CPU, 1 GiB memory and 2 GiB data tmpfs. Elapsed time includes migrations and Docker operations, not financial throughput or a production recovery objective.

The browser helper now requires the continuation's exact registration/intent/evidence/founder-approval bindings. It retains all historical browser markers and consumes a separate single workspace-continuation allowance. Device cancellation and a lost reply cannot retry. Twelve isolated helper cases passed before the final source-bound run; they use a simulated device and response, not a real passkey or Turnkey session.

Run `continuation-rust-a1da91b874` passed 284 default Rust cases, strict all-target Clippy, the normal service feature boundary, route contracts and all 12 helper cases. Its final financial harness failed after a long local environment/tool interruption: the manual scope at `manual_wallets.rs:151` had expired, so loading it correctly failed. The test reported 4,697.23 seconds and the stage 4,810.941 seconds. A configured 1,200-second subprocess timeout did not prevent wall-time overshoot during that interruption; no hard wall-clock deadline or performance conclusion is claimed from this run. The expired scope was not extended or overwritten. The fresh isolated run `continuation-rust-5a73d4654f` subsequently passed all six stages with application and test source unchanged. Its new QA database is `f5ab36b5749e`; its financial test finished in 156.50 seconds and the complete financial stage in 236.515 seconds, including setup and independent validation. These timings are not throughput or production capacity measurements.

The default suite intentionally excludes five dedicated-harness tests: process-controller child action, observer PostgreSQL, commercial PostgreSQL, staff PostgreSQL and HTTPS webhook receiver. The commercial/financial test is executed separately by this runner. The other four special harnesses are not rerun by this narrowly scoped repair; their earlier packets remain historical evidence, not new-source capacity/soak or hosted certification.

The first Rust pass `continuation-rust-d820ab2b05` stopped at an old internal test caller after the `consumed` signature change. That caller was corrected; the failed run is retained. Run `continuation-rust-84cd3c793f` then reached its 1,200-second compilation deadline near the end of workspace linking, with source unchanged and no compiler diagnostic. The next run `continuation-rust-379e2fe29c` stopped during its 30-second compiler-environment bootstrap before tests started. Both failures are retained. Only that setup allowance was increased to 120 seconds, with an explicit safe bootstrap-failure record; the Rust-stage deadline and financial test coverage are unchanged. The final successful run uses the completed compiler cache; it is not a cold-build timing or reproducible-performance comparison.

| Final executed stage | Result | Elapsed seconds |
| --- | --- | ---: |
| Default offline workspace Rust suite | 284 passed, 0 failed, 5 dedicated-harness exclusions | 47.452 |
| All-target Clippy with `-D warnings` | PASS | 3.889 |
| Normal API/worker feature boundary and build check | PASS; local provider transport excluded | 7.450 |
| Native route contract | PASS | 0.643 |
| Private device-helper isolated tests | 12 passed | 1.185 |
| Dedicated financial/billing harness and independent validators | PASS; one Rust integration test plus contract/receipt validation | 236.515 |

The financial simulation creates two isolated QA customer workspaces and exercises the existing TEST_USDT workflows, six screening rejections, financial journaling, canonical billing and exact receipt verification. TEST_USDT is not official Tether USDT. The ordinary receipt verifier rejects that test asset unless the explicit isolated-test option is supplied. These results do not establish genuine provider operations or production screening coverage.

| Separate verdict | Status |
| --- | --- |
| Executed local continuation functionality | PASS for the named checks |
| Financial regression | PASS in isolated provider simulation |
| Continuation concurrency safety | PASS for the 38 named storage checks; no provider-enforced global dispatch counter claimed |
| Scalability and long-run stability of this new revision | NOT RERUN; previous RSG-01 measurements remain historical |
| Local continuation repair gate | PASS; not full-platform RSG-01 recertification |
| Genuine customer-controlled wallet/provider acceptance | NOT EXECUTED; retained unknown guard still blocks a continuation based on absence alone |
| Hosted and production readiness | BLOCKED; no deployment or new release-image rebuild |

Reproduction on this Windows/MSVC and Docker environment:

```powershell
python tools/check_wallet_continuation_storage.py .local/rsg02/20261121T222247Z-5e023960
python tools/check_wallet_continuation_rust.py .local/rsg02/20261121T222247Z-5e023960
```

Both runners create fresh private result directories; they never overwrite earlier runs. The Rust runner imports only the compiler environment, uses locked/offline Cargo and removes provider environment configuration before testing. Its financial stage generates new isolated QA state. Existing private retained regression vectors are still needed by some previous tests; the final evidence does not claim a fresh-machine or cross-platform rebuild of the new source. No new Linux OCI images have been built.

Actual customer-controlled wallet creation/ownership, funded signing, real testnet financial workflows, hosted rollout and all production gates remain unaccepted. No approval, provider activity or financial result is fabricated by these local tests.
