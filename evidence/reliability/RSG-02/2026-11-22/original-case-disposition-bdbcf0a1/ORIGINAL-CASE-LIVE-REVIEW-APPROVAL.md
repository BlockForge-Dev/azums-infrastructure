# Original wallet case: fresh reads and conditional disposition

**Prepared for explicit approval; not executed.** The staging foundation passed
and is now at schema 68 with separated database roles. The original wallet still
has state `unknown`, is closed and reserved once. Its records remain immutable.

## Exact next action

Use one pinned SSH session, maximum 180 seconds, to run the deployed, source-bound
Rust `provider-oneoff review-original` command once in a temporary restricted
container with the **private wallet-operator** database credential. It shares
only the staging API network namespace; its credential mounts are separate from
the ordinary API and contain no customer-local signer. It grants no provider
permission. Confirm the ordinary API and paused workers are unchanged and remove
the temporary private container. No persistent service or feature flag changes.

The command may make **at most eight authenticated read-only Turnkey requests**
within its existing **20-second** observation deadline: platform identity, parent
configuration/quorum, policies, complete bounded activity/child inventories,
original credential binding and authenticated provider clock; the rejected-activity
path may use direct readback within the same ceiling. No pagination or retry.
Expected additional cost **$0**, maximum authorized incremental cost **US$0.01**.
No Alchemy, Paystack, Circle or AnChain query is included.

If and only if the approved evidence policy and all Rust/SQL checks pass, append
**one** `bounded_original_request_not_accepted` disposition with fixed review ID
`bdbcf0a1-c82d-41e8-a764-21cd4643a273` for original case
`f1577464-b68b-43c1-abc2-da162d1b7f17`, tenant
`ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`, owner
`163af4f1-ed18-4aad-ba8f-a791e2464c2e` and Turnkey parent
`60d45888-5f74-48f4-bfcf-104c6ff09050`.

The private attributed review is generated only after this explicit approval,
expires within 15 minutes and binds this exact approved request digest. Evidence
must be no more than 60 seconds old at persistence. All old guard, enrollment,
reservation and event values must remain identical. Inspect the same review ID
after a failed/uncertain command reply; do not issue another review or submission.
Unavailable, changed, incomplete, full-page or conflicting evidence keeps the hold.

## Policy meaning and limits

This adopts the already approved [evidence policy](ORIGINAL-WALLET-ACTIVATION-REVIEW.md)
for this one actual read-and-append action. It joins the audited timestamp bound
of the historical Azums dispatcher to fresh complete provider records. It does
not assert you never approved a prompt and does not manufacture a provider
rejection. Its scope does not cover arbitrary out-of-band root requests, modified
browser code or undocumented provider retention/filter defects. Any contradiction
blocks disposition. The original unknown record is preserved, not reset.

**This is not wallet creation consent.** No continuation authorization, new
candidate, enrollment window, device prompt, reusable policy, signing, export,
recovery authority, broadcasting, gas sponsorship, funding, production change,
worker restart, email, purchase or Git push is included. Customer passkey and
exact one-off unfunded creation remain later distinct approvals.

Inputs SHA-256: `f1bb18222f9a5d1cd79817327d8286693dbe5e213ec41a2fdea8d16d43ad4e72`.
Source: `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`.
Image: `sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b`.

[Frozen input manifest](original-case-live-review-inputs.json).
[Completed staging foundation](FOUNDATION-ROLLOUT-COMPLETED.md).
Thirty local rollout tests passed, including four new operator/scope guards.
The existing 71 separated-role SQL checks and actual-image startup checks cover
the database boundaries; these tests do not claim this real provider call passed.
RSG-02 requires this separate approval for provider use and the actual database
append; earlier policy and foundation permissions did not authorize either.
