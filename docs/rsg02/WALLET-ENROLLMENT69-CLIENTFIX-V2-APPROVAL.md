# Review: bound corrected wallet enrollment

**Prepared, not active. Registration only; actual provider creation is separate.**

The previous request `03ca30107e5c7ce59b765d7d20f7aea6ecd593c881b89327c3de1d4a72aa2212` was approved but never executed. Final
verification discovered that its helper imported the parent module's old
candidate (`9402a069-8dda-4b91-991a-a3f910ab6ee0`) while the browser/remote source
contained the fresh candidate. Its generated review therefore repeated the old
IDs. No browser was opened, SSH session used, provider queried, approval appended
or passkey requested under that approval. It is now held, and remains preserved.

This request replaces that mixed binding. Its **uniquely named modules** are
checked by actual import location and literal IDs before reading authorization.
Tests preload the parent module to prove it cannot change the candidate. Actual
browser/operator entrypoints and the assembled remote program agree. This is a
helper correction; Rust/image/schema/role grants and signing rules are unchanged.

## Exact target

- Founder `founder@getazums.com`, owner `163af4f1-ed18-4aad-ba8f-a791e2464c2e`.
- Azums workspace `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`; Turnkey parent `60d45888-5f74-48f4-bfcf-104c6ff09050`.
- Candidate **`17ef648e-f797-4556-b96f-25e988862b78`**.
- Replacement approval **`966e19b6-b420-4176-8bb7-eec2c8409635`**.
- Abandonment **`73791aac-4585-4bf1-bef8-8f2f1e6c891e`**.
- Original unused preparation `9b09c17c-2917-4a42-9f94-0e66b80e374a` / `ca25da64-0a28-4d4c-91d6-fcd2b32d3670`.
- Prior unknown case `f1577464-b68b-43c1-abc2-da162d1b7f17` remains preserved.
- Prior failed preflight candidate `9402a069-8dda-4b91-991a-a3f910ab6ee0` stays closed.

## Same bounded operation

Approving this replacement binding **retires the previous unexecuted corrected
request's allowance**. It does not add a second budget: the two corrected
requests together permit at most **3 pinned SSH sessions / 30 minutes**, one
bounded Turnkey observation (**8 reads / 20 seconds / US$0.01 maximum incremental
cost**, expected $0) and one atomic replacement approval. No old slot is added.

1. Open one controlled visible Chrome for at most 30 minutes with the existing
   genuine founder profile. Reuse its legitimate session if valid; otherwise
   credentials/MFA are entered only by the founder on Azums. Read/copy no password,
   cookie, MFA seed or private key; no virtual authenticator or QA substitution.
   Retain native viewport and startup handling without bypassing Cloudflare.
2. Verify the exact founder/MFA and visible Chrome PID before starting the SSH
   allowance. On staging, check the exact schema-69 image, key/database mounts,
   Lovable UI, internal Postgres network, closed transfer/Paystack flags and paused
   financial/indexer/mailer workers. Recheck the old failed candidate has no
   approval, enrollment, guard or replacement-dispatch marker and that the original
   preparation is still unused. Any conflict blocks the observation/approval.
3. Start/verify the finite runtime-only watchdog before consuming eligibility:
   max 256 MiB / 0.25 CPU / 15 minutes, two-second ticks, no provider/operator
   settings. Check the real runtime role with the read-only temporary client
   running as **10001:10001**, all capabilities dropped. Expose no secret value;
   remove the client afterward. Refresh real founder/browser/foreground metadata
   through the two-way handoff after server preflight is ready.
4. Only then issue the exact-owner scope, expiring by the earlier watchdog deadline
   at most **15 minutes** from issuance, with more than ten minutes remaining.
   Show its actual UTC/Lagos expiry before the native prompt. Invoke private
   `continuation-replace-preparation` **once**: its bounded genuine read-only
   observation must agree with the reviewed evidence policy. Append abandonment
   plus continuation atomically only if every database guard passes. Remove the
   operator immediately. The API never receives a provider/create-capable key.
   Failure or uncertain result is held without automatic resubmission.
5. Temporarily mount only the public manual scope and enable exact-founder native
   enrollment. Keep automatic provisioning, transfers, Paystack and the three
   workers closed. Use the genuine Lovable form for one customer passkey; the
   founder completes the native device prompt and enters any PIN only in Windows.
   Freeze/export the stored **public** intent and hash; this makes no provider call
   and exports no private key or signing credential.
6. Remove scope/watchdog on completion, failure or timeout and restore the ordinary
   restricted schema-69 API. Two API configuration replacements, at most 60 seconds
   each, are permitted. Attempt same-session cleanup on setup failure; later
   cleanup stays within the three-session cap. Verify API health and paused workers.
   Backend expiry blocks late actions even if transport prevents cleanup. Preserve
   every old row/marker, and never reset a guard or retry an uncertain operation.

The short scope starts only after genuine session and visible-window checks;
approval of this document alone starts no timer. If replacement commits but
setup subsequently fails, hold; no further replacement is authorized.

## Separate creation review

After real registration, show the exact frozen provider body/hash, effective
expiry, customer-only root/quorum and Solana/EVM account derivations for separate
creation approval and the founder's Turnkey device confirmation. This preparation
permits **no child creation, creation arming/reservation, reusable provider policy,
signing, private-key export, recovery, funding, broadcasting, transfer, live payment,
production change, migration, email or Git push**.

## Evidence and binding

32 offline tests passed, including actual module/path/ID binding and subprocess
entrypoints, parent-module preload, client UID, network/role/tenant/expiry holds,
two-way local pipes and uncertain-response handling. Browser syntax/inert checks
passed. These do not establish genuine customer passkey or wallet ownership.
Earlier Linux dummy-file UID proof and real read-only staging client success
remain separate retained evidence. No external action occurred in this correction.

[Exact inputs](wallet-enrollment69-clientfix-v2-inputs.json), SHA-256
`874ec3a9523fe31241ef25f2f7379e8b2f37245be4bdc065e4885df07001aabd`. Source `26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702`;
image `sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337`. Every artifact/control mismatch blocks execution.

RSG-02 and the reviewed exact-target policy require this binding review because
the earlier approval named different IDs. Its approval is not silently rewritten
or treated as authority for this fresh candidate. The previous limits are retained.
