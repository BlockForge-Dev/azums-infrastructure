# Approval request: staging wallet foundation only

Status: **PROPOSED, NOT AUTHORIZED**. Do not execute until the final local manifest and image/runtime checks pass and the founder approves this exact scope. The policy-only approval and consumed read-only approval do not cover these mutations.

## Purpose and exact candidate

Apply the locally tested separation of ordinary service, migration and private wallet-review authority to staging. This is a prerequisite for later wallet reconciliation; it does not activate or create a wallet.

- Source: `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a` (874 inputs).
- Isolated checkpoint: `ee0e5765815ec10f356acbd167d21c8e586fe11b` (no remote configured; no root-repository commit or push).
- Tested Linux/amd64 image manifest: `sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b`.
- Private OCI artifact: 40,828,928 bytes, SHA-256 `3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02`.
- Executable SHA-256: `9aab32cc94d775586e561b47283a6671de3683d2dc26a71f4b33be8e1601c137`.
- [Exact SQL and service-spec identities](staging-wallet-rollout-inputs.json); [ordered plan and stop conditions](STAGING-WALLET-ROLLOUT-PLAN.md); [local acceptance](WALLET-DATABASE-AUTHORITY-LOCAL-CLOSURE.md).

## Bounded actions requested

One staging-only foundation rollout on the already pinned Hostinger SSH identity. At most three pinned SSH sessions, an overall 45-minute limit and a staging API maintenance window of at most 30 minutes. Expected incremental provider cost: **$0**; no new purchase or provider request. Existing hosting, disk and network allowances are used. Stop rather than expanding this scope if a limit is reached.

1. Recheck the staging project, exact old images, schema-45 checksum prefix, database binding, mounts, network identities, original closed unknown guard/count and in-flight financial work. A drift or unresolved in-flight dispatch blocks mutation. Do not kill unknown DB sessions.
2. Gracefully stop only staging API/payment-worker/native-observer/mailer admissions and processes. Keep its existing PostgreSQL and Lovable presentation/web services. Verify old service DB sessions drain. No production service is stopped.
3. Export one fresh quiesced staging logical backup directly to authenticated encryption in protected private Windows storage, maximum **256 MiB / 180 seconds**, with the encryption key protected separately for the current user. Use the reviewed [source-bound adapter](proposals/staging-wallet-rollout/backup_adapter.py): its default only prints scope; execution requires the final packet hash, a new approval reference and an exclusive durable single-attempt receipt. It refuses running staging workers, non-drained DB sessions, guard or target drift, and does not retry. Seven offline target/quiescence tests passed. This explicitly copies staging personal/financial records locally. No plaintext dump, key or customer record is returned in chat or committed. Perform an isolated local restore, at most 15 minutes, with 1 CPU / 1 GiB RAM / 2 GiB database tmpfs. Verify the exact new image can perform the restricted 45-to-68 migration on that disposable clone and preserve every pre-existing column value before live DDL. A failed or timed-out copy/restore/clone check stops the rollout.
4. Upload only the hash-verified OCI artifact and bounded reviewed SQL/control files (maximum 2 MiB additional control data) into a private new staging rollout directory. Verify hashes and imported image/config identity on the host. No image registry publication, Git push, source replacement or package installation.
5. Run the transactional role bootstrap, privately generate credentials for `azums_staging_runtime`, `azums_staging_migrator` and `azums_staging_wallet_operator`, execute the explicit restricted `database-migrate` command from 45 to 68, and apply the two exact grant/allowlist files in one transaction. `azums_staging_owner` stays NOLOGIN. Passwords must not appear in command arguments, normal logs, output or repository files. Preserve the existing identity-encryption key and all original financial/wallet records. The legacy administrator's cluster-wide flags are unchanged.
6. Replace only the staging API with the exact tested image and ordinary runtime credential, preserving the existing frontend image, private network addresses/aliases and gateway bindings. The reviewed pure [service spec](proposals/staging-wallet-rollout/service_spec.py) permits only this API replacement and rejects target/identity/credential drift. Omit provider/payment credentials; keep financial dispatch, purchases and background provider work off. Do not mount migration or operator credentials into the API or a timeout worker.
7. Verify local readiness, actual DB principals, rejection of forbidden review/journal writes, unchanged original records and closed unknown guard/count, and preservation of frontend/PostgreSQL identities. Retain redacted evidence and remove task-owned temporary migration containers/mounts. No public/provider readiness or integration-status command is included.

## Expected end state and recovery

The staging API uses the restricted runtime and schema 68. The current Lovable UI, PostgreSQL data, identity key and gateway bindings are retained. Financial/indexer/mailer workers remain paused until a separately reviewed restart/provider allowance; staging mail deliveries therefore remain queued. This is maintenance/foundation acceptance, not a fully connected product demonstration.

Before live migration, stop/rollback may restore the previous configuration only without initiating new external work. After any schema migration commits, the old schema-45 image is not a valid recovery image. Use the tested schema-68 candidate with financial work closed; do not revert to administrator service credentials or perform down migrations. If safe forward startup cannot be verified within the maintenance limit, leave staging closed, preserve data and report the precise failure for a bounded recovery decision. No automatic actual-database restoration is authorized by this scope.

## Not included

No production change, DNS/TLS/gateway reload, firewall/SSH change, provider call, Turnkey disposition write, opening of a customer enrollment window, new provider permission, wallet creation, passkey prompt, signing, private-key export, recovery authority, gas sponsorship, broadcast, Paystack payment or fund movement. No support email. Fresh provider evidence and first genuine customer-owned unfunded creation require subsequent exact consent and native device approval.

RSG-02 requires separate external-action approval because the engineering assignment itself grants no live infrastructure or deployment authority. This request names the actual database copy, maintenance effect and permitted changes so approval can be specific.
