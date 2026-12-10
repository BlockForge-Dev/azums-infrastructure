# RSG-01 local incident runbooks

These procedures preserve original financial identities and evidence. They do not grant signing, provider permissions, staff write scopes or deployment approval. The normal customer/staff views must report the last verified state; a submission response or elapsed timer is never settlement evidence.

## Triage record

Record the deployment, organization, stable parent/transfer ID, request correlation ID, creation/update times, state, original transaction/UserOperation ID, signing/dispatch attempts, current policy revision, last verified receipt/observation hash, provider activity ID if available, current lease and the next permitted read-only action. Use existing scoped records, audit and billing exports. Keep raw requests, cookies, wallet credentials, signing ciphertext, provider keys, personal information and recovery keys out of logs and alerts.

## Unknown payout or signing result

1. Stop new economic dispatch for the affected original. Retain principal/fee reservations and the one-attempt fence.
2. Inspect the original signed bytes, transaction ID, provider activity and retained customer proof. Reconcile only those identities; do not generate a replacement nonce, blockhash or signing request.
3. A finalized, fully bound original receipt permits the existing finalization path. A verified finalized failure preserves its fee and releases only the principal allowed by the canonical state machine.
4. Missing transaction history or an unavailable provider keeps the result uncertain. Provider rejection without a retained original activity may require an operator/customer evidence review. The application has no approved general-purpose override that asserts non-execution.
5. An original signature recovered by the customer may use the existing exact-signature verification path. It cannot change the financial intent. Original CCTP/company proofs and recovery archives use their existing purpose-bound recovery paths.

Alert candidates: original `dispatching` older than 2 minutes; `unknown_outcome`/`signing_unknown` older than 5 minutes; reconciliation identity/fee disagreement immediately. These thresholds are proposals, not measured incident guarantees. Missing evidence is an escalation, not permission to mark failure or retry as new work.

## RPC outage, missing history or indexer lag

Keep the original cursor and pending lookup identities. Defer bounded read-only reconciliation, retaining its failure/backoff metadata. Never advance a cursor past unretained obligations or convert provider disagreement into finality. Resume the original bounded scan after recovery. If the existing adapter has no approved secondary RPC, do not invent failover. Compare wallet/receiving polling `last_success_at`, `last_result`, failure count and lease expiry with worker heartbeats; distinguish provider deferral from a dead process.

Alert candidates: heartbeat stale beyond 90 seconds, no receiving success for 5 minutes while an active monitored destination has pending work, or increasing reconciliation lag for 3 consecutive observations. Indexer age must be measured against verified network progress; a chain pause is not an application ingestion-rate promise.

## Provider authorization failure or changed customer control

Preserve the original request and permission evidence. Quarantine changed wallet/root/account bindings through existing controls, deny new signing and admissions, and preserve monitoring/records. Do not add the platform to a customer root, recover private keys or replace customer credentials. A revoked service permission is not an authorization to restore it. A fresh privileged operation needs its own approved scope and customer device confirmation.

## Screening outage or conflicting decision

Unknown, expired, wrong-tenant/network, invalidly signed or uncovered intelligence stays held. Retain each request/result and decision attribution. Manual customer holds and releases require their current human MFA/scopes and immutable audit history. A customer release does not manufacture external screening coverage. Signed local screening is explicitly synthetic and cannot clear a hosted transaction.

## Webhook receiver outage or backlog

Use the existing durable outbox, started/completed attempt history, lease, next-at and eight-attempt terminal review state. Confirm HMAC against original raw bytes with the endpoint's intended secret. The receiver deduplicates by event ID in the same transaction as its business effect. On timeout after receiver commit, a duplicate delivery is expected; it must not create another financial/billable event.

An authorized replay creates a reviewed delivery attempt of the original event, not a new payment. Endpoint disablement closes pending work and retains history. Secret rotation/removal must preserve the original delivery's interpretation; the current protocol uses separately configured endpoint identities rather than silently changing an already-retained signing secret. Large fan-out/backlog drain capacity remains a separate measurement gap.

