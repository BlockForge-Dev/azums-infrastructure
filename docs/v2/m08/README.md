# V2 M08 — Engineering foundation

Status: LOCAL ENGINEERING VERIFIED. Hosted/formal acceptance remains open.

The founder requested deferring business/discovery work and starting engineering. [Sequencing decision](sequence-decision.md) records the exception without declaring M00–M07 complete. M08 is the first engineering milestone in the supplied [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), p. 5.

## Delivered local slice

The existing Rust API, PostgreSQL worker, identity sandbox and diagnostic simulator are retained and assessed. New components are a fixture-only fake signer/chain HTTP service, a separate durable fixture indexer, additive migration 3, isolated local/sandbox stack tooling and explicit blocked staging/production profile manifests. No real signer, exact issuer-token registry, public RPC, payout or live payment implementation is inferred. Those belong to later milestones.

| Component | Responsibility |
| --- | --- |
| `crates/fixtures` | Strict typed fixture intent/events, scoped pair checks, fixture-only wallet names, canonical positive u64 amount strings, immutable-field MAC binding and local source URL policy |
| `apps/lab` | Fake authorization marker and synthetic chain-event generation under a separate local operator credential |
| `apps/indexer` | Validates fixture pages, persists observations and a resume cursor in one transaction, handles restart/concurrent indexers and rejects malformed source pages |
| `apps/api`, `apps/worker`, `apps/simulator` | Existing identity/API and durable diagnostic execution; V2 M08 system scope label |
| `tools/dev_stack.py` | One-command build/start with a pre-activation DB archive, readiness checks, sandbox isolation and non-destructive stop |
| `infra/environments/*.json` | Explicit database/secret namespaces and runtime availability; staging/production are blocked and not provisioned |

Implemented fixture wire contract: [v1 development protocol](../../contracts/v2-m08-fixtures.md). It is not the real signer/payment API or a formal M05 freeze.

## Fixture trust boundary

Only `fixture_wallet_*` identifiers are accepted. Unknown fields, including arbitrary key/payload fields, are rejected. Supported diagnostic pairs are Solana USDC/USDT and Base USDC. These are labels for synthetic fixtures, not certified token mints/contracts or real balances. The fixture amount range is deliberately u64; later financial types and chain-specific precision proofs are M10/later work.

A `fixture_proof_*` is an HMAC over a fixed-struct serialization digest using a development credential. It is not a Solana/EVM signature, provider attestation or customer-key-control proof. Holders of the lab credential can generate fixture markers; this is a single trusted test domain, not an external signing trust boundary. `fixture_tx_*` identifiers cannot broadcast on a real chain. The indexer records observations only; it never credits a balance or satisfies an invoice.

Fake authorization binds intent ID, environment, network, asset, sender, recipient, amount and behavior. Broadcasts persist immutable identities; repeated input returns the same fixture transaction, and altered input conflicts. Event phases represent success, unknown, failure or a simulated reorg. Phases are emitted as a deterministic test corpus, not measured consensus/finality behavior.

The lab serializes event allocation/commit to prevent a cursor from skipping a lower sequence that is still uncommitted. Indexer pages must be ordered, environment-bound, size-bounded and valid before a database transaction begins. Concurrent consumers refresh the cursor under a lock; observations and cursor commit together. Invalid source data does not advance the cursor. A cursor is bound to its source origin; switching origins requires a reviewed replay/migration policy rather than silently reusing it.

Lab routes require the generated lab credential, distinct from the old diagnostic operator credential. The API/worker do not mount it. Fixtures require explicit enablement and reject staging/production. The source HTTP client bypasses proxies, rejects redirects and accepts only loopback or the Compose `lab` origin. Lab/API logs contain server-generated request IDs and bounded status events, never raw request bodies, headers or credentials.

## Run and check

```text
python tools/dev_stack.py up
python tools/dev_stack.py up --environment sandbox --no-build
python tools/check_v2_m08.py
```

Run a single end-to-end synthetic workflow with `python tools/fixture_demo.py --network solana --asset USDT`. It obtains a fake authorization marker, submits one fixture identity and waits for persisted indexer phases. Use `--environment sandbox` for the isolated stack, or `--behavior provider_timeout` to see an indexed `unknown` result. Output contains fixture IDs/phases, not credentials or a real payment claim.

The first command builds the pinned Rust workspace and starts API, worker, database, lab and indexer. For cached network-restricted builds: `python tools/dev_stack.py up --offline --vendor-directory .local/vendor-m07 --build-base azums-m07-builder-cache:local`. A build cache must be from this workspace/compiler; it is not a substitute for source verification. A clean machine uses the default pinned Rust base and downloads locked dependencies.

| Environment | Compose project | API / lab / PostgreSQL host ports | Secrets |
| --- | --- | --- | --- |
| Local | `azums-m06` retained to preserve original volume | 18080 / 18081 / 55432 | `.local/secrets` |
| Sandbox | `azums-v2-sandbox` | 18090 / 18091 / 55442 | `.local/environments/sandbox/secrets` |
| Staging / production | Not deployed | None | Separate stores required; not provisioned |

