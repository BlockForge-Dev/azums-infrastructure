# Existing Hostinger staging deployment review

Latest 22 November update: [actual encrypted staging backup, local restore and candidate 45-to-66 clone upgrade](BACKUP-RESTORE-LOCAL-VALIDATION.md) passed without changing the host. The staging-only resource override parsed and retained all non-resource semantics in the local Compose model. Runtime-role SQLx startup, authenticated staff ingress, origin/SSH controls, decryption/login/old-image rollback, resource deployment and hosted workloads remain open. No deployment approval or live provider-loop budget follows from these checks.

22 November current-state addendum: the later approved [security/configuration review](STAGING-SECURITY-REVIEW-RESULTS.md) completed one additional pinned SSH session and two anonymous staging HEAD requests. No configuration changes or provider API calls occurred. Mounted Paystack keys are test-mode, observed staging DB connections use a superuser role, staff edge restriction remains unestablished and actual backup/restore remains unverified. Follow the [separate remediation proposal](STAGING-REMEDIATION-PROPOSAL.md); the runbook below is not permission to execute changes.

Source/checkpoint `56d13ddd2f251780…` / `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; [artifact digests and local commands](release-manifest.json). The later approved [22 November inventory](HOSTINGER-INVENTORY-RESULTS.md) verified 2 cores, 7,935 MiB RAM, 67,651 MiB available disk and co-resident production/staging workloads. This is a snapshot, not capacity acceptance. One read-only SSH session completed; no deployment, restart or DNS/configuration change. The annual term through November 12, 2027 remains founder-reported. Additional provider requests/spend: zero.

## Topology and isolation

Retain the existing Rust/Axum API, PostgreSQL financial authority and Lovable TypeScript/TanStack presentation. Native workers/observer use the same API binary subcommands. Presentation proxy strips session/query/authorization from SSR; `/v1` routes directly to Rust. The release backend ships the API binary only; standalone fixture/simulator/signing-lab executables are excluded. Normal graph feature checks and staging flag guards remain required; legacy code may remain compiled and is not described as removed.

Specifically, the normal dependency graph still links `azums-fixtures` for legacy, deliberately non-chain-compatible fixture definitions and code. The development `local-lab` provider transport/test harness is excluded, and staging must reject fixture flags and legacy fixture routes. This is not a claim that every legacy fixture symbol/data string was removed from the binary; complete legacy-code elimination would require a separately tested source change.

Use only the `azums-staging` project, staging DB/volume and staging server-side credentials. Database and renderer networks remain internal, with no database host port. Provider egress is distinct from private database networking. Never apply root `compose.yaml` (simulation) to the VPS. Do not execute old `.local/launch` deployment scripts; several manage both production and staging.

The baseline deployment must not mount provider credentials or start observer/payment loops before their separate network, permission and numeric spending budgets are approved. Merely enabling a read-only observer or wallet page can generate metered RPC traffic. Approve bounded probes first; specify request/stream limits, stop deadlines and measured usage before enabling continuous services. Do not treat a deployment approval as unlimited provider usage authority.

In the current real-service path, `/health/ready` checks database availability. It does not prove worker progress, provider connectivity, customer signing, screening or financial-product readiness. Those require separately monitored heartbeats, backlog/indexer lag and provider acceptance evidence. Runtime database-role privileges also require inspection: initialization/migration ownership must not be mistaken for a demonstrated least-privilege application role.

The existing `infra/real/Caddyfile` also manages production. It is not a staging-only deployment command. `/internal` needs an authenticated edge/tunnel restriction before deployment; backend staff grants and MFA remain mandatory. Proposed staging origin `staging.getazums.com`, proposed receiver `hooks-staging.getazums.com`; neither DNS nor access-policy change is authorized by this report. Restrict direct origin access and require valid TLS. Explicit signed Paystack callback ingress, if approved, must not open generic administrative paths.

## Proposed resource limits — not measured reservations

| Service | RAM ceiling MiB | CPU ceiling |
| --- | ---: | ---: |
| PostgreSQL | 1536 | 0.75 |
| API | 512 | 0.75 |
| Payment worker | 384 | 0.40 |
| Native observer | 384 | 0.30 |
| Mail worker | 192 | 0.15 |
| TanStack SSR | 512 | 0.50 |
| Presentation | 128 | 0.20 |
| Planned receiver, metrics and ingress headroom | 512 | To measure |

These ceilings total 4160 MiB before roughly 1024 MiB for OS/host services. Existing production workloads need their own measured reserve. CPU maxima overlap and exceed two cores; they time-share and do not guarantee capacity. [Prepared resource override](../../infra/rsg02/staging-resources.override.yaml) is not applied. API/pool defaults stay bounded; proposed PostgreSQL max 48 connections must include workers, observer, mailer, administration and recovery. Measure connection demand before accepting the limit.

Require preflight disk/WAL/image/backup headroom and available RAM. If co-resident workloads cannot fit, stop or propose an approved maintenance/resource change based on measurements. Do not buy another VPS speculatively. Existing annual hosting is prepaid; renewal, external backup storage, monitoring retention, provider use and egress prices are unknown until account/inventory review. Do not assume Cloudflare storage is included.

## Deployment and rollback runbook

1. Obtain [read-only inventory approval](EXTERNAL-READONLY-APPROVAL.md); inspect actual OS, available RAM/storage, running images, open ports, firewall, backup timers and staging migration versions.
2. Bind reviewed source, tested Linux/amd64 image IDs/archive hashes, secrets, access policy, storage and resource budget in an exact staging change packet. Obtain separate deployment approval.
3. Record previous staging images/config, migration checksums and financial counts/digests. Preserve existing staging identity-encryption keys and provider bindings; do not generate replacement keys during release/rollback. Take encrypted backup; retain its encryption key separately; copy off VPS to an approved destination. Demonstrate restore, historical-record decryption and customer access before destructive fault drills.
4. Compare actual hosted migration prefix/checksums to the candidate. Pause admissions/workers/observers; allow durable in-flight work to reconcile. Take final consistent backup, apply approved staging-only migration/release. Preserve production processes and ingress.
5. Verify TLS, staff edge authentication/MFA, customer tenancy, readiness, private networks, fixture flags off, no customer-local keys, live Paystack off, log redaction and disk/resource alerts. Start financial workers only with corresponding genuine provider authority/configuration accepted.
6. On failure pause new financial admissions, retain provider dispatch/unknown states and database. Roll back application images only when demonstrated compatible with the forward schema. Never drop financial tables or restore an old database to erase uncertain effects. Reconcile external outcomes before replay.

Failed scenarios/limits: actual OS, capacity, migration compatibility, backup encryption/offsite restore, restricted admin edge, receiver deployment and runtime health are unverified. Commands proposed: `python tools/rsg02_host_inventory.py` (scope only), followed by the separately approved execution in the linked review. Hosted reliability remains NOT TESTED.
