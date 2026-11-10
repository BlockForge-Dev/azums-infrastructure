# Local build, run and rollback (M06 foundation / M07 identity)

Prerequisites: Rust 1.94.1 with rustfmt/Clippy, Python 3, Git, Docker Engine and Compose. Commands below run from the repository root. This is a local/simulated deployment runbook, not a production deployment authorization.

## Clean setup

```text
python tools/bootstrap_local.py
docker compose build api
docker compose up -d
python tools/check_m06.py
docker compose run --rm simulator
```

The API listens only on host loopback at `http://127.0.0.1:18080`. PostgreSQL listens on host loopback port 55432. Docker-network services use the internal ports 8080 and 5432. Existing development services on other projects are not touched.

Open `http://127.0.0.1:18080/` for the M07 dashboard; follow the [sandbox quickstart](m07-quickstart.md) for email-fixture verification and MFA. `/v1/system` reports scope and `/health/ready` reports database/worker readiness. Readiness requires both PostgreSQL and a worker heartbeat no older than 15 seconds; liveness only checks the API process.

Bootstrap generates independent random local database and operator API credentials, plus the M07 identity encryption key, under ignored `.local/secrets`. It preserves existing files and never prints values. Local files are a development convenience, not a hosted secret manager. Do not add production credentials to this directory or to the repository.

On Unix, the host secret directory is private (0700), while its individual files are read-only and readable by the non-root container through Compose's file bind mounts. Windows host access follows the workstation's directory ACLs; POSIX mode bits alone do not establish Windows ACL isolation.

The black-box checker deliberately restarts this project's worker via a simulated crash and stops/starts this project's PostgreSQL service. It restores PostgreSQL in a finally block. Do not use this checker against production. Check results describe simulated diagnostic jobs only.

## Network-restricted build

If dependencies are already cached locally, prepare an ignored vendor snapshot and build with the offline override:

```text
cargo vendor --offline --locked .local/vendor
docker compose -f compose.yaml -f infra/compose.offline.yaml build api
docker compose up -d --pull never --no-build
python tools/check_m06.py
```

This requires the pinned base images to be present. The offline override changes only dependency acquisition, using the same source, lockfile and compiler; its vendor directory is excluded from Git. No global Cargo or Docker network configuration is modified. The local verification environment used a digest-pinned cached PostgreSQL 17.11 image.

Use a fresh vendor directory after changing dependencies. Set `AZUMS_VENDOR_DIRECTORY` to that relative path when using the offline override (for example `.local/vendor-m07`). Do not edit vendored checksums to work around a stale build context.

The offline Dockerfile also accepts `BUILD_BASE` for a local build-stage cache produced from this same project and pinned compiler. The default remains the pinned Rust base image; no prior Azums implementation is imported. The simulator disables HTTP proxies because its only supported destinations are the local API and the internal Compose service.

## Native development on Windows

Start PostgreSQL with `docker compose up -d postgres`, then set file paths in each terminal (no secret values in command history):

```powershell
$env:AZUMS_ENV = 'local'
$env:AZUMS_DATABASE_URL_FILE = Join-Path $PWD '.local/secrets/database_url_host'
$env:AZUMS_SANDBOX_TOKEN_FILE = Join-Path $PWD '.local/secrets/sandbox_token'
$env:AZUMS_IDENTITY_KEY_FILE = Join-Path $PWD '.local/secrets/identity_key'
$env:AZUMS_API_BIND = '127.0.0.1:18080'
$env:AZUMS_FAULTS_ENABLED = 'false'
```

Run `cargo run -p azums-api` and `cargo run -p azums-worker` in separate terminals. Run `cargo run -p azums-simulator` with the token-file variable set. The native worker is not supervised: fault-injected process crashes require restart, whereas Compose applies its bounded restart policy.

## Verification

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python tools/secret_scan.py
cargo audit
```

`cargo audit` uses cargo-audit 0.22.2 and requires a current advisory database; an offline or stale database is not a fresh vulnerability result. CI performs the checks in `.github/workflows/ci.yml`; authoring that file is distinct from obtaining a successful hosted run.

## Stop, deploy and rollback

Stop the local stack with `docker compose down`. This preserves the PostgreSQL volume and secrets. Do not use `down -v` unless data deletion is explicitly intended.

For an application-only candidate, choose a unique local tag using `AZUMS_IMAGE_TAG`, build `api`, and start `api worker`. Keep the previous image tag. Restore an earlier image only if it supports every already-applied migration. M07 adds migration 2: the M06 binary must not be restarted against this upgraded database. Use a compatible image, or restore the pre-M07 backup into a separate database and explicitly select that isolated environment. Never reset the current volume as a rollback shortcut. See [M07 migration boundaries](m07.md#migration-and-local-operations).

The local smoke suite checks database restart persistence. It is not a backup restore, measured RPO/RTO or production DR exercise. Those remain M22 acceptance.

## Incident checks

- Readiness 503 / `database_unavailable`: inspect this project's PostgreSQL health and restart only that service if appropriate. Never reset its data to clear an error.
- `worker_unavailable`: inspect the worker's state and restart policy. Claimed diagnostic tasks can recover after a five-second lease; terminal unknown jobs remain unknown.
- `http_server_error`: correlate its request ID with the caller's response header. Do not request full authorization headers or private keys for debugging.
- `simulated_worker_crash`: expected only during enabled local fault scenarios. The diagnostic suite verifies subsequent recovery.
- Structured `alert=true` events are available to a future log/alert backend. No external pager is provisioned by M06.
