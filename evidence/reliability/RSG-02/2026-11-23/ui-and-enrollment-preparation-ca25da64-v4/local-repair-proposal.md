# Local-only review: one replacement for failed, unused enrollment preparation

Status: PROPOSED; no authorization or external executor is supplied here.

## Why a separate review is required

The earlier reviewed policy allowed only one continuation per founder workspace.
Its approval was saved, but orchestration failed before any enrollment or wallet
creation record. Extending its immutable expiry or deleting it would violate that
policy. This proposal changes a privileged admission boundary; the user's RSG-02
and prior continuation instructions require separate review of that change.

## Exact local implementation scope

Implement and test in an isolated source copy, preserving the accepted backend,
all sealed evidence and deployed services. Add an append-only, audited abandonment
record and allow **at most one replacement preparation**, strictly bound to:

- Previous continuation `9b09c17c-2917-4a42-9f94-0e66b80e374a` and candidate
  `ca25da64-0a28-4d4c-91d6-fcd2b32d3670`.
- Tenant `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`, founder
  `163af4f1-ed18-4aad-ba8f-a791e2464c2e`, parent Turnkey organization
  `60d45888-5f74-48f4-bfcf-104c6ff09050`.
- The same retained original case `f1577464-b68b-43c1-abc2-da162d1b7f17`.

Use new replacement IDs and fresh attributed approval; never edit the old rows,
expiry, intent hashes or reservation counters. No general retry/renewal facility,
public API or staff entitlement is authorized. The new restricted operator path
must remain off by default and unavailable to the ordinary runtime database role.

## Mandatory admission checks and tests

1. Lock the tenant and predecessor records in a single transaction. The old
   preparation must be expired, its configuration closed, and no old-candidate
   enrollment, intent, creation guard, accepted resolution or wallet may exist.
   Missing, conflicting or uncertain evidence rejects replacement.
2. The abandonment is unique per prior approval and tenant. Concurrent calls
   admit at most one replacement, never a chain of replacements. Any financial
   reservation or possible provider dispatch forbids this path.
3. Keep old approval, proof and original unknown guard immutable. Explicitly
   deny old-scope enrollment, arming and dispatch after abandonment. All relevant
   SQL and Rust admission paths must enforce this, including concurrent requests.
4. A replacement needs fresh, conclusive authenticated provider evidence and
   fresh founder authorization; fixtures prove logic only. A later live attempt
   needs its own approved read budget and device confirmation.
5. Preflight the exact internal database network, runtime role, frontend handoff,
   watchdog and visible founder/MFA session before issuing a new scope. Record
   precise failure phases and sanitized diagnostics. Do not run external effects
   again after a timeout or unknown result.
6. The future replacement scope lasts at most 15 minutes. A genuine customer
   passkey and separately reviewed frozen intent remain mandatory. No reusable
   provider permission, signing, export, recovery, broadcasting or funds authority.
7. Test migrations against a private local clone, data retention, role denial,
   concurrency, stale/foreign/mismatched evidence, single replacement enforcement,
   expiry, no admission for old scope, and crashes before/after durable records.
   Rerun source-bound relevant Rust/database/frontend checks after actual changes.

## This approval would authorize only local work

Expected external spend $0; provider calls 0; SSH sessions 0. No staging database
change, push, deployment, email, wallet creation, passkey prompt or funds operation.
Show the implemented source, test evidence and exact new source fingerprint for
review before requesting any later hosted rollout or activation approval.
