# M07 sandbox quickstart

This is a local developer sandbox using simulated diagnostics and a local email fixture. No live chain/provider account, payment principal, customer signing key, production permission or paid subscription is needed.

## Boot the workspace

From a clean clone, with Docker/Compose and Python available:

```text
python tools/bootstrap_local.py
docker compose build api
docker compose up -d --no-build
```

The normal build fetches locked Rust dependencies. In a network-restricted environment, use a verified local vendor snapshot and cached pinned base images; see the [runbook](runbook.md). No `.local` secrets are included in Git or the build context.

## Create and secure an account

1. Open `http://127.0.0.1:18080/`, choose your name/email and a password of at least 12 characters.
2. On the verification screen, retrieve the local fixture message in your own terminal:

```text
docker compose exec -T api azums-api local-mailbox your-address@example.test
```

The command returns a private JSON token once. Paste only its token into the verification form. Do not paste it into chat, commits or screenshots. This fixture is local development delivery, not evidence that a real mailbox was reached. The service-side token expires in 30 minutes and is single use. Use “Send a new token” if needed.

3. Select “Set up authenticator”, add the shown setup key to a TOTP authenticator, and enter its current six-digit code. Setup expires after ten minutes.
4. Store the eight one-use recovery codes privately, dismiss them, and create a named organization. This workspace is sandbox-only; live access remains disabled.

On later login, enter the password and a fresh authenticator code or an unused recovery code. A code already accepted cannot be replayed. Losing the authenticator and all recovery codes is not resolved by an automatic bypass; account recovery/provider operations need a separately reviewed policy before hosted use.

## Connect your application

Create a key under API credentials. For the walkthrough, select `organization:read`, `jobs:read` and `jobs:write`. Store the secret privately at issuance; it cannot be retrieved later. Use the organization ID from the workspace quickstart and send:

```http
POST /v1/organizations/<organization-id>/sandbox/jobs
Authorization: Bearer <your-sandbox-key>
Content-Type: application/json
Idempotency-Key: first-usdt-diagnostic

{"network":"solana","asset":"USDT","scenario":"success"}
```

The response is 202 with a job ID, `organization_id` and `evidence_mode: simulated`. Poll:

```http
GET /v1/organizations/<organization-id>/sandbox/jobs/<job-id>
Authorization: Bearer <your-sandbox-key>
```

Expect `completed` after the background worker processes it. This is a diagnostic completion, not a token transfer or settlement claim. Repeating the same key/input returns the same job. Changed input conflicts; another organization may use its own identical idempotency key independently.

Allowed diagnostic pairs are Solana USDC, Solana USDT and Base USDC. Base USDT is rejected. A provider-timeout simulation remains `unknown` rather than being blindly replayed. Process-crash simulation is reserved for M06 operator tooling.

Browser sessions must send the same-origin `X-Azums-CSRF: 1` header for mutations; the dashboard handles this. Service clients use the scoped bearer credential. Do not send a sandbox credential to a production route. Production credential issuance and activation are disabled.

## Team access and lifecycle checks

Invite a teammate with a non-owner role. Retrieve the invitation through that recipient's local mailbox. The recipient signs in with verified email/MFA and explicitly accepts the token; another account cannot accept it. Invitations expire after 48 hours. Do not treat an invitation or complimentary feedback as a commercial customer commitment.

Rotate a credential to get a new one-time secret while invalidating the old one. Revocation is immediate. An expired key is rejected, and a member's role downgrade constrains already-issued keys. API keys cannot administer members or issue other keys.

The Team, Audit trail and Sandbox activity screens show only permitted data in the selected organization. The dashboard's organization selector is convenience; the server independently enforces tenant membership and scope.

## Verify the local milestone

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python tools/secret_scan.py
python tools/check_m07.py
npm install --prefix .local/qa playwright@1.58.2 --ignore-scripts --no-audit --no-fund
node .local/qa/node_modules/playwright/cli.js install chromium
node tools/check_m07_browser.cjs
```

Browser installation is only needed when the compatible Chromium binary is absent. The API checker creates local test accounts and writes fixture credentials only to ignored `.local/m07-fixtures.json`. Browser QA consumes fixture recovery codes and saves screenshots only after secret/setup screens are dismissed. Do not run these fixture suites against a hosted/live service.

M06 fault recovery can be rerun without overwriting its historical evidence by setting `AZUMS_EVIDENCE_DIRECTORY=evidence/m07/m06-regression` before `python tools/check_m06.py`. Its database/worker fault injection applies only to this local Compose project.
