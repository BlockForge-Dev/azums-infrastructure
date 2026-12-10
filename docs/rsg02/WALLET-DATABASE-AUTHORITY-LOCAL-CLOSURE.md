# Wallet foundation: source-bound local acceptance

Source `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a` binds 874 inputs. The original real wallet remains held; these results do not create a wallet or resolve its provider outcome.

## Executed Windows checks

All nine final stages passed without source changes: 292 default Rust tests, strict Clippy, normal-build feature separation, native route contracts, 14 device-helper tests, the actual executable build, 71 separated-role storage checks, 20 executable startup/database-authority checks and isolated native financial workflows under the real restricted runtime login.

The financial witness is `2c0dbb3c48a0`; it explicitly verifies `native_financial_workflows_under_restricted_runtime=true`. Its TEST_USDT, simulated signing/providers and isolated receiver are local test instruments, not genuine Tether/provider acceptance. The ordinary receipt verifier rejects the test asset. Five default special harness exclusions remain disclosed, with the commercial financial harness executed separately. No new scalability, soak or full RSG-01 recertification is claimed.

## Linux artifact and final packet

Linux workspace tests passed the same 292 cases; they are not 292 additional unique tests. The normal build excludes local-lab. The Linux image is exported with every OCI blob verified. Image manifest `sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b` binds the exact source and checkpoint. Actual-image startup/permission checks passed all 20 cases, including actual HTTP readiness from within the API network namespace. The actual Linux executable hash was checked against the exported archive. The same 20-case harness passed on Windows. [Source-bound final manifest](wallet-database-authority-local-manifest.json); [sealed evidence packet](../../evidence/reliability/RSG-02/2026-11-22/wallet-database-authority-3658a04bb63d-final/manifest.json). These are scoped local passes, not deployment authorization.

The same exported image also passed restricted migration 45 to 68 on an isolated restore of the previously approved encrypted actual staging backup. Every pre-existing column value across all 171 tables and prior migration checksums was unchanged. It used a disposable identity key, so historical account decryption was not tested. No new data export or VPS session was needed. A fresh quiesced backup is still required before live DDL.

## Retained failures

The first executable preflight failed because its readiness probe used `/health` instead of the actual `/health/ready`; the corrected probe passed and the final run repeated it. An earlier otherwise successful Rust run was rejected because source changed during compilation. A checkpoint secret scan rejected a hardcoded disposable fixture password; the helper now uses a generated container password and the scanner was not weakened. Two obsolete Linux builds were canceled after permission-scope corrections. Those runs remain preserved and are not acceptance evidence for this source. The export verifier initially assumed Docker would identify an image by its configuration digest. The measured containerd store uses the OCI manifest digest. The verifier now checks the exact manifest/configuration identities, runtime configuration and uncompressed layer IDs, and revalidated the preserved archive without changing the application source. The first actual-image run passed its permission denials and logged API startup, but failed its host-port readiness probe on an internal-only Docker bridge. The probe was moved into the API network namespace using a pinned local Node image and actual HTTP; isolation was retained and no health response was mocked. That failed run is preserved; the corrected complete run passed all 20 checks.

## Real staging and approval boundary

The one approved read-only session completed at 11:10:57 UTC on 22 November. All 45 deployed migration checksums matched. Staging still used the old administrator login; the original guard remained unknown, closed, reserved once, with no stored activity/child identifiers. The current Lovable frontend image and PostgreSQL service were identified for preservation. No role/schema/service was changed and no provider was queried by that recheck.

The evidence policy was separately approved. [The proposed rollout](STAGING-WALLET-ROLLOUT-PLAN.md) still needs its own execution approval covering staging maintenance, an encrypted actual-data backup/private local restore, exact tested image and forward migration. Provider evidence, an append-only case disposition, a fresh candidate, customer-owned passkey and native device approval are later separately controlled actions. No support email is needed.

Local database-role checks do not protect against host root or the legacy database administrator; they separate ordinary service authority from private operator/migration authority. They also do not replace existing tenant, signing, finality or financial checks.

## Verdicts

Executed local wallet foundation: **PASS**. Restricted-runtime financial correctness: **PASS for executed isolated scenarios**. Wallet-review concurrency: **PASS for 71 storage checks**. Actual image/migration/startup: **PASS**. Previously approved backup clone upgrade: **PASS**, 171 original tables preserved. Four offline API-spec tests and seven offline backup-guard tests passed.

Scalability and long-run stability: **not rerun in this change**; previous evidence is preserved without recertification. Fresh genuine-provider wallet ownership: **not executed**. Hosted wallet activation: **held**. Full RSG-02: **incomplete**. Production readiness: **not accepted**.

No live schema/role/service mutation, new real provider call, real wallet creation, push or deployment occurred. The separately approved read-only staging session is recorded independently from these local tests. Evidence files are read-only and hash-indexed; no independent auditor or external immutable storage is claimed.
