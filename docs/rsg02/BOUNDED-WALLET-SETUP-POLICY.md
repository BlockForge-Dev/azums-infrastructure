# Bounded unused preparations, one actual wallet creation

Status: LOCAL PROPOSAL. No third window, new provider read, rollout or creation
is authorized by this document. The previously approved execution closed after
its cleanup worker rejected the new case root. The same bug would have rejected
relay too. This is an orchestration defect, not a provider rejection.

The actual founder MFA session succeeded. The coordinator completed preparation
and clock alignment, then failed before reservation, browser arming, any native
prompt or any provider creation submission. Its explicit close command succeeded
and its private session exited zero. The temporary envelope key was removed.
The stored request body, approval, original unknown guard and old cases remain.
No unused window will be reopened or relabelled as a successful wallet.

## Proposed change

The exact reviewed scope is `docs/rsg02/proposals/setup-session/scope.json`.
It fixes the same founder account, organization, accepted customer registration,
parent, retained intent and three possible preparation IDs. A new explicit
decision must bind that scope and the final tested artifact.

A single append-only setup session may issue at most three preparations within
30 minutes. Each has its own immutable ID, request, nonce and expiry of at most
15 minutes, bounded by the original setup-session expiry. A later preparation
requires every earlier window conclusively closed with zero reservations,
zero dispatch starts, no provider activity/replies, no resolution and no wallet
accounts. An incomplete preparation with no stored window remains held until
its original expiry, with no partial disposition. The latest mapping alone may
produce a request. Neither session nor preparation history can be extended or
rewritten by runtime or operator.

Preparations are not creation attempts. **There remains one financial reservation
and one provider creation POST across every historical and new window.** The
existing global unique reservation index remains unchanged. Any reservation,
dispatch or uncertain provider result blocks further preparations, even if the
session has unused preparation credits. No automatic creation retry is allowed.

The coordinator will validate the encrypted device capsule's framing and exact
request binding before reserving the
one financial attempt, then reserve durably immediately before forwarding once
into Rust's existing dispatch claim. Cancellation, an unstarted cleanup worker
or an unused browser setup cannot consume a financial attempt. A malformed or
expired authorization cannot be forwarded. Turnkey verifies the native signature;
local framing checks do not substitute for that verification. Rust remains responsible for the
original request, clock, owner, intent, freshness, watchdog and dispatch rules.

Every preparation still makes fresh complete provider inventory/credential,
parent identity/quorum/policy and clock checks. The original uncertain request
must satisfy its existing request-time evidence rules. A conclusively
undispatched preparation may be replaced after closure without waiting65 minutes
for its never-submitted body: the platform's dispatch claim and closed-window
check prevent its later use. This differs from an uncertain provider submission;
absence of an activity alone never clears an uncertain dispatch. A separate
provider-side or host-compromise threat is not certified by these local checks.

## Cleanup and device checks

The retained cleanup/relay module is copied without changing cryptographic,
expiry, claim or deletion rules. Its private root is bound to this new candidate
explicitly, and loaded by its exact file path instead of inherited import search
order. The real subprocess heartbeat, key-removal detection, expiry cleanup,
wrong-root refusal and relay framing must pass before any authority is issued.
The live cleanup heartbeat must still match before native arming and relay.

The existing saved customer passkey is retained. One actual creation requires
the founder's real native Turnkey approval of the exact frozen request. The
subsequent provider reconciliation must verify one added child, sole customer
root, absent recovery overrides and both accounts. A local saved-passkey
possession challenge must succeed before claiming ownership. Automated Ready
clicks are recorded as delegated clicks, never as proof of human presence or
native authorization. HTTP success and local fixtures are not acceptance.

Runtime receives no INSERT/UPDATE authority on the two new history tables. The
isolated operator receives only the reviewed SELECT/INSERT permissions. No
public privileged endpoint or real-account role grant is introduced.

No reusable provider permission, customer transaction signing, private-key
export, funding, recovery privilege, broadcast, mainnet, billing purchase,
production change or push is included. Staging workers remain paused; only the
existing metadata reader can be enabled after genuine verified creation.

The local build runs all Rust tests in the same release profile used for the
staging executable, with opt-level1 only for the two large workspace packages
`azums-identity` and `azums-api`. Financial source modules and runtime safety
checks are unchanged. This is a staging build choice; it supplies no
production throughput, latency or capacity certification.

A newly opened task-owned customer browser may stay open for up to three hours
to avoid a forced browser closure during engineering work. This does not extend
server authentication/MFA expiry, copy cookies or bypass reauthentication.

Final external execution requires a new specific review. The old approval
explicitly prohibited a third window and cannot authorize this proposal.
