# One unused preparation repair and one unfunded wallet

Status: PREPARED FOR REVIEW. Not an execution decision. The final accepted image
and immutable evidence pointer must exist before this request can be approved
or any external step can run.

Final local evidence is sealed at
`evidence/reliability/RSG-02/2026-11-24/unused-native-preparation-f351454ff632-6755fcfb`.
Its index SHA-256 is
`231d45b8b940ce3bf9b2f22d41f8b4a07660348a17f4b34666bd53f0917f2da1`.
All 309 Rust tests, 52 isolated SQL checks, 39 offline controller tests
(including five clock cases), and 22 actual Linux runtime checks passed.
The portable image was loaded and its complete runtime configuration and layers
matched the startup-tested image. These are local repair results, not a created
wallet or completed RSG-02 acceptance.

Exact portable image:
`sha256:0bc1c214e106021325430f492c457e66a41a61f1e0c72f9570be6bcd4579ec9e`.
Archive SHA-256:
`3e52d35680ac681a6c529771cb8a6aec1199a11e21a58081499bab744a1267b0`
(41,025,536 bytes). Linux executable SHA-256:
`d991975ef259c70ae6c61bd9a7ded57ff07b8d4c315fc6ee201bebe2a52990c5`.

The bounded offline build took 2057.552 seconds. Its measured minimum free disk
was 4,597,301,248 bytes, above the continuously checked 3.5 GiB reserve. The initial
floor was 4.5 GiB, using the existing unchanged-dependency Cargo cache. No accepted
evidence was deleted and no unrelated program was stopped. This is not a
production performance or capacity result.

This combines the narrow [unused-preparation policy](UNUSED-NATIVE-PREPARATION-REVIEW.md),
its schema73 API-only staging repair, fresh original-result reconciliation,
one genuine device-approved unfunded creation, account/control verification,
and proof with the retained customer passkey. It does not reopen the failed
window or grant a reusable provider permission.

## Exact case and source

* Source SHA-256: `f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b`.
* Policy SHA-256: `f175b77bb3556f7c0f0404111232c73ac5ac2a2a5bf3922a748705e2810ad8a0`.
* Image/artifact: `docs/rsg02/unused-native-preparation-artifact-packet.json`,
  whose sealed `accepted-image.json` and `portable-load-proof.json` bind the
  actual loadable image, complete archive hash and runtime startup evidence.
  A missing, failed or changed artifact blocks execution.
* Founder organization: `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`.
* Original retained guard: `314db30e-3943-47f9-9409-8db7f479451b`.
* Retained customer registration: `9742feda-e642-423e-b492-e6fbecb075f3`.
* Expired, never-reserved preparation: `e285f262-5e19-464c-a2d4-526b01feec1c`.
* Replacement review: `49c1060f-197f-4b65-8f83-f47453be49a1`.
* Replacement disposition: `2f9b4852-0156-4c24-b3a0-b773225341e8`.
* Replacement window: `f304f991-ba19-400b-85e6-334f6a06808c`.
* Turnkey parent: `60d45888-5f74-48f4-bfcf-104c6ff09050`.
* Same exact retained customer intent, whose SHA-256 is
  `98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d`.

## Bounded execution

1. Use at most three pinned SSH sessions and 30 minutes for one encrypted
   staging database export, private isolated local restore/upgrade proof and
   API-only schema72-to73 rollout. Export bound: 256 MiB and 300 seconds;
   local restore/proof: 15 minutes. Staging API maintenance: at most30 minutes.
   Preserve every old row, original column value and sequence, existing three
   runtime secret mounts, Lovable UI and paused financial/indexer/mailer workers.
   Grant only SELECT/INSERT on the new review table to the existing isolated
   wallet operator, and SELECT to runtime. Grant no real account a new role.
2. Verify the genuine founder MFA session before issuing authority. Measure
   the client/server offset first; stop before new authority if it exceeds
   30 seconds. Never adjust system clocks or extend an issued expiry.
3. Use one further pinned SSH session, at most30 minutes, for the isolated
   reviewed operator. Append the fixed one-use review and execute preparation
   once. Rust must freshly verify complete original activity/child evidence,
   no matching credential, unchanged parent root/policies and provider clock.
   The SQL gate must also clear the expired unused body's timestamp by more
   than65 minutes. Incomplete, conflicting or unknown evidence blocks creation.
4. The replacement review and frozen request share one original expiry no
   more than900 seconds after issuance. A client lag within the clock bound
   is handled by a short monotonic wait; more than360 seconds must remain
   before reservation/dispatch. One reservation across BOTH native windows
   is enforced durably. No third window or replacement is authorized.
5. The only provider write is ONE exact
   `ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8` with native root-device approval
   at `https://app.turnkey.com`. The founder enters any PIN only in the native
   prompt. The browser exports only an encrypted request-bound authorization;
   Rust durably claims the dispatch before its single provider POST.
6. Reconcile that same returned activity once, verify exactly one additional
   child, the sole retained customer root/passkey, absent recovery overrides,
   and both account derivations. Enable only the existing restricted metadata
   reader after the verified durable resolution. Perform the existing customer
   enrollment reconciliation once, then the local saved-passkey possession
   challenge. A provider HTTP success alone is never wallet acceptance.

Total maximum: four pinned SSH sessions, 60 minutes. No automatic reconnect or
creation retry. The operator's existing declared read budget is40; its read
commands are one preparation and one reconciliation. **That declaration is not
a transport counter:** reconciliation has bounded child-list pagination. The
conservative source-derived HTTP ceiling is125 authenticated read requests
(eight preparation, up to111 reconciliation including up to100 child pages,
six customer binding). With the expected small child set, the path uses26
reads. Ownership verification itself calls no provider. No additional recovery
queries are included in this request. Preparation has a20-second provider scope;
each operator command has a60-second bound.

Expected incremental provider charge: $0 for the existing unfunded/read-only
path, with a $0.01 ceiling. No provider plan, credits, subscriptions, paid
signatures or account purchase is authorized. If the account would require
payment/upgrade or an incompatible charge, stop before it. No private credential
or native assertion is printed, committed or included in public evidence.

## Failure and cleanup

The temporary local encryption-envelope key is removed after handoff, timeout
or failure. An independent database watchdog expires authorization; no provider
policy needs revoking because none is created. Original unknown history and the
expired window remain immutable. Uncertain provider/commit results are held for
original-result inspection; never redispatch or create a substitute wallet.

Before migration73, recovery may restore the original schema72 API only if its
unchanged state is proven. After migration73, recovery uses the tested schema73
image; no schema72 executable is started on schema73. Backup failure, image
drift, unexpected rows/authority or unavailable proof stops the rollout.

No production change, Git push, funding, gas spend, transaction signing,
private-key export, recovery privilege, broadcast, live billing, mainnet or
reusable provider creation credential/permission is authorized.

Execution requires an explicit founder decision bound to this exact request's
SHA-256 and the sealed artifact. The previous full workflow approval remains
the objective; it cannot substitute for this changed one-window policy decision.
