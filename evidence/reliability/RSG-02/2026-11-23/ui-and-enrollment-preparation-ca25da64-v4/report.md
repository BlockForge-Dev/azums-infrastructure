# Founder enrollment preparation: saved eligibility, closed setup failure

Updated 23 November 2026. RSG-02 remains IN PROGRESS.

The separately approved Lovable frontend rollout passed at 00:49:45 UTC:
frontend source `c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03`,
image `sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0`.
Both staging UI services returned HTTP 200; backend and database containers were
unchanged. This is UI rollout acceptance, not financial provider acceptance.

The corrected visible Chrome window resolved the offscreen sign-in card. A real
backend session check confirmed the exact founder, membership and MFA. Windows
foreground PID matched the controlled browser before enrollment dispatch. No
credentials or session tokens were exported, and no virtual authenticator was used.

## Actual result

Candidate `ca25da64-0a28-4d4c-91d6-fcd2b32d3670`; continuation
`9b09c17c-2917-4a42-9f94-0e66b80e374a`.

The eligibility invocation saved the continuation with proof kind
`bounded_original_request_not_accepted`. Its exact expiry is
**23 November 2026, 01:23:40 UTC / 02:23:40 Lagos**. Setup subsequently failed
with `AssertionError`, before a successful enrollment-window result. The coarse
phase marker does not identify the failing assertion conclusively.

The authoritative failure-cleanup readback passed and established:

- The manual enrollment mount was absent after cleanup; the API was ready.
- The continuation row exists; the database insert was not the failure.
- New-candidate guard count: 0. New-candidate enrollment count: 0.
- Original guard remains unknown, closed, with its one reservation preserved.
- Financial, observer and mailer workers remain paused.
- No new provider wallet, signing, funding or transfer was attempted.

Preparation consumed two of its three permitted SSH sessions. Its one bounded
Turnkey observation invocation was consumed; individual query count was not
separately instrumented. Cleanup made zero provider calls. Do not reuse the
consumed observation allowance or rerun the failed open command.

## Reproduced local defect and correction

The frozen runner selects every API network beginning `azums-staging_` and
asserts exactly one result. The actual repository deployment defines backend
**and** provider-egress attachments; its original unit fixture covered only one.
That topology deterministically fails the old assertion. This is a reproduced
defect and likely failure point; remote per-assertion evidence was not collected,
so the exact hosted failing line remains unconfirmed.

The new offline-only `enrollment_preflight_v2.py` selects the exact internal
Postgres backend and validates both container identities, shared network ID,
project, running state and internal/local network attributes. It rejects egress,
foreign, missing and mismatched networks. It must run before provider observation
or finite authorization issuance in a future reviewed runner. It currently has
no external executor and changes no frozen approval controls or deployed code.

All **50 offline rollout tests passed**, including six new regression cases.
An initial restricted-token run failed on Windows temporary-directory ACLs;
the unchanged suite passed with the normal Windows token. This is local test
evidence, not a new hosted acceptance result.

## Expiry and next repair

Migration 67 makes continuation predecessor, candidate and organization unique
and retains approvals against update/delete. Therefore a consumed approval cannot
be extended or replaced by silently rerunning enrollment. After its expiry, the
current schema intentionally has no second-preparation path, even when no wallet
attempt was created. No row or expiry has been edited to bypass this restriction.

[Proposed local-only repair](PREPARATION-REPLACEMENT-LOCAL-REVIEW.md) requires
separate review because it changes that previously approved one-continuation
policy. Creation, money movement and RSG-02 completion remain unaccepted.
