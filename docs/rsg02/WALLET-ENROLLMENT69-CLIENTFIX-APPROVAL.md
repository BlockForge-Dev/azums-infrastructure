# Review: corrected founder wallet enrollment continuation

**Prepared only; no new window or provider call is active.**

## Executed failure and correction

The previous candidate `9402a069-8dda-4b91-991a-a3f910ab6ee0` stopped in server
preflight. Same-session cleanup passed. The subsequent approved readback proved:
schema 69; the original unused preparation still eligible; zero abandonment,
candidate approval, enrollment, creation guard or founder-wallet rows; no public
scope; and paused financial workers. Two of its three SSH slots were consumed.
No Turnkey query or wallet creation occurred, and no customer passkey was requested.
That failed attempt will remain closed; its old control files and markers are preserved.

The read-only PostgreSQL client lacked an explicit Linux user. Its owner-only
credential file is UID 10001, mode 0400. With all capabilities dropped, root cannot
read that file. A network-disabled local test reproduced the denial using dummy
data; UID 10001 succeeded. The separately bounded staging readback also passed
with UID 10001 using the real runtime role, without exposing any secret.
This is a demonstrated permission bug and correction; the earlier coarse phase
marker does not identify the original failing subprocess conclusively.

The corrected client now explicitly uses **10001:10001**, still with all
capabilities dropped. It adds a precise client-preflight phase and fresh checks
that the previous candidate never reached replacement dispatch or a database
approval. Browser startup retains the tested native viewport and tolerates a
loading timeout without bypassing Cloudflare. No Rust/backend/image migration,
database grant or signing policy change is part of this continuation.

## Exact new preparation

- Same founder: founder@getazums.com; owner `163af4f1-ed18-4aad-ba8f-a791e2464c2e`.
- Same Azums workspace `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8` and Turnkey parent `60d45888-5f74-48f4-bfcf-104c6ff09050`.
- Candidate `9402a069-8dda-4b91-991a-a3f910ab6ee0`.
- Replacement approval `ce208401-386c-4b08-93f4-d1712c31d04a`.
- Append-only abandonment `d2a35aed-4de6-4dec-9e72-f913a8632ce6`.
- Prior preparation remains `9b09c17c-2917-4a42-9f94-0e66b80e374a` / `ca25da64-0a28-4d4c-91d6-fcd2b32d3670`.
- Original unknown guard `f1577464-b68b-43c1-abc2-da162d1b7f17` is preserved.

This is a new, expressly reviewed transport/preflight attempt, not a reset of
the failed attempt. The same database-enforced single replacement remains the
limit. If any fresh evidence conflicts, do not invoke the replacement command.

## Bounded authority requested

1. Open one controlled visible Chrome using the same genuine customer profile,
   for at most 30 minutes. Reuse its legitimate session if valid. No password,
   cookie, MFA seed or private key is read/copied; no virtual authenticator or
   QA identity substitutes for the founder. The founder performs native prompts.
2. After exact founder/MFA and foreground checks, use at most **three new pinned
   SSH sessions / 30 minutes overall**: open preparation, freeze public intent,
   cleanup. The unused old slot cannot be combined to exceed this new limit.
   Preserve existing schema-69 image, keys, DB sources and Lovable UI.
3. Before consuming replacement eligibility, verify the exact internal database
   network, actual restricted runtime with the corrected read-only client,
   frontend artifact and a new finite runtime-only watchdog. Watchdog limits:
   256 MiB, 0.25 CPU, 15 minutes, two-second ticks, no provider/operator settings.
   Verify recent real founder/browser metadata through the two-way handoff.
4. Only after every preflight passes, issue one exact-owner scope expiring by the
   earlier watchdog deadline, **at most 15 minutes** from issuance; more than ten
   minutes must remain. Show actual UTC/Lagos expiry before the passkey prompt.
   Invoke the private `continuation-replace-preparation` command **once**, allowing
   up to **eight read-only Turnkey queries / 20 seconds**, expected $0, ceiling
   **US$0.01**. This is the still-unexecuted observation, not permission for a
   second observation after uncertainty. Append abandonment and continuation
   atomically only if the reviewed evidence policy and database guards pass.
   Remove the temporary operator immediately; the API receives no provider key.
5. Temporarily mount only the public manual scope and enable exact-founder native
   enrollment. Transfer dispatch, automatic provisioning, Paystack and the three
   financial/indexer/mailer workers remain closed. Use the Lovable form for one
   customer-owned passkey registration; any PIN stays in Windows. Freeze/export
   its stored **public** intent and exact hash. This export makes no provider calls.
6. On completion, failure or timeout, remove the scope/watchdog and restore the
   ordinary restricted schema-69 API. Two API configuration replacements of at
   most 60 seconds each are permitted. Attempt same-session cleanup on failure;
   any later cleanup must stay within the three-session total. Expiry rejects
   late actions even if transport prevents cleanup. Keep every old record and
   uncertain result. Never automatically resubmit a failed/uncertain operation.

No short window starts merely by approving this document. Require the actual
founder session and visible browser first. If replacement is saved but setup
then fails, hold; this authorizes no further replacement or guard reset.

## Creation remains a separate decision

After registration, show the exact frozen provider body/hash, effective expiry,
customer-only root/quorum and account derivations for separate creation approval.
This scope itself permits **no Turnkey child creation, arming/reserving a creation,
signing, reusable provider permission, private-key export, recovery, funding,
broadcast, transfer, live payment, production change, migration, email or Git push**.

## Evidence and binding

27 corrected offline checks, including two-way local pipe handoff, UID command
regression, prior-attempt hold, tenant/role/network/expiry and uncertain-response
checks passed. Browser syntax and inert startup passed. These are not genuine
passkey/ownership acceptance. The Linux permission reproduction and actual
read-only staging client success are distinct executed evidence.

[Exact controls](wallet-enrollment69-clientfix-inputs.json), SHA-256
`8d3cdfc146dfbf7b1ca56374bf67f201823f4d14dc4ed31d0e3dcc5448df0c03`. Source `26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702`; image `sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337`.

RSG-02 requires separate approval because the previous attempt is held with
immutable once markers and the corrected controls/candidate differ from its
reviewed request. No old approval, expiry, counter or failed runner is reset.
