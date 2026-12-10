# Browser-key wallet staging release controls

These are fresh schema76 controls. Historical source68-74 rollout wrappers and their consumed authorization/session budgets are not reused. Every command is inert unless explicitly executed; importing a module makes no network or deployment call. The root agent coordinates the current user-authorized host transport and actual service replacement.

The reusable controls retain the three operational repairs proven during the source `e6216b57f935d2d2255701d4ad160652159857b59f309052edb5d9354a339a81` rollout. Migration installation reads the reviewed SQL as exact UTF-8 bytes before comparing it with the source-bound statement. Local restored snapshots explicitly serialize timestamps in UTC while retaining exact table, journal and sequence equality. `image_identity.py` verifies every Docker-save layer, the raw image config digest, the loaded runtime configuration and root filesystem, then re-exports the actual immutable Docker image ID to verify its config bytes. Docker's image ID and config digest are recorded separately. These changes apply to future control captures; they do not alter the deployed application or its immutable evidence packet.

## Local source and dependency preparation

```powershell
python docs/rsg02/proposals/browser-wallet-rollout/check_controls.py
python -m unittest discover -s docs/rsg02/proposals/browser-wallet-rollout -p test_operational_repairs.py -v
python docs/rsg02/proposals/browser-wallet-rollout/capture.py --execute
python docs/rsg02/proposals/browser-wallet-rollout/archive.py source --execute --folder <new-release-folder>
python docs/rsg02/proposals/browser-wallet-rollout/frontend.py <new-release-folder> --execute --compile-only
python docs/rsg02/proposals/browser-wallet-rollout/archive.py vendor --execute
```

Capture waits for all 76 migrations and their registration, freezes the full Cargo workspace (including API/worker/apps), SDK, web source/config/public/Bun lock, contract/SQL files, literal Rust includes and these packaging controls. It creates a private Git index solely for the existing secret scanner; it neither commits nor touches the main checkout's Git state. `manifest.json` binds every captured file. Unknown/missing inputs, links, a changed source or failed secret scan stop packaging. Frontend compilation uses a separate working copy; its actual existing dependency-cache provenance is recorded without claiming a clean install or independent transitive integrity certification.

Vendor preparation selects every public registry package from the current Cargo.lock, matches name/version/package checksum and verifies all files against the existing Cargo-generated per-file descriptors. It makes no registry call. The archive includes only those public package files and its hash manifest. Public upstream crypto test vectors are not customer keys. This is reuse of the retained public vendor, not an independent package redownload.

## Transfer framing

Use the established pinned SSH binary-stdin transport with `receive_extract.py`. The reviewed remote namespace must explicitly call `receive()`. Send one JSON header line followed by exactly `archive_bytes` binary bytes, then close stdin:

```json
{"action":"receive_vendor","archive_sha256":"<64 hex>","archive_bytes":123,"file_count":456}
```

`receive_source` and `receive_frontend` additionally require `source_fingerprint`. Header size is capped at 16KiB, compressed/raw archive at 512MiB, uncompressed contents at 2GiB, member count at 120000 and execution at 180 seconds. Paths, links, devices, duplicate members, byte counts and hashes are checked before acceptance. New incoming directories are exclusive under `/opt/azums/rsg02/browser-wallet-rollout/incoming`; existing attempts are preserved. Verified source moves only into the new full-fingerprint directory. No script replaces existing service or credential files. Frontend archives contain `artifact.json`, compiled output and two credential-free presentation helpers.

If the binary stdin transport fails, inspect the retained incoming metadata first. A pinned SCP/SFTP upload to a new owned `/incoming/<new>/payload.tar.gz` can use `receive_existing(spec, Path(path))` from the same receiver. It checks the existing byte count/SHA and the identical safe extraction/per-file manifest rules, writes new append-only result/unpack names and never retransmits stdin. Its CLI form accepts `--existing-file` and structured JSON in `--spec-json`. A failed or partial upload is not reported accepted.

## Candidate-only Linux fallback