Alert candidates: oldest pending delivery over 5 minutes; terminal `needs_review` immediately; stale in-flight lease after 90 seconds; sustained queue growth for 3 observations. Do not change the source financial outcome because delivery failed.

## Gas exhaustion, overload or unfair load

Deny new requests outside exact approved company/customer budgets. Preserve original fee reservations, actual observed fees and already-signed identities. A larger budget or fresh company allocation requires its existing explicit approval. Never fund an account automatically.

HTTP ingress admits at most 32 concurrent handled requests per API process (liveness is separate). Authenticated native handlers have finite per-tenant and process-wide lanes: new work and read/recovery. Recovery has its own persistent minute quota so exhausting new work cannot consume it. Excess requests return 429/503 and must replay their original idempotency identity after backoff. These are single-process limits; they are not cluster-wide resource fairness guarantees. The database connection pool remains finite and has an acquisition deadline.

Alert candidates: 429/503 ratio over 5% for 5 minutes, connection acquisition failures, growing lock waiters or persistent recovery-lane saturation. Inspect before increasing limits. The local capacity report identifies where the configured safety boundary was reached.

## Database outage, restart and damaged backup

Stop admitting new financial work when PostgreSQL cannot durably record it. After restart, reconcile original external identities and leases. Committed state must survive; unfinished transactions roll back. Verify table/sequence fingerprints, foreign keys, uniqueness, outbox, cursors, attributed audit history and source/receipt signatures before admitting a restored database.

Verify the retained backup SHA-256 before restore, run `pg_restore --exit-on-error`, then verify restored contents. Reject a truncated, corrupt or incomplete artifact even if some tables restored successfully. Preserve older recovery points and the bad artifact for diagnosis. Restore in a network-isolated target before any staging review.

The ENOSPC drill fills an 8 MiB disposable tablespace, not the host/PGDATA volume. Production volume exhaustion, OOM, replica failover and point-in-time WAL archiving are not certified by that drill. Do not remove required financial evidence or disable constraints to free space.

## Billing mismatch or unexpected entitlement change

Compare the immutable catalog version, explicit currency quote, invoice period/source snapshot, consent, exact provider amount/currency/reference/account/deployment and independently verified receipt. A frontend return URL is never payment confirmation. Reconcile the original provider reference before another checkout. Preserve cancellation paid-through access, failed-renewal grace and separate variable-usage collection authorization. Reversals revoke only the affected verified grant and never let a stale success resurrect it.

Alert immediately on changed invoice hash/totals, duplicate canonical usage, receipt/reference mismatch or unexpected entitlement resurrection. Pricing remains proposed until cost, tariff and provider approvals are accepted.

## Administrative restrictions

The approved restriction lifecycle requires the separate current `internal.organizations.restrict` grant, platform-read access and staff MFA verified within five minutes. Customer ownership and API keys grant no staff authority. No real account is granted this capability by this local work. Existing staff readers retain read access.

Read the current organization revision, document a reason and case reference, review the exact target, then confirm the organization identity in the existing Lovable interface. Keep the original idempotency key and request after an uncertain response. A conflicting revision requires reading the current state; never overwrite another administrator's review. Exact replay returns the saved original transition, even after later changes. Audit failure rolls back both the status and its history.

Under Review, Restricted and Suspended block new financial work through the canonical organization lock and retained restriction history. Monitor and reconcile existing evidence without creating another financial intent. A staff restriction cannot sign, broadcast, export keys, increase gas budgets or clear separate customer/compliance holds. Reinstatement requires ordinary financial checks and cannot revive closed attempts. Actual destination recovery remains subject to its existing approval and organization checks; escalate a blocked burned-source workflow for an attributed review rather than repeating the burn.

Revoke a capability only through a separately authorized host-operator action; retain the append-only grant history and invalidate prior staff sessions. Compare the change's actor, request, revision, case and saved result with `iam_audit`. Alert on unexpected scope changes, unreviewed held organizations or any financial attempt changing solely because an organization was reinstated.
