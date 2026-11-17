# Local build, run and rollback — V2 M11 signer adapter / M10 registry / M09 onboarding

Current operational recovery: see the [M32 guide](../v2/m32/README.md) and [M32 runbook](../v2/m32/runbook.md). M32 verified an isolated local snapshot restore and compatible activation; the earlier untested-restore statements below describe their historical milestone evidence. Hosted PITR, production RPO/RTO, provider failover and actual responders remain open.

Prerequisites: Rust 1.94.1 with rustfmt/Clippy, Python 3, Git, Docker Engine and Compose. Commands below run from the repository root. This is a local/simulated deployment runbook, not a production deployment authorization.

## Clean setup

```text
python tools/dev_stack.py up
python tools/dev_stack.py up --environment sandbox --no-build
python tools/check_v2_m08.py
python tools/check_v2_m09.py
```

Local API/lab/PostgreSQL bind loopback ports 18080/18081/55432. The independent sandbox uses 18090/18091/55442 and project `azums-v2-sandbox`. The local project remains `azums-m06` to preserve its existing volume. API/worker, fake signer/chain lab and the fixture indexer run from one non-root image. See [M08 scope and limitations](../v2/m08/README.md).

Open `http://127.0.0.1:18080/` for the dashboard or `http://127.0.0.1:18090/` for the separate sandbox. Follow the [identity quickstart](m07-quickstart.md) for MFA/key basics and [M09 onboarding guide](../v2/m09/README.md) for the business declaration, simulated review and sandbox-profile selection. `python tools/dev_fixture.py --environment sandbox mailbox your-address@example.test` retrieves a one-use sandbox fixture token privately. `/v1/system` reports scope and `/health/ready` reports database/worker readiness. Readiness requires PostgreSQL and a recent worker heartbeat; liveness only checks the API process.

Bootstrap generates independent random database/operator/lab credentials and identity encryption keys under ignored `.local/secrets` for local, or `.local/environments/sandbox/secrets` for sandbox. Existing files are preserved and values are never printed. Local files are a development convenience, not a hosted secret manager. Staging/production are not provisioned and fail closed at startup.

On Unix, the host secret directory is private (0700), while its individual files are read-only and readable by the non-root container through Compose's file bind mounts. Windows host access follows the workstation's directory ACLs; POSIX mode bits alone do not establish Windows ACL isolation.

The black-box checker deliberately restarts this project's worker via a simulated crash and stops/starts this project's PostgreSQL service. It restores PostgreSQL in a finally block. Do not use this checker against production. Check results describe simulated diagnostic jobs only.

## Network-restricted build

If dependencies are already cached locally, prepare an ignored vendor snapshot and build with the offline override:

