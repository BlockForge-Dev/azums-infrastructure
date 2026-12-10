# Original wallet: local reconciliation repair

**PASS for the executed local repair only. Not activated.** The actual original case remains held: no live disposition, wallet creation, device prompt, signing, provider query, VPS use, deployment or push occurred in this phase. Full RSG-02 and production acceptance remain open.

The founder answered ?Yes, or I?m unsure? about the old Turnkey creation prompt. The earlier proposal requiring confirmation of no approval is withdrawn for this case. No such witness was created. The replacement [bounded-request/provider-state design](proposals/bounded-original-request-v2/README.md) makes no claim about past human approval. Support email is not a prerequisite; the email path has stopped and the alternative sender was not approved.

## What the implementation enforces

Migration 68 adds a case-specific append-only disposition, rather than resetting the unknown guard or inventing a provider rejection. The private Rust operator requires the pinned original dispatcher audit, current authenticated provider clock, complete activity coverage including parent inception, unchanged child inventory, empty original credential lookup, unchanged root authority and a fresh explicit review of the provider/dispatcher assumptions. Any matching original activity, changed effect, incomplete inventory, stale evidence or invalid clock keeps the case held.

An organization/original-row lock serializes competing reviews. The original `unknown` status, reservation count one, expiry, enrollment and events stay unchanged. A disposition review cannot be reused as continuation consent or exact-intent consent. The original browser markers and one-workspace allowance remain enforced. The status output now labels the reservation counter explicitly and does not assert that a status query proves historical non-submission.

The method is a reviewed inference within the exact audited dispatcher/provider-contract scope, not a Turnkey-issued non-submission certificate. It does not cover arbitrary out-of-band root-signed requests or a defective/incomplete provider inventory. See the [exact activation review and unresolved prerequisites](ORIGINAL-WALLET-ACTIVATION-REVIEW.md). No real review file, new scope or activation flag was issued or installed.

## Final source-bound results

Source fingerprint: `699fd20fd9d493662aa43841c9f3089e519d0cfb08501d0fbb2ccc3456a86d37`, **867 inputs**. Git base remains `1e011868d8198afb5e3aa5072ab49f6204822e16`; the fingerprint binds the uncommitted working source, not a new Git commit. No frontend source or public API contract changed relative to the earlier accepted continuation repair. Machine-readable results: [local manifest](original-wallet-local-manifest.json).

| Executed final stage | Result | Seconds |
| --- | --- | ---: |
| Offline workspace Rust tests | 289 passed; five dedicated-harness exclusions | 36.579 |
| Strict all-target Clippy | PASS | 325.912 |
| Normal API/worker feature and build boundary | PASS | 77.727 |
| Native route contracts | PASS | 0.228 |
| Private one-off device helper | 14 passed | 0.679 |
| Isolated financial/billing workflows and validators | PASS | 159.638 |
| Isolated PostgreSQL storage/concurrency | 63 named checks passed | 209.986 |

The final Rust run is `continuation-rust-277bbcf521`; the storage run is `continuation-storage-22075395b8`. All six Rust-runner stages verify the same source manifest before and after execution. Its financial QA run `1e5c48ead899` passed the dedicated Rust integration test in 140.71 seconds, with independent contract and signed-test-receipt validation in the complete 159.638-second stage. It exercised two synthetic customer workspaces, generated credentials, TEST_USDT journals, checkout/late payments, transfers, sponsorship, treasury, recovery, screening rejections and billing. It is not official Tether USDT or genuine provider acceptance. The ordinary receipt verifier rejects the test asset unless the isolated-test option is explicitly selected.

The five default-suite exclusions are dedicated controller, observer/database, commercial/database, staff/database and HTTPS webhook harnesses. The commercial/financial test was executed separately here; the other four were not rerun by this narrowly scoped operator repair. Their earlier evidence remains historical. This is not full-platform RSG-01 recertification or a fresh-machine/cross-platform rebuild.

