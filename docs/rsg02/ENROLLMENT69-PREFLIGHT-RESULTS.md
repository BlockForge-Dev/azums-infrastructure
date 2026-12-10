# Founder wallet enrollment: preflight held, no creation submitted

Updated 23 November 2026. No genuine customer wallet exists. RSG-02 is IN PROGRESS.

The founder approved the schema-69 enrollment preparation. A genuine founder
session and MFA were verified in the visible controlled Chrome window; another
login was not needed. The initial browser startup timed out. A display-only
adapter retained the same profile, approval, candidate and guards; the page then
loaded successfully. Anonymous diagnostic requests returned Cloudflare 1010;
no Cloudflare protection was changed or bypassed.

Candidate `9402a069-8dda-4b91-991a-a3f910ab6ee0` then stopped during server
preflight, before replacement approval issuance or Turnkey observation. The
same-session cleanup restored the ordinary schema-69 API and removed the
scope/watchdog. A second approved readback confirmed:

- Previous preparation remains unused; abandonment/replacement row count is zero.
- Candidate approval, enrollment and creation-guard counts are all zero.
- Founder wallet count is zero; no provider creation was submitted.
- Temporary scope is removed, and financial/indexer/mailer workers remain paused.
- The runtime database client succeeds as UID 10001 using the restricted role;
  it has no INSERT permission on the replacement review table.

The first preflight's phase was `watchdog_started_before_scope`. The read-only
database client omitted its file-owner UID. Linux denies an owner-only UID-10001
file to a root process with all capabilities dropped. A network-disabled local
dummy-data reproduction demonstrated that failure and success under UID 10001.
The staging readback confirmed the actual file's UID/mode and successful
read-only access under UID 10001. This supports the diagnosed cause, although
the original coarse phase does not conclusively identify its failing subprocess.

Two SSH sessions were consumed. Turnkey reads, wallet creation, signing and
funding: zero. All old records, once markers and unknown outcomes are preserved.

The isolated correction adds UID 10001 explicitly without increasing capabilities,
records a precise client-preflight phase, rechecks that the failed candidate had
no dispatch/approval, and preserves the browser startup correction. It passed
27 offline tests, browser syntax/inert checks and the separate Linux UID proof.
No backend image, database grant, migration or signing policy changed.

The first corrected request was approved but held locally before execution:
parent-module imports selected the previous candidate, so its generated request
contained different IDs from the child browser/remote source. No external action
occurred under that approval. The immutable earlier packet is preserved.
The [replacement binding review](WALLET-ENROLLMENT69-CLIENTFIX-V2-APPROVAL.md)
uses uniquely named modules and literal ID/import-location checks. Its actual
loaded candidate is `17ef648e-f797-4556-b96f-25e988862b78`; 32 offline checks
passed, including parent-module preload and actual subprocess entrypoints.
It retains the same allowance, and awaits review. No registration window is active.
Actual customer passkey acceptance and frozen-intent creation approval remain pending.

[Immutable failure/correction packet](../../evidence/reliability/RSG-02/2026-11-23/enrollment69-clientfix-17ef648e/manifest.json).