The read-only local Docker probe timed out. The only already-running WSL distribution was docker-desktop; its Docker CLI is an unsupported stub and no Rust/Cargo toolchain was found. Nothing was restarted. The earlier source74 Linux proof actually used Docker buildx/load; its use of the word native did not establish an independent WSL compiler.

The current user request authorizes necessary bounded anonymous downloads of immutable official build images, without purchasing anything. Inspect cached images first. If Rust is absent:

```sh
python3 remote_candidate.py --execute --folder /opt/azums/rsg02/browser-wallet-rollout/cache-<unique> --cache-public-images
```

Only the pinned official Rust image can be downloaded by that CLI action: at most 600 seconds per attempt, with an 8GiB storage floor, a fresh anonymous Docker config and no automatic retry. A timed-out client does not certify daemon-side completion; read back cache state before another attempt. No provider credentials, registry login or paid service is used.

```sh
python3 remote_candidate.py --execute --folder <full-fingerprint-directory> --vendor <verified-public-vendor-directory> --runtime-base <reviewed-immutable-source74-API-image-ID>
```

Compilation and unit tests run in a new labelled Rust container: network none, read-only source/vendor, dedicated writable target, UID10001, no capabilities, one CPU, 3GiB RAM/swap cap, 256 PIDs and 2400 seconds. No existing target cache is modified. The only host-side mutation is creation of candidate files/images and cleanup of owned containers. The existing immutable source74 API filesystem can provide the already-reviewed Linux runtime base; the new verified x86_64 ELF is the final binary layer. Portable Docker-save assembly creates a fresh scrubbed schema76 runtime config and a separate closed recovery image, then verifies actual loaded image IDs. No BuildKit compile is needed on the staging daemon. All external-effect flags default false; recovery also requires the host service specification to omit provider/privileged mounts and keep flags false.

## Actual Linux and forward-compatibility acceptance

```sh
python3 runtime_linux.py --execute --folder <candidate> --image <loaded76API-ID> --closed <loaded76closed-ID>
```

This creates only new labelled containers and an internal fixture network. It applies schema74 to a new fixture, runs the actual image's separate migrator to76, combines the base/runtime/oneoff grants in one transaction and checks old column values plus the migration prefix. It verifies the runtime's SELECT-only oneoff access, rejection of leaked INSERT/column UPDATE grants, refusal of DBA/migrator/operator identities by the ordinary server, and actual HTTP readiness for both candidate and closed recovery images. The database/API containers together are bounded to one CPU and 1280MiB RAM. Provider configuration is absent. Cleanup verifies ownership labels before removing only its own containers/network.

`--actual-staging-copy` additionally performs the same checks on a new isolated logical copy of the exact known staging PostgreSQL container. It uses a read-only pg_dump stream directly into the owned fixture; it makes no live record write and creates no plaintext dump file. This copies real staging personal/financial records inside the private isolated fixture and therefore must be part of the root's reviewed execution scope. It does not replace the fresh durable encrypted backup needed before live DDL. Raw private fixture logs must not be published.

For the compiled frontend, use the verified context returned by `receive_frontend`:

```sh
python3 remote_frontend.py --execute --folder <candidate> --context <verified-incoming-frontend-context> --base-image <reviewed-immutable-current-web-image-ID>
```

This overlays the compiled presentation on an immutable Node filesystem base, hides obsolete output/tools using opaque whiteouts, supplies a fresh credential-free non-root config and loads a new image. A network-none labelled container executes the existing real Linux SSR/CSP/Host/cookie-stripping/asset smoke. No website service is changed until that proof passes. The old frontend images remain available for presentation rollback.

## Atomic migration, encrypted restore and bounded rollout

`migration_sql.atomic_upgrade(frozen_source)` is the only live DDL batch. It verifies the exact source74 SQLx checksum prefix and a separate non-inheriting migrator principal, takes SQLx's database-specific advisory lock, changes to the owner with `SET LOCAL ROLE`, applies the exact registered75/76 bytes and SHA384 journal records, applies all reviewed grants and commits once. PostgreSQL transaction/statement/lock timeouts bound uncertainty. Both `runtime_linux.py` and `deploy_remote.py` execute these same bytes. Local native PostgreSQL tests prove rollback directly to74 after a failure inserted after both migrations/grants; no intermediate75 commit is permitted.