```text
cargo vendor --offline --locked .local/vendor-m08
python tools/dev_stack.py up --offline --vendor-directory .local/vendor-m08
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

For an application-only candidate, build a unique tag with `python tools/dev_stack.py up --image <candidate-tag>`. Retain the previous compatible image. To return to it, use `python tools/dev_stack.py up --no-build --image <previous-compatible-tag>`. M09 adds migration 4: older M08/V1 binaries do not understand this database. Use an image supporting every applied migration, or restore a pre-upgrade archive into a separate database and explicitly select that isolated environment. The stack helper saves an archive and validates its catalog before activation; actual restoration is not certified. Never reset the current volume or rewrite migration checksums as a rollback shortcut.

The local smoke suite checks database restart persistence. It is not a backup restore, measured RPO/RTO or production DR exercise. Those remain M22 acceptance.

## Incident checks

- Readiness 503 / `database_unavailable`: inspect this project's PostgreSQL health and restart only that service if appropriate. Never reset its data to clear an error.
- `worker_unavailable`: inspect the worker's state and restart policy. Claimed diagnostic tasks can recover after a five-second lease; terminal unknown jobs remain unknown.
- `http_server_error`: correlate its request ID with the caller's response header. Do not request full authorization headers or private keys for debugging.
- `simulated_worker_crash`: expected only during enabled local fault scenarios. The diagnostic suite verifies subsequent recovery.
- Structured `alert=true` events are available to a future log/alert backend. No external pager is provisioned by M06.

M10 registry/source checks: `python tools/check_v2_m10.py` and `node tools/check_v2_m10_browser.cjs`; see [M10 guide](../v2/m10/README.md). Public issuer/metadata recheck is optional: `python tools/check_v2_m10_public_sources.py`. Migration 5 adds immutable local registry versions and tenant source reports. M09 images are incompatible with the migrated database. Use a compatible image or separately restored database; never rewrite applied checksums or delete the volume.


M11 local adapter: `python tools/check_v2_m11.py`, then `node tools/check_v2_m11_browser.cjs`. The stack now has seven services per physical environment, including an isolated signer fixture and its retained journal volume. Customer fixture approvals use `tools/signer_customer_fixture.py`; only its temporary CLI container mounts the customer protocol key. Do not publish this development Compose stack to the paid VPS. Hosted origin/TLS/secrets, mail/DNS, backups and real signer certification remain separate deployment work. Never commit or paste protocol private keys, provider tokens, root passwords or SSH private keys.

Migration 6 retains public signer bindings, immutable approval packages and protocol receipts. Images supporting only migration 5 cannot start against this database. Keep all earlier evidence and SQL bytes unchanged. The provider fixture journal is retained across restart; its recovery test does not certify complete backup restoration or independent customer custody.

M12 provisioning: `python tools/check_v2_m12.py`, then `node tools/check_v2_m12_browser.cjs`. Open **Customer wallets** in the existing console. A strict connected customer protocol binding is required. Migration 7 adds immutable request/customer mapping and dispatch state. M11 images cannot run against migration 7; keep previous migration bytes unchanged and restore into a separate database if an older schema is needed. The development provider journal format adds wallet records; do not downgrade its writer against the current journal.

`unknown_outcome` requires lookup of the original operation via **Reconcile** or `POST /v1/organizations/{org}/wallets/{wallet}/reconcile`. An expired dispatch lease is unknown and never automatically sent again. A missing provider record cannot prove failure. `cancelled_authorization` means a queued operation lost authority before dispatch and has zero create dispatches. Binding revocation does not erase historical provider receipts. No simulated wallet reference is a receiving address; live wallet provisioning/deposits remain pending provider/custody certification. Database archives alone do not preserve signer protocol keys and provider journals; complete restoration and hosted recovery remain unverified.

M13 attribution: `python tools/check_v2_m13.py`, then `node tools/check_v2_m13_browser.cjs`. Open **Deposit destinations**. Migration 8 adds immutable fixture mapping and observation tables; M12 binaries cannot run against this schema. Preserve all applied migration bytes and earlier evidence. Use a compatible image or a separately restored database for rollback; never delete the active database to downgrade. The fixture observation form records metadata only: no address, ATA, rent payment, deposit or ledger credit. Duplicate event IDs replay exact input or conflict on changes; mappings cannot be reassigned. A blocked/unfunded/rent-required fixture never becomes actual deposit evidence. Real chain-account readiness, provider custody, hosted deployment and restoration remain open.

M14 Solana replay: `python tools/check_v2_m14.py`, then `node tools/check_v2_m14_browser.cjs`; console **Solana indexer**. The existing indexer processes durable public fixture pages; pause/resume has its own control revision. Inspect page outcome before retrying. Keep the same original body/key for an exact retry; changed reuse conflicts. A rejected page leaves its data revision and checkpoint unchanged. Reorg retains orphaned observations; finalized fixture ancestry cannot be rewound. None of these labels certifies live-chain finality or financial credit.

Migration 9 adds retained stream/page/block/inclusion tables. M13 binaries are incompatible with this schema. All applied migration bytes are immutable: use a compatible image or an independently restored pre-activation database for rollback, never delete the active volume to downgrade. Activation retains catalog-checked local/sandbox archives; restoration and measured recovery remain untested. Live RPC transport/provider redundancy, signature/finality provenance, real receiving-address ownership and deposit attribution remain explicit M11-M14 acceptance gates.

M15 Base replay: `python tools/check_v2_m15.py`, then `node tools/check_v2_m15_browser.cjs`; console **Base USDC indexer**. Inspect retained rejected-page reasons for receipt/log/provider disagreement. Corrected inputs need a new key; exact retries keep the original input/key. Safe may reorg; finalized fixture ancestry is protected. Sender/nonce replacements describe included branch history only, never pending/dropped mempool certainty. No customer credit or live-chain verification is inferred.

Migration 10 adds five retained Base tables. M14 binaries cannot run against this schema; preserve exact migration bytes. Roll back with a compatible image or a separately restored archive, never by deleting active volumes or editing migration checksums. Both pre-activation archives are catalog-checked; full restoration remains untested. All fourteen local/sandbox services retain loopback development scope.

M16 collections: `python tools/check_v2_m16.py`, then `node tools/check_v2_m16_browser.cjs`; console **Collections & webhooks**. Register an immutable fixture destination against its watched source account. Unmatched/pending/conflict observations remain reviewable; rescan uses retained history, not an arrival-time cursor. Event type is `deposit.finalized_fixture` only; no ledger credit exists. Endpoint secrets are shown once and encrypted at rest. Keep the raw body for HMAC verification; retry preserves event ID/body and generates a new timestamp/MAC.

A timed-out delivery attempt is unknown and retryable under the receiver inbox deduplication contract. This differs from M12 wallet-create unknown outcomes: webhook retransmission is an event delivery, not another wallet creation or financial mutation. Retry cycles stop after five attempts, permanent 4xx stops after one, and replay starts a fresh cycle with unchanged event/body and retained attempts. A revoked creator/key or disabled endpoint yields `blocked_authority`; operator recovery must restore valid authority or configure a new endpoint rather than erase the hold. Revision checks reject stale controls/replay.

Migration 11 is additive but M15 binaries are incompatible with the applied schema. Preserve all migration bytes, active volumes and the encryption key. Both environments receive pre-activation archives with catalog checks; actual restoration is untested. Use a compatible image or separately restored database for rollback. The fixture receiver, its secret encryption root and its inbox share the host trust boundary. External receivers, financial idempotency, full elapsed-hour outage recovery, hosted deployment and independent review remain open.

M17 checkout: `python tools/check_v2_m17.py`, then `node tools/check_v2_m17_browser.cjs`; console **Checkout**. Reserve a fresh M16 collection with no retained incoming history. Quotes fix one asset/network/amount and the original merchant/asset metadata. Exact admission retries recover the same link and expiry. Never allocate older incoming history to a new order. Public `/checkout/<token>` is a minimal read-only view, not an authenticated merchant session, receiving address or payment authorization.

Late, partial, pending, wrong-asset and excess observations retain separate quantities and review states. The deadline uses the first retained fixture movement insertion clock, not chain time. `paid_fixture` never means a real verified payment, customer credit or merchant invoice settlement. Allocation projections may evolve; complete immutable state snapshots and signed hashes remain available through owned event detail. Rescan schedules retained matching only. Notification retry/replay keeps the same state event and cannot create an allocation or financial credit.

Migration 12 copies M16 webhook envelopes byte-for-byte, switches delivery foreign keys transactionally, adds checkout records and changes the default clock only for future movement insertions. Preserve migrations 1-12 exactly. M16 binaries are incompatible with migration 12. Catalog-checked archives are retained before both activations; actual restoration remains untested. Use a compatible image or a separately restored database, never delete active volumes or edit SQLx checksums. Live payer/address/QR, provider/finality, HTTPS/DNS/SMTP, external customer consumer and independent security acceptance remain open.

M18 payout sandbox: `python tools/check_v2_m18.py`, then `node tools/check_v2_m18_browser.cjs`; console **Payouts**. An owner/admin enables revisioned test controls; a human owner/admin/approver approves the exact template, then a separate customer helper returns a protocol-only signed envelope. No actual transaction is signed or broadcast. Unknown submissions retain the original identity and source reservation; **Look up original submission** is read-only and cannot queue a second dispatch. Never clear an unknown reservation or rewrite signed bytes to make recovery appear successful. Migration 13 is retained byte-for-byte; M17 binaries are incompatible. Both pre-activation archives are catalog checked, while full restore remains untested. Native signing/nonce/blockhash, balance/gas, live finality, M20 policy/budgets, provider review and production gates remain open.

M19: `python tools/check_v2_m19.py`, then `node tools/check_v2_m19_browser.cjs`; console **Batch payouts**. Each child uses the existing M18 approval/signature path; source-sharing children are approved sequentially. **Reprepare safe items** only revalidates unadmitted inputs or replaces expired unsigned undispatched attempts, with a retained action idempotency key and fresh child approval. It never resubmits successful/uncertain/signed children or grants another operator a revoked originator's authority. Reads show canonical counts even if snapshots lag. Modeled fees are grouped by network/native unit; real charges remain disabled. Preserve migrations 1–14 exactly. M18 binaries are incompatible with migration 14; use a compatible image or separately restored database and retain ignored keys/journals/archives. No volume deletion or checksum repair. Full native payout, fee/billing, provider, independent and hosted gates remain open.

M20: run `python tools/check_v2_m20.py` and `node tools/check_v2_m20_browser.cjs`; console **Financial policies**. Owner/admin MFA appends policies and enables the irreversible Azums-path fixture gate. Controls invalidate old prepared authority; resume never revives it. Unknown, pending, signed expired and unresolved states retain budget. Only unsigned undispatched expiry or modeled confirmed failure releases principal. Do not edit ledgers, force-release holds, recycle authorizations or claim certified external enforcement. Preserve exact migrations 1–15; M19 binaries cannot run migration 15. Archives are catalog-checked, not restored. Real signer, balances, fees, policy/security review, provider, hosted and production gates remain open.

M21: run `python tools/check_v2_m21.py` and `node tools/check_v2_m21_browser.cjs`; console **Solana sponsorship**. Configure modeled per-tenant fee allowance/cap, unhalt, then request sponsorship before the existing operator/customer approval. M20 strict financial policy is mandatory. API/worker/lab lack sponsor private-key mounts; provider/company remain in one development signer process. Unknown/signed unresolved liabilities stay held, and modeled failed token execution still incurs its fee. Rent-dependent and Base paths are rejected. Never force-release, reuse grants or label modeled SOL costs as actual chain spend. Preserve migrations 1?16 and all keys/journals/archives; M20 is incompatible with migration 16. Native fee-payer, rent, independent financial/provider/hosted and production gates stay open.

M22 local/sandbox: see [Base sponsorship](../v2/m22/README.md). Migration 17 adds fixture eligibility and one-use Base fee liability; preserve exact applied migration bytes and database volumes. M21 binaries are incompatible. Separate Base company protocol keys are initialized only inside the signer fixture; no EOA/relay gasless path or native UserOperation exists. Archives are catalog checked, not full restore tested.