All host bindings are loopback. Local and sandbox have separate random DB/operator/identity/lab secrets and distinct project volumes. Database environment binding rejects reuse across environments. Staging/production startup is disabled, not partially deployed. A blocked manifest is not evidence of hosted isolation. Full sandbox tenant onboarding, KYB and future financial-resource isolation still require V2 M09 and later-module acceptance.

Local API/dashboard: `http://127.0.0.1:18080/`. Fixture health: `http://127.0.0.1:18081/health/ready`. Existing onboarding instructions remain in the [identity quickstart](../../engineering/m07-quickstart.md); their scope does not become V2 M09 certification.

Use `python tools/dev_stack.py down --environment sandbox` or `python tools/dev_stack.py down` to stop the chosen project while preserving volumes and secrets. The validator deliberately restarts fixture services, scales indexers and switches compatible same-build image tags; run it only against this local workspace.

## Migration, deployment and rollback

Migration 3 adds only fixture tables and cursors. Applied migrations 1/2 remain byte-identical. Git preserves exact SQL bytes because SQLx checksums include line endings. The stack helper creates an ignored pre-activation `pg_dump` archive and checks its catalog. This is not a backup restoration or measured disaster-recovery test.

Keep the pre-upgrade archive and an image compatible with all applied migrations. V1 M06/M07 binaries cannot be used against the migration-3 database. For later application-only candidates use unique tags and verify health; a compatible image switch can be rolled back by restarting the earlier compatible image. Never delete the database volume or rewrite migration checksums to make an old binary run. Restore a prior archive only into an isolated database under a reviewed recovery procedure.

The local suite checks switching/rolling back between same-build tags to validate the procedure. It does not claim backward compatibility with a different historical binary, a hosted deployment, database rollback or restore certification.

## Acceptance boundaries

| Roadmap item | Current implementation / local validation scope | Remaining gate |
| --- | --- | --- |
| 26 — fresh-clone stack | API/worker/DB plus fake signer/chain lab and resumable indexer; documented one-command bootstrap; clean committed-source snapshot started with fresh secrets and an empty isolated database | Snapshot reused the exact validated image; a clean network dependency fetch/rebuild and hosted run are not claimed |
| 27 — environments / keys | Actual independent local/sandbox stacks; strict fixture schemas; inactive staging/production namespaces and startup denial | Real staging/prod secret stores, separate deployments, least-privilege DB roles and hosted isolation review not provisioned |
| 28 — CI/security/deploy/rollback/telemetry | Rust gates, fixture/adversarial tests, credential scan, CI workflow, local compatible-image rollback and malformed-input telemetry | Actual hosted CI, independent review, real deployment/rollback acceptance and deployment video not claimed |

Current inventory: [environment and cost boundaries](../../engineering/inventory.md). Engineering evidence belongs under `evidence/v2/m08/`; previous milestone evidence is retained separately. A local PASS is scoped evidence, not a full release certificate.

## Recorded local evidence

- 13 Rust unit tests, formatting and Clippy with warnings denied passed; [engineering checks](../../../evidence/v2/m08/engineering-checks.json) include the refreshed RustSec database (248 locked packages, zero findings, no ignored advisories), JavaScript/Python syntax checks, limited credential-pattern scan and actionlint workflow validation.
- [15 foundation check groups](../../../evidence/v2/m08/runtime-checks.json) passed: immutable fixture binding, concurrent replay, 25 distinct concurrent broadcasts, atomic cursor recovery, two consumers, malformed-source rejection, failure/unknown/reorg cases, environment isolation, disabled live profiles, compatible-image rollback and correlated sanitized telemetry.
- Historical [worker/database regressions](../../../evidence/v2/m08/m06-regression/runtime-checks.json): 12 groups passed, including worker crash and database outage recovery. Historical [IAM regression](../../../evidence/v2/m08/m07-regression/api-checks.json): 12 groups passed. [Browser regression](../../../evidence/v2/m08/browser-regression/browser-checks.json): 6 groups passed, including MFA, invitations, key rotation, tenant isolation and mobile layout. These tests do not certify absent V2 financial modules.
- [Clean source-snapshot startup](../../../evidence/v2/m08/clean-snapshot.json) passed with independently generated credentials, an empty new project database, exact migration checksums and an indexed Solana USDT fixture. The validation project was stopped; its volume and snapshot were retained. It reused the source-matched compiled image, not a fresh network build.
- [Demo observations](../../../evidence/v2/m08/fixture-demo.json) record a local Solana USDT success and sandbox Base USDC timeout remaining unknown. [Release attestation](../../../evidence/v2/m08/release.json) binds committed source, running image, applied migrations and evidence; it is self-recorded, not an independently signed certificate.

The old IAM regression runner's readiness check now explicitly accepts the V2 M08 system label as well as its historical M07 label, while still requiring Azums/local/mainnet-disabled scope. No IAM security assertion was removed. Regression evidence is written into this milestone's separate directories; historical reports/screenshots remain unchanged.