The storage harness uses a disposable, network-disabled PostgreSQL container limited to one CPU, 1 GiB memory and 2 GiB data tmpfs, with a 900-second harness deadline. Checks include competing disposition UUIDs, changed/expired consent, missing or stale evidence, invalid clock dates/skew, matched effects, separate continuation consent, immutable disposition history and unchanged original guard/enrollment. One review wins; no wallet or provider dispatch is created. Timings include setup/migrations and are not financial throughput, production latency or recovery objectives.

## Failures preserved

After all application gates passed, the first evidence sealer failed because its nested `failed-runs` output directory had not been created. The original sealer and unsealed partial directory are retained and labelled incomplete. Packaging was corrected without changing application/test source; the verified source archive is reused and a separate `-final` packet is sealed. No prior indexed packet is overwritten.

The first database run `continuation-storage-f55aa100ba` failed after 12.12 seconds, before any named check or migration 68. Its original command stderr was not retained, so a bootstrap race is a suspected cause, not a proven diagnosis. The harness now waits for PostgreSQL's final PID 1 server and retains command failures privately. Two later runs passed all 63 checks: `4f5359eb51` in 185.342 seconds and the final `22075395b8` in 209.986 seconds.

The cold Rust run `continuation-rust-b75a2b6f4f` hit the 1,200-second stage limit after compilation reached test execution. It remains FAIL with its original log and unchanged-source evidence. The successful full repeat used the completed compiler cache; test coverage and deadlines were not weakened. The 36.579-second successful Rust stage is a warm-cache regression duration, not a cold-build or capacity benchmark.

The static dispatcher audit parsed the retained prepared/typed programs without executing either, confirmed 1,733-node syntax/input equivalence with the historical helper, and rejected two modified timestamp/destination controls. Its pinned proof hash is `319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf`. It proves the reviewed code/input relationship, not whether the owner approved a past prompt.

## Separate verdicts

| Scope | Verdict |
| --- | --- |
| Executed local repair functionality | PASS for the named checks |
| Financial correctness regression | PASS in isolated provider simulation |
| Local continuation/disposition concurrency safety | PASS for the 63 named storage checks and helper bounds |
| Locally measured scalability of this revision | NOT RERUN; no new capacity conclusion |
| Long-run stability of this revision | NOT RERUN; old RSG-01 measurements remain historical |
| Scoped local repair gate | PASS; not full RSG-01/RSG-02 recertification |
| Real original-case disposition and customer ownership | NOT EXECUTED; original case remains HELD |
| Hosted/production readiness | BLOCKED; no deployment or new release image |

## Before real use

Review the exact inference/trust policy, resolve and test ordinary-service versus operator/migrator database authority and the SQLx startup CREATE dependency, then separately review any staging release/live database changes. The last observed staging application role is superuser; PUBLIC revocation and immutable triggers do not protect against it. No current grant was changed or rechecked here.

Only when those prerequisites and explicit external-action approvals are satisfied can a freshly budgeted provider snapshot support a live append-only disposition. The old six-query readback is historical, lacks the clock header needed here and cannot be reused as fresh evidence. A new unfunded wallet still needs separate owner continuation and exact-intent consent, customer passkey, native provider device approval, one-shot dispatch and genuine ownership readback. No reusable creation policy, signing, export, recovery, broadcasting, funding or money movement is granted by this repair.

Reproduce with the retained private regression inputs on this local Windows/MSVC/Docker environment:

```powershell
python tools/check_wallet_continuation_storage.py .local/rsg02/20261121T222247Z-5e023960
python tools/check_wallet_continuation_rust.py .local/rsg02/20261121T222247Z-5e023960
```

A new hash-sealed read-only packet preserves the prior ten packets unchanged, the final source manifest/archive, successful results, original failed run and changed source. Known literal provider/mail-secret scanning does not constitute an independent security audit. Genuine provider financial workflows, funded testnets, hosted reliability and all broader RSG-02 commercial/production prerequisites remain separate.
