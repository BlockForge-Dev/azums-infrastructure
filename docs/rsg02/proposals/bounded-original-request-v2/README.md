# Original wallet reconciliation without a past non-approval assertion

Status: locally implemented and verified; **not activated**. The [source-bound closure report](../../ORIGINAL-WALLET-LOCAL-CLOSURE.md) records 289 default Rust passes, strict Clippy, 63 storage checks, 14 helper cases and the isolated financial regression. No provider call, live database change, deployment, creation or device prompt is authorized by this document. The original case remains held. The founder's answer “Yes, or I’m unsure” is not interpreted as confirmation that no approval occurred. The preceding human-witness proposal is inapplicable.

## What changes

The reservation counter cannot distinguish a request accepted by Turnkey from a reservation that never reached submission. The existing two proof routes remain available: an expired, unreserved attempt, or an exact provider REJECTED activity without a result. A third, narrowly scoped route combines a reviewed original request-time bound with a complete current provider inventory. It does not manufacture a rejection or reset the old counter.

This route is limited to case `f1577464-b68b-43c1-abc2-da162d1b7f17`, tenant `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`, owner `163af4f1-ed18-4aad-ba8f-a791e2464c2e`, parent `60d45888-5f74-48f4-bfcf-104c6ff09050` and original intent SHA-256 `72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7`. It cannot be used as a general retry permission.

## Evidence required together

1. **Pinned historical request bound.** The retained prepared and typed helper programs have identical parsed syntax and frozen inputs after ignoring redundant parentheses. The complete code trees contain 1,733 nodes, and two deliberately changed timestamp/destination controls are detected. The helper body matches the historical source. The audit runs no helper code, credential prompt or HTTP request. Its raw proof SHA-256 is `319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf`; the compiler fixture, Rust and SQL all pin this digest. The original request timestamp cannot exceed `1795157922213` milliseconds, the immutable 20 November 06:58:42.213 UTC expiry.
2. **The original request can no longer be newly accepted.** Both the local/database clock and the Date header of a freshly authenticated fixed-host Turnkey response must be beyond that bound by more than 65 minutes. Clock disagreement greater than five minutes blocks the path. The Date header must parse and round-trip exactly. This uses Turnkey's documented one-hour past submission limit with a five-minute margin. It does not assert that accepted activities expire. [Turnkey activity and request lifecycles](https://docs.turnkey.com/api-reference/activities/overview).
3. **No original accepted activity is present.** An unfiltered, all-status/all-type activity request uses limit 100 and rejects a full page, malformed identities, duplicates or foreign-parent activities. The inventory must contain the completed parent inception activity predating the original attempt. Any activity referencing either historical case name blocks this route, including pending, failed, rejected and completed results. Unsupported creation shapes also block it. An exact rejection instead follows the existing rejection/readback route. [Turnkey list-activities contract](https://docs.turnkey.com/api-reference/queries/list-activities).
4. **No child effect or changed authority.** The complete child inventory must equal the immutable original one-child snapshot. Original customer-credential lookup must be empty. The original founder root/quorum remains unchanged, the platform reader is not that root, and no delegated allow policy is present. A historical operator-controlled child cannot substitute for a customer-controlled wallet.
5. **A fresh decision on this exact proof.** A private owner decision acknowledges the provider-completeness and reviewed-dispatcher assumptions, binds all fixed identities, intent and audit hashes, and lasts at most 15 minutes. It says nothing about whether an old prompt was approved. The operator command reads current provider state and persists the disposition only when all predicates still pass. Incomplete, stale, inconsistent or unavailable observations leave the case held.
6. **Serialized, immutable storage.** Migration 68 locks the organization and original guard, verifies current owner/MFA status, fresh evidence (at most 60 seconds), original bindings, no accepted wallet/resolution and no intervening attempt. It inserts an append-only `bounded_original_request_not_accepted` disposition. The old guard, `unknown` state, reservation count one, expiry, enrollment and events remain unchanged.

The earlier six-query readback is historical corroboration only. It did not capture the HTTP Date needed by this path and is too old for activation. No new genuine snapshot has been obtained for this design. The previously approved read budget is consumed.

## Trust boundary and limitations

This is a reviewed inference from the documented API contract, complete authenticated inventory and the exact original dispatcher. It is not a Turnkey-issued non-submission certificate. Parent inception is an additional completeness check, not proof against an undocumented provider retention/filtering defect. Any provider behavior inconsistent with the documented contract must keep the case unresolved.

The timestamp bound covers requests produced by the reviewed Azums dispatcher. It does not cover arbitrary out-of-band requests independently signed by the parent root, modified browser code, a compromised provider or forged operator evidence. The founder must review and accept this scope before live activation. No user recollection is replaced with a fabricated negative assertion.

The append-only SQL controls do not protect against their owner or a superuser. The last observed staging app connections use a superuser. Before live activation, separate ordinary service credentials from operator/migrator authority and verify denial of insert/update/delete/truncate on all operator-review tables. The earlier lab-wide table grant must not be applied. The existing SQLx startup CREATE dependency remains an unresolved prerequisite; this patch does not change live grants or claim to solve it.

## Consent and execution stay separate

The disposition is not wallet-creation consent. A continuation requires a new attributed owner decision, a new guarded candidate and customer enrollment, an exact customer registration/intent approval, one durable reservation and native customer/founder device confirmation. The disposition approval digest cannot be reused as either continuation or exact-intent consent. The original helper markers and one-workspace allowance remain enforced. Lost replies never permit an automatic second dispatch.

Private CLI: `provider-oneoff review-original <private-review-file>`. It requires the existing staging continuation flag plus `AZUMS_ORIGINAL_CASE_REVIEW_ENABLED=true` and `AZUMS_ORIGINAL_DISPATCHER_AUDIT_FILE`. These are off/uninstalled for the real case. The command has no submit, signing, export, recovery, broadcast or funding operation. Its bounded observation uses at most eight provider queries within a 20-second deadline. A later provider-read budget and any staging deployment/database change each require their own explicit approval under RSG-02.

No reusable creation policy is added. Support email is optional and the email path has stopped. This design does not establish customer ownership, funded execution, hosted acceptance or production readiness.

## Reproduction and acceptance

Run the static audit without executing the retained programs:

```powershell
node docs/rsg02/proposals/non-submission-closure-v1/audit_dispatcher.mjs
```

It needs the retained private prepared/typed inputs and the public historical helper in that directory. The public audit contains hashes and case metadata, not a customer credential or authenticator secret.

```powershell
python tools/check_wallet_continuation_storage.py .local/rsg02/20261121T222247Z-5e023960
python tools/check_wallet_continuation_rust.py .local/rsg02/20261121T222247Z-5e023960
```

The storage harness uses a network-disabled disposable PostgreSQL container and synthetic identities/financial records. It tests competing dispositions, old-state retention, separate consent, fresh clock/coverage enforcement and immutable history. The Rust runner additionally checks existing financial/billing simulations, normal build features, route contracts and the one-off browser helper. Synthetic provider responses are explicitly local tests and never substitute for genuine provider acceptance.

Final source-bound results and retained failures are recorded in [the closure report](../../ORIGINAL-WALLET-LOCAL-CLOSURE.md). A successful local result permits review of this policy; it does not activate it.
