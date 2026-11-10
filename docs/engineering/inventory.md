# M06/M07 environment, credential and infrastructure inventory

No hosting provider, paid plan, production account or third-party chain provider is selected by this milestone. No cost or service availability is inferred from an older Azums project.

| Resource | Local implementation | Credential / data boundary | Cost status |
| --- | --- | --- | --- |
| API / worker / simulator | Local Rust processes or one local Docker image | Generated local bootstrap API token; no customer keys | Local machine resource usage; no paid deployment quote |
| PostgreSQL | Dedicated `azums-m06` Compose service and named volume | Random database password; database bound to `local` | Local disk/CPU; hosted sizing/cost pending |
| Secrets | Ignored `.local/secrets`, Compose-mounted secret files | Local only; generated values; no repository secret values | Hosted secret manager and access policy pending |
| Identity / tenant access | Local PostgreSQL accounts, memberships, MFA, sessions and sandbox API credentials | Passwords use Argon2id; opaque tokens/recovery codes are hashed; MFA seeds and mail tokens use the separate identity encryption key | No hosted IAM or production service enabled |
| Email delivery | Encrypted local mailbox fixture via operator CLI | Recipient-bound tokens; no external SMTP/provider credentials or delivery claim | External mail provider pending |
| Dashboard / browser QA | Same-origin static assets served by Rust; pinned Playwright 1.58.2 development tooling | No credential storage in browser web storage; fixture accounts only under ignored `.local` | Local development only; no Site/hosting registration |
| CI | GitHub Actions workflow file | No cloud/provider credentials required for local-stack tests | Hosted repository, runner usage and actual run pending |
| Logs / alerts | Structured JSON with request/job IDs and alert markers | No raw headers, bodies, DB URLs or customer signing material | External retention, alert routing and cost pending |
| RPC / signer / USDT issuer metadata | None connected | No RPC, signer or mainnet credentials accepted | Provider selection, quotes and certification later |
| Billing / cloud object storage / backups | None connected | No billing collection, customer principal or immutable external exports | M19/M22 design and costs pending |

## Provisioning boundaries

Only `local` and `sandbox` are accepted configuration values. Separate sandbox deployment requires separate database and secrets, plus an infrastructure override; it is not provisioned automatically. Staging/production are deliberately unavailable. M07 supplies sandbox-scoped tenant keys and organization isolation; production-enable records are constrained to false and legal status to pending. No later module's absent data is counted as tenant-isolation evidence.

## Secret handling

Rotation of the local API token requires replacing the local token file and recreating API/worker/simulator consumers. Database credential rotation must coordinate the actual PostgreSQL role and all URL files; editing `POSTGRES_PASSWORD_FILE` alone does not change an existing database role. Do not delete the database volume to rotate a password. Hosted rotation and backup policies must be defined before deployment.

The custom credential-pattern scanner checks text files for a limited set of recognizable credentials; it does not inspect binary PDFs/workbooks, establish secure storage, or replace independent assessment.

The identity encryption key is required to decrypt MFA seeds and local mailbox messages. Keep it with database backups under a separately controlled policy. Hosted key rotation, account recovery and backup restoration remain deployment work; copying only the database is insufficient for identity recovery. The retained Compose project name `azums-m06` intentionally preserves the original local database volume during the M07 upgrade.