After both actual-data Linux API/closed-image proof and the real Linux frontend smoke pass, the root runs these commands through its pinned transport. Controls never contain an SSH client:

```sh
python3 <frozen-controls>/deploy_remote.py --execute --action prepare --folder <candidate> --build-proof <backend/result.json> --runtime-proof <actual-copy-runtime/result.json> --ui-proof <frontend-linux/result.json>
python3 <frozen-controls>/deploy_remote.py --execute --action quiesce-export --plan <new-plan.json>
```

`prepare` records donor specification hashes, tested immutable image IDs, existing identities/static IPs and untouched container metadata in a new private plan. `quiesce-export` is one-use: it starts an acknowledged detached deadline watchdog, stops only the staging API, refuses other active transactions without killing them, and streams one bounded read-only custom PostgreSQL dump to stdout. It never writes a plaintext archive. The maintenance window is at most900 seconds; dump limit256MiB/150 seconds. All builds must finish before this window starts.

The root must fetch the private `<plan-folder>/before.json` and call `local_backup.capture_process(owned_transport_process, new_private_local_folder, before_document)`. That adapter encrypts the stream with AES-GCM, wraps its key using current-user Windows DPAPI, fully authenticates before restore, restores into a new loopback-only native PostgreSQL cluster, compares all old row projections/full journal/sequence state and stops only its owned cluster. The transport has a180-second ceiling and native restore a separate300-second ceiling. It writes `backup-receipt.json`; no key or plaintext dump belongs in Git, chat or stdout. A complete root record must retain this private receipt, archive and DPAPI envelope.

Only after that receipt passes may root upload the non-secret receipt into the private plan area and run:

```sh
python3 <frozen-controls>/deploy_remote.py --execute --action install --plan <plan.json> --backup-receipt <verified-flat-receipt.json>
```

The controller binds the receipt to the exact quiesced source snapshot and dump, rechecks source/roles/untouched services, applies the atomic migration as `azums_staging_migrator`, verifies old data before reopening admissions and replaces only API/web/presentation. It preserves database/identity files, static addresses, Lovable commands and existing resource/security limits. It enables customer browser registration only. Financial dispatch, Paystack, fixtures and fault injection remain closed. All workers remain stopped. No provider credential is mounted by the core rollout.

Caught failures immediately select a source-bound recovery. The independent watchdog stops admissions at the hard deadline, waits for the bounded atomic transaction and chooses recovery from the committed journal: exact74 can restart original74; exact76 can start only the tested closed76 image. Any other journal or failed state preservation leaves the API stopped. It cannot select a74 image after76 commits. A hard deadline may require up to the bounded120-second transaction plus recovery time to finish; the API is stopped immediately at expiry. Production/PostgreSQL/paused-worker identities must remain unchanged.

`readonly_reader_spec.py` is a separate pure post-acceptance option. It is never automatically applied. It requires an accepted canonical oneoff/customer-only ownership/account check plus fresh independent Turnkey identity, complete policy pagination with zero ALLOW creation/signing/export policies, and verified Devnet/Base Sepolia RPC identities. It adds only the existing Turnkey/Alchemy read-only configuration mounts and their two setting-path environment variables to the same reviewed76 API image. Closed recovery always retains only the original three mounts. The root must independently validate the evidence before execution; a caller-provided Boolean is not provider certification.

## Live execution remains separate

These controls do not connect DNS, reload Caddy, modify the firewall, create provider permissions, create a wallet, run mail/payment/indexing workers, push Git or touch production. Fresh staging inventory must bind the actual API/web/presentation images, schema74 checksum prefix, identities, IPs, mounts and old wallet history. Before live migration, quiesce staging admissions, take a fresh encrypted backup and pass actual-data forward compatibility. Apply migration75/76 with the separate migrator; never bootstrap/rotate already-existing database roles blindly. Replace only the tested API/web/presentation services while preserving session encryption/origin and worker pauses. A schema74 image is not a schema76 rollback candidate. Actual customer enrollment then uses the separately implemented one-off provider path, with no reusable creation authority in the ordinary API.
