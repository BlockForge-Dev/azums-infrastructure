# Executed backup, restore and local deployment checks

22 November 2026. Application source remains `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 accepted files), build checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`. Candidate backend image `sha256:7c803a0eeef07b0313a3ed7c2da932dc3d40993ed32a672ec29bfdcc749626e2`; its archive digest remains in the historical [release manifest](release-manifest.json). No application code, live financial row, service, account grant, DNS record or deployed image was changed.

## Actual staging export and isolated restore: PASS for executed scope

The founder answered "use the recommended" to the explicit encrypted staging export/local restore approval (`call_32c115d7f8c84b5b9feb0da48942ced5`). One pinned SSH session exported only the staging database using pg_dump, with source read-only settings and bounded lock/statement timeouts. No production database, customer private key or server identity/provider settings file was exported. PostgreSQL may record normal connection/read/access metadata.

- Operation `staging-backup-f708bb0be9`, private validation under `.local/rsg02/20261121T222247Z-5e023960/`.
- Plaintext stream: **1,180,436 bytes**, encrypted directly without writing a plaintext dump to disk.
- AES-256-GCM encrypted archive SHA-256: `d388b39c2bb795860688c2c976e895de8b685790e3c68edc3a59bc2cb45173f0`.
- Key protected using Windows DPAPI CurrentUser, stored in a separately access-controlled private vault directory. This is not independent/offline custody or protection against the logged-in profile being compromised.
- Full authentication precedes any plaintext delivery to pg_restore. Local tests reject corruption, truncation and the wrong key before restoring any bytes; export length is bounded.
- Restored **171 public tables**. Restored database size **19,076,787 bytes**. Complete export/authentication/restore/digest/cleanup sequence **73.765 seconds**; this is not isolated SQL restore time or a production RTO.
- Disposable PostgreSQL 17: no networking or published ports, one CPU, 1 GiB RAM, 2 GiB data tmpfs, no application/worker/provider settings. The exact labelled container is stopped/removed afterward.
- Provider requests and real funds: **zero** for this backup/restore operation. Expected incremental provider cost $0; existing host/local resources only.

The archive contains actual staging personal/financial records and remains private, together with its protected key. Public evidence contains hashes/aggregate results, never the encrypted database itself, key, customer rows or per-customer records. A pg_dump-consistent snapshot was restored; no simultaneous live-source row-digest snapshot was captured, so exact equality to a later, changing VPS database is not claimed.

Command: `python tools/rsg02_encrypted_backup.py .local/rsg02/20261121T222247Z-5e023960 --execute --approval-reference <the recorded approval>`. This is historical execution evidence, **not** permission for another export. Earlier local-only proof `local-backup-proof-714070d092` restored all **214** tables and sequence hashes from the accepted synthetic financial backup in **59.840 seconds**, with zero VPS/provider access.

## Actual-data clone migration: PASS for executed scope

Operation `actual-clone-upgrade-5acdd64432`, **90.647 seconds**. Command: `python tools/rsg02_actual_clone_upgrade.py .local/rsg02/20261121T222247Z-5e023960`.

The already approved staging archive was restored into another disposable local database. The exact candidate image applied **45 to 66 migrations**, producing **214 public tables**, and returned database readiness. All original columns/row counts/content digests for the original **171 tables** matched the pre-upgrade restore; original migration history versions 1-45 also matched. Added migration-journal rows and new columns/tables were handled explicitly rather than relabelled as unchanged. The live VPS schema is still at the observed prefix; no live migration occurred.

The API shared the network-disabled database namespace; no provider credential or worker was mounted/started. One disposable identity key was used only for clone startup. This proves migration/data preservation for this snapshot; **historical account decryption, customer login, old-image rollback and hosted fault recovery remain unverified**. Do not replace the real server identity key with the clone key.

## Restricted-role capability probes: PASS for named denials; startup BLOCKED

Operation `runtime-role-proof-5a94f0b60d`, **166.572 seconds**, using only the accepted synthetic financial backup. Command: `python tools/rsg02_runtime_role_probe.py .local/rsg02/20261121T222247Z-5e023960`.

A separate LOGIN/session principal without superuser/create-role/create-database/bypass-RLS/replication authority could read and execute a nonmutating update. Nine negative capability probes denied schema creation, self-superuser, role creation, owner-role assumption, disabling financial triggers, replication-role bypass, financial TRUNCATE, migration-journal deletion and signed-receipt deletion. All **214** original table and sequence hashes remained unchanged; no public SECURITY DEFINER function was present in that fixture.

Important blocker: SQLx's existing-table migration-journal ensure statement requires schema CREATE permission and failed for this role. Current `azums_platform::connect` always calls the migrator. **Do not switch the staging credential to the lab role.** Split migration execution from strict read-only history validation/startup, then run the full application financial/recovery suite under the intended role before deployment. These probes do not prove runtime tenant isolation or complete application compatibility. [Lab-only SQL](../../infra/rsg02/runtime-role.local-probe.sql) refuses other database names and is not a staging grant script.

## Resource model: PASS for local configuration; capacity NOT TESTED

Operation `resource-config-0450320cb1`. Command: `python tools/rsg02_resource_config_check.py .local/rsg02/20261121T222247Z-5e023960`.

Compose parsed the actual base/overlay files with synthetic environment substitutions and no real secret-file reads. Seven services retain their images, environment, networking, mounts, capabilities and non-PostgreSQL commands; changes are limited to declared CPU/RAM/PID/log ceilings and PostgreSQL connection/memory tuning. Service RAM ceilings total **3,648 MiB**, CPU ceilings **3.05 cores**, sharing the measured two-core host. Ceilings are not reservations; production headroom, connection demand, workload performance and restart behavior remain unaccepted. Nothing was applied.

## Failures retained

The initial synthetic restore stopped on a five-second local Docker readiness timeout (`local-backup-proof-211cbd77a3`); encryption/negative crypto checks had passed. Readiness now tolerates bounded local startup delays within the total deadline; the successful rerun is separate evidence. Two initial resource-check assertions mishandled Compose's serialized byte-limit strings; integer normalization corrected the checker without changing the resource policy. The first actual-data clone startup test used an invalid empty pilot-recipient configuration (`actual-clone-upgrade-dc8d5acb86`); it failed closed. Its corrected local-only recipient is at `example.invalid`, with no mailer or SMTP credential. Failed runs and successful results remain distinct.

Remaining gates: recurring encrypted backup/key retention and alerts; historical record decryption and customer access; old image/schema compatibility; runtime-role startup repair/full regression; authenticated staff ingress; SSH/origin filtering; approved resource deployment; genuine providers/customer authority; hosted failure/capacity acceptance. No production readiness follows from these passes.
