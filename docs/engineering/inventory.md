# V2 M10 registry / M09 onboarding / M08 environment inventory

The user reports an existing Zoho email account, Cloudflare account, and completed Hostinger VPS payment on 12 November 2026. Exact purchased plan/term and provisioning have not been independently checked. SMTP, DNS and VPS application deployment are not configured by these local milestones; real signer/RPC provider acceptance remains open.

| Resource | Local implementation | Credential / data boundary | Cost status |
| --- | --- | --- | --- |
| API / worker / simulator | Local Rust processes or one local Docker image | Generated local bootstrap API token; no customer keys | Local machine resource usage; no paid deployment quote |
| Fake signer / chain lab / indexer | Rust fixture HTTP service and resumable PostgreSQL-backed observation process | Dedicated `lab_token`; fixture-only wallets, markers and transaction IDs; not real chain keys/signatures | Local resource usage only |
| PostgreSQL | Independent `azums-m06` local and `azums-v2-sandbox` sandbox projects/volumes | Different random DB passwords; database bound to one environment | Local disk/CPU; hosted sizing/cost pending |
| Secrets | Ignored `.local/secrets`, Compose-mounted secret files | Local only; generated values; no repository secret values | Hosted secret manager and access policy pending |
| Identity / tenant access | Local PostgreSQL accounts, memberships, MFA, sessions and sandbox API credentials | Passwords use Argon2id; opaque tokens/recovery codes are hashed; MFA seeds and mail tokens use the separate identity encryption key | No hosted IAM or production service enabled |
| Business onboarding / plan selection | Tenant-scoped declarations, notice acknowledgment, versioned review snapshots and unpriced sandbox profiles | No KYB documents or beneficial-owner IDs requested; review source is explicitly `local_fixture`; neither review nor plan grants live access | Real KYB provider, commercial tariff and live eligibility remain deferred |
| Email delivery | Encrypted local mailbox fixture via operator CLI | Recipient-bound tokens; no external SMTP/provider credentials or delivery claim | External mail provider pending |
| Dashboard / browser QA | Same-origin static assets served by Rust; pinned Playwright 1.58.2 development tooling | No credential storage in browser web storage; fixture accounts only under ignored `.local` | Local development only; no Site/hosting registration |
| CI | GitHub Actions workflow includes local/sandbox, fixture, adversarial and historical regression checks | No provider credentials required for fixture tests | Hosted repository, runner usage and actual run pending |
| Logs / alerts | Structured JSON with request/job IDs and alert markers | No raw headers, bodies, DB URLs or customer signing material | External retention, alert routing and cost pending |
| RPC / signer / USDT issuer metadata | None connected | No RPC, signer or mainnet credentials accepted | Provider selection, quotes and certification later |
| Billing / cloud object storage / backups | No external service connected; ignored pre-activation local DB archives and catalog checks only | No billing collection, customer principal or immutable external export | V2 M29/M32 design, restore, retention and costs pending |

## Provisioning boundaries

Only `local` and `sandbox` are accepted runtime values. `tools/dev_stack.py` provisions separate local/sandbox credentials and Compose projects with loopback ports. The [environment manifests](../../infra/environments/local.json) and neighboring sandbox/staging/production files record distinct namespaces. Staging/production are deliberately blocked and not deployed; no hosted isolation is certified. Historical M07 supplies sandbox-scoped tenant keys and organization isolation; V2 M09 locally verifies sandbox onboarding and default-deny live eligibility; real eligibility approval and later financial-resource isolation remain open. Production-enable records remain false and legal status pending.

## Secret handling

Rotation of the local API token requires replacing the local token file and recreating API/worker/simulator consumers. Database credential rotation must coordinate the actual PostgreSQL role and all URL files; editing `POSTGRES_PASSWORD_FILE` alone does not change an existing database role. Do not delete the database volume to rotate a password. Hosted rotation and backup policies must be defined before deployment.

The custom credential-pattern scanner checks text files for a limited set of recognizable credentials; it does not inspect binary PDFs/workbooks, establish secure storage, or replace independent assessment.

The identity encryption key is required to decrypt MFA seeds and local mailbox messages. Keep it with database backups under a separately controlled policy. Hosted key rotation, account recovery and backup restoration remain deployment work; copying only the database is insufficient for identity recovery. The retained Compose project name `azums-m06` intentionally preserves the original local database volume during the M07 upgrade.

M08 adds `lab_token` separately in each environment. M10 also mounts it in the API for read-only RPC fixture checks; the worker does not mount it. The lab and fixture indexer retain their existing uses. It protects a trusted development test domain and must never be represented as customer-key custody or an independently certified signing provider. No numerical monthly cost, production sizing, provider SLA, licence or commercial tariff has been validated. Detailed budget/provider discovery remains deferred by user instruction.

M09 gives the physical environments separate HttpOnly cookie names (`azums_session` locally and `azums_sandbox_session` in sandbox). Cookies are shared across host ports; distinct names prevent session overwrite, but do not isolate credentials from an untrusted server on another loopback port. Production session isolation requires a separately reviewed HTTPS/host configuration. No cookie value is stored in Git or browser web storage. Review decisions use an explicitly labeled development operator actor, not a real compliance approval identity.

M10 adds a compiled exact-asset manifest and immutable tenant source-check records. No paid or credentialed RPC provider is configured. Two source roles share the local lab; independent operator diversity is not certified. The optional public metadata checker reads issuer pages and one public RPC endpoint per network, with no keys or transaction calls. The manifest approval signature is pending.

M11 adds a separate development signer container, its provider protocol key and persistent fixture journal, plus customer-operated temporary approval containers. The API mounts only the signer public key and separate transport token; no customer protocol private key or provider private key is mounted in API/worker/lab. Fixture keys/journals share the local host trust root and do not certify real asset custody. See [M11 scope and threat model](../v2/m11/README.md).

M12 adds simulated customer-wallet records, a durable one-dispatch provisioning workflow, provider receipt lookup, wallet read/write scopes and the customer-wallet console. Workers now also mount the signer transport token and public verification key for this fixture workflow; they still have neither protocol private key. The external fixture journal stores simulated references only, never a blockchain address or customer asset key. Real provider-backed wallets, custody certification, token accounts and live deposits remain open. See [M12 boundaries](../v2/m12/README.md).

M13 adds immutable fixture wallet/token destination mappings and synthetic deposit-attribution records, plus destination scopes and the console page. It reuses and verifies the existing M12 signed provider reference; there is no new external provisioning mutation, receiving address, token account, rent quote, actual deposit or balance credit. Hostinger, Zoho and Cloudflare are unchanged. See [M13 boundaries](../v2/m13/README.md).

M14 adds a bounded `azums-solana` decoder and a replay tick in the existing indexer service, four retained PostgreSQL fixture tables (migration 9), Solana scopes and a console page. It ingests only caller-provided public RPC-shaped fixture pages. Both peer roles remain in the same local trust domain; no public RPC or WebSocket, customer address binding, transaction signing/verification, deposit credit or paid service is added. Local and sandbox retain seven services each. See [M14 boundaries](../v2/m14/README.md).

M15 adds `azums-base`, five retained Base replay tables (migration 10), base read/write scopes, sender/nonce inclusion history and a Base console page. The existing indexer runs both chain replay ticks; no extra service or external provider is introduced. Base inputs are public RPC-shaped fixtures, not authenticated receipt/L1 proofs or live mempool observations. Unsafe/safe/finalized stay distinct, and no customer attribution or credit is connected. See [M15 boundaries](../v2/m15/README.md).
