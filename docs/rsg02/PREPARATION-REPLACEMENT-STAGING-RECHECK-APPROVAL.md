# One read-only staging baseline check for the tested preparation repair

**Prepared for separate approval; not authorized by the local repair decision.**

The [local repair passed](PREPARATION-REPLACEMENT-LOCAL-RESULTS.md). Its Linux
release is being prepared locally. Before designing a hosted schema-68-to-69
rollout, verify that staging still matches the last accepted deployment and that
the unused preparation has not acquired an enrollment or possible creation effect.

## Exact scope and bounds

- One pinned SSH connection to the existing Hostinger staging account, at most
  180 seconds. Expected additional provider/infrastructure charge: **$0**.
- Inspect the exact seven `azums-staging` containers' project/service labels,
  running state, image IDs and whether the API mounts a manual scope or privileged
  settings. No secret-file content or environment values are returned.
- Execute two read-only PostgreSQL metadata queries. `statement_timeout=5s` and
  `lock_timeout=2s`; inspect successful schema count/revision, the original closed
  unknown guard/count, the expired prior continuation, counts of that candidate's
  enrollments/guards and founder wallets, existence of the replacement table,
  restricted role flags/INSERT privilege and the prior accepted disposition count.
- Prior candidate: `ca25da64-0a28-4d4c-91d6-fcd2b32d3670`; approval:
  `9b09c17c-2917-4a42-9f94-0e66b80e374a`. Original:
  `f1577464-b68b-43c1-abc2-da162d1b7f17`. Only founder tenant
  `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8` is counted.
- Expected backend image is `sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b`
  at schema 68; expected Lovable UI image is
  `sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0`.
  Financial/indexer/mailer workers must be paused. Unexpected state produces a
  hold, not corrective action.

No retries, anonymous HTTPS checks, provider API calls, provider keys, database
writes, backup exports, configuration edits, image uploads, restarts, deployment,
wallet creation, passkey prompts, signing, funds, email or production changes.
Nine bounded local-host commands maximum: seven Docker inspections and two SQL
queries. Only sanitized metadata and transport digests are retained locally.

## Reviewed controls and evidence

- [Controller](proposals/staging-wallet-rollout/replacement_recheck.py):
  SHA-256 `d46d0cb27f46ec10b3efb530fd49172aaab0b0c55e6fef15cf5639c29ad79864`.
- [Read-only remote program](proposals/staging-wallet-rollout/replacement_recheck_remote.py):
  SHA-256 `e31faf49ff4aea993617ee03afd28deeccdfdb840a59a953065f58d959cae1b9`.
- Local repair source/compile fingerprint:
  `26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702`.
- Sealed local repair index:
  `e0b5720a0855c51501bc6d4b560da3298b028b32a8e9c500ee73022e12f8a3d3`.
- Five offline inventory tests pass: inert default, missing approval, write refusal,
  read-only SQL deadlines and wrong-project refusal. These are not live inventory.

RSG-02 explicitly separates engineering from live infrastructure/provider approval.
The prior three-session enrollment allowance has expired; its unused numeric slot
cannot authorize this fresh check. This request grants no subsequent rollout or
provider-usage allowance.
