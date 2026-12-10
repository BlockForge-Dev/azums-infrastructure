# Required wallet-flow decision: local continuation repair

Proposed local implementation only; **not approved, implemented or active**. No provider permission, wallet creation, device prompt, live database change or retry is authorized by this document.

## Why another passkey prompt would not fix the flow

The approved staging snapshot has zero native wallet accounts, two retained enrollments, one consumed one-off creation guard and no verified one-off resolution. Existing [closed-case history](../staging-wallet-activation.md) records no submitted creation and a later genuine inventory without the corresponding activity. That inventory is historical and does not establish current provider state. The original guard remains conservative/unknown and unique per customer workspace; it cannot admit another candidate. The current manual enrollment code also accepts only the two historical candidate identifiers.

The retained policy states: "The existing workspace-wide guard stays consumed; it must not be reset, extended or bypassed." Merely changing a candidate UUID, reopening its expiry, deleting a row, changing the owner, using a QA workspace as an unapproved substitute, or restoring a reusable provider CREATE permission would violate that rule. No such change has been made. Customer/root device confirmation remains mandatory and cannot be completed by automation.

## Proposed explicit local policy amendment

Approve local development/testing of **an append-only, evidence-gated continuation protocol**, rather than resetting an old attempt. This is a substantive workflow amendment and needs founder review before implementation. It does not itself approve a new real attempt.

1. Preserve all old guard, enrollment, request, reservation, expiry and event rows byte-for-byte. No old attempt reopens, loses a dispatch count or changes its unknown/final status.
2. Introduce a separate immutable resolution/continuation authorization referencing the exact predecessor, tenant, owner, parent, frozen original intent and evidence digests. The only initially allowed tenant is the existing founder workspace `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`, owner `163af4f1-ed18-4aad-ba8f-a791e2464c2e`, Turnkey parent `60d45888-5f74-48f4-bfcf-104c6ff09050`. No tenant substitution or broad provisioning grant.
3. A continuation cannot be admitted from a stale, incomplete, merely absent-result, pending, failed-to-inspect or contradictory provider response. Require fresh, complete authenticated activity/child reconciliation and conclusive no-effect evidence reviewed for the exact original request. If a child/activity/effect exists, reconcile that original result instead. If conclusive no-effect cannot be established, continuation stays blocked; no new dispatch is allowed.
4. Separate the global "one customer workspace may be accepted" invariant from historical attempt retention. Any replacement of the old forever-unique attempt index must preserve a serialized per-tenant admission lock, immutable predecessor authorization, one active candidate, no duplicate provider dispatch and no second accepted child. Do not simply drop the uniqueness constraint. Unknown predecessors without the required resolution block admission.
5. Each proposed new attempt requires **another explicit founder authorization**, frozen candidate/body/customer credential hashes, customer possession and provider device approval. No active scope or expiry is created by approving this local implementation. A later real scope lasts at most 15 minutes and cannot outlive its customer's registration. No extra passkey is requested simply to diagnose the software.
6. Keep provider submission one-shot and original-result reconciliation mandatory after uncertainty. Never automatically retry, invent an activity, reuse the historical operator-controlled child as a customer wallet, or treat a clock timeout as provider cancellation.
7. No new public privileged endpoint, staff grant or reusable provider credential. Use reviewed private operator commands and existing customer possession checks. The application/worker gets no creation/signing/export/recovery/broadcast permission. A future real creation remains a manually authorized single operation, customer-only root/quorum, unfunded, with no new reusable provider policy.

## Required local verification before any real creation request

Concurrency admits one candidate/one dispatch; old rows/expiries/counts remain identical; wrong tenant/owner/parent/body, expired/stale evidence, incomplete pagination, pending/matching original activity, unexpected child, missing founder approval and unknown result all block continuation. A lost reply must retain unknown state and liabilities without a replacement dispatch. Signed ownership must remain separate from successful provider creation. Run targeted PostgreSQL/contract/UI tests and relevant Rust regression against a new source-bound checkpoint; preserve RSG-01 and all existing RSG-02 packets unchanged.

Local test fixtures will be labelled simulated and cannot establish genuine provider reconciliation or customer control. No local PASS authorizes a real retry. Before any live attempt, present its exact operation/body/hash, effective UTC/Lagos expiry, permission/cost budget, current provider reconciliation and device/revocation procedure for fresh approval.

Environment/cost/rollback for this proposed approval: isolated local source/test databases only; $0 provider spend and zero external requests. No push or deployment. Local changes remain reviewable and reversible; original financial records, closed history, frozen source snapshots and evidence stay preserved. A failed test blocks integration; it does not justify weaker guards.
