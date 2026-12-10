# RSG-01 proposed staff restriction capability

The founder explicitly approved this bounded **local implementation and testing** in the current session. The focused disposable PostgreSQL run `677a61a2f3e9` passed the lifecycle, concurrency, current-grant, recent-MFA, original-replay and audit-rollback checks. Final source acceptance is recorded separately in the executive report. No real account received a grant; no push or deployment is authorized.

## Proposed bounded capability

Add only `internal.organizations.restrict` for explicitly granted existing verified staff users. Customer owners/API keys receive no staff authority. Existing staff password/MFA and PostgreSQL identity remain in use. A current staff MFA session with a recent verification is mandatory for each write. No wallet signing, recovery-key export, fee allocation, provider provisioning, transfer broadcast, billing collection or customer funds authority is granted.

Proposed paths:

- `GET /v1/internal/organizations/{org}/restrictions`: current state, revision and attributed restriction history for an authorized staff reader.
- `POST /v1/internal/organizations/{org}/restrictions`: one explicit transition with `Idempotency-Key`, `expected_revision`, target state, bounded reason and case reference; requires the new write capability and recent staff MFA.

No existing account receives the new capability automatically. Any host-operator grant must use an explicit separately authorized command and retain an immutable grant/revocation audit. The local test creates only synthetic staff identities in the disposable database.

## States and financial behavior

`Active -> Under Review -> Restricted -> Suspended -> Reinstated` is stored in an attributed, versioned restriction journal. Under Review, Restricted and Suspended all block new financial admission, new signing, dispatch, sponsorship and new sweep execution. Reinstated permits new work only after current ordinary wallet, role, subscription, compliance, policy, budget and provider checks pass again. It does not clear independent customer/compliance holds or revive a closed signing/dispatch attempt.

Preserve scoped records, exports, transaction observation and original evidence-backed recovery. Existing burned-source CCTP destination recovery remains subject to its original bounded authorization; a restriction does not authorize new financial intent. No status transition can erase or rewrite financial evidence.

The existing `organizations.status` financial admission value is maintained in the same transaction: active for Active/Reinstated; suspended for the three held states. No application cache is authoritative. The organization row lock serializes restrictions with new financial admission. One of two conflicting revisions wins and the other returns 409; original idempotent replay returns its recorded result. Audit failure rolls back the status change.

## Required local acceptance

Test every transition, wrong scope/customer cookie/API key rejection, missing/stale MFA, revoked staff capability/session, tenant isolation, conflicting administrator updates, original replay, changed intent under one key, immutable history and audit attribution. Exercise all held states against ordinary keys/sessions, queued sweep proposals, fee sponsorship and signing/dispatch boundaries. Verify records/monitoring/recovery survive and Reinstated does not resurrect abandoned financial attempts. Extend actual Rust OpenAPI, TypeScript decoding and the existing Lovable admin components; do not invent a replacement design.

Approval is limited to local implementation and testing of these exact capabilities. It is not permission to grant them to real accounts, deploy, push, contact providers or move funds.

## Implemented boundaries

Migration 0065 is additive and performs no grant or organization transition. A fresh staff MFA verification is required within five minutes. Existing sessions are not backfilled. A separately authorized host operator may grant or revoke the dedicated capability, with an immutable grant history and session invalidation; this command was used only on synthetic QA identities.

Organization locking serializes changes with financial admission. The durable history stores immutable original transition results, actor, revision, case, reason and request identity. A deferred database constraint requires the result, operational status and attributed audit to commit together. A current held restriction also denies admission if a separate operational flag is accidentally reset. Existing read-only staff retain read access.

Monitoring, original evidence reconciliation and records remain available. Any actual destination mint or other funds action remains subject to its pre-existing recovery authorization and organization checks; staff reinstatement grants no new financial authority and does not automatically resume a held transfer. The existing Lovable components now call the actual typed contract with explicit confirmation and stable retry identity.
