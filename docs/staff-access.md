# Staging administrator authentication

The founder requested a login and password for the staging admin console. This change implements staff authentication and a read-only platform overview using the existing Rust/Axum IAM users, Argon2id password hashes, encrypted authenticator seed and PostgreSQL. It does not authorize account enforcement, financial execution, signing, provider-policy changes, cross-tenant records or billing changes.

## Founder access

URL: https://staging.getazums.com/internal. The active staff account is `founder@getazums.com`; it uses that existing Azums password and authenticator. No password is generated, reset, shown in chat, stored in frontend configuration or committed. Only a host operator can grant/revoke the existing verified MFA account with `azums-api staff-access grant-readonly founder@getazums.com` or `staff-access revoke founder@getazums.com`, on staging only. A grant has no customer signing authority and no financial/administrative write scope.

## Authentication and permission boundary

Staff sessions use a dedicated staging `__Host-azums_staging_staff` HttpOnly, Secure, SameSite=Strict, host-only cookie. Their IAM audience is `staff`; customer authentication requires audience `customer`. Both token relabeling and customer-session reuse are rejected. Password checks require an active explicit `read_only_admin` staff grant, verified email and enrolled MFA; neither workspace ownership nor an API key creates staff authority.

A password creates a five-minute unverified challenge. Authenticator verification uses the existing shared replay counter, rotates the session token and grants a 30-minute staff session. Concurrent/replayed verification cannot mint two sessions. Every staff read rechecks expiry, current grant and MFA. Revocation removes all staff sessions while retaining customer sessions. Existing exact-Origin, trusted-proxy, CSRF, input-size and rate-limit controls remain in force. Staff API keys are rejected before DB access. Staff authentication/read/grant events use the existing append-only audit; host-operator grant/revoke events are identified as host-operator actions rather than a browser login.

The only read scope is `internal.overview.read`: the staff identity and aggregate counts of organizations, users, native testnet wallets and unreversed verified test receipts within the current deployment. No simulated metrics, provider health claims, selectable preview roles or admin mutation controls are enabled. Other Command Center sections remain unavailable. The frontend clears displayed staff data after authentication failure or logout and polls authorization every 30 seconds.

## APIs and schema

`POST /v1/internal/auth/login`, `/auth/mfa`, `/auth/logout`; `GET /v1/internal/session`, `/overview`. Types are generated from the actual real-service OpenAPI and runtime-decoded by the staff client. Historical M30 and existing customer auth DTOs remain intact. These routes are unavailable on production. `AZUMS_STAFF_AUTH_ENABLED=false` disables the feature on the current schema-aware binary.

Migration `0032_staff_access.sql` is additive: it adds the session audience (existing rows remain customer sessions) and the explicit staff grant table. Version 31 remains reserved for the separate unpublished recurring-billing work; SQLx accepts the version gap. Old SQL migration bytes are preserved. Staging activation must back up the database, verify every old registered checksum, apply only version 32 and preserve original financial records. No production deployment or migration is included. Schema rollback uses this same new binary with staff access disabled, never an old binary or restoration over subsequent financial activity.

## Validation

Results and deployment evidence are recorded under `docs/evidence/staff-access/`. Distinguish disposable-PostgreSQL password/MFA/session tests, local UI contract checks, genuine anonymous hosted ingress checks and the founder's own private sign-in. No founder password, TOTP seed, OTP, recovery code or browser session is captured for validation. A successful public sign-in page is not proof that the founder has completed MFA in the hosted browser.

Local validation passed: Rust workspace tests, clippy with warnings denied, 43 frontend tests, typed contracts/router parity, password/MFA/concurrent replay/expiry/revocation tests in disposable PostgreSQL, commercial accounting regression in a separate disposable database, and desktop/mobile staff UI checks. See [evidence](evidence/staff-access/local-validation.json). Production activation and authenticated hosted founder sign-in are not claimed.

## Activated staging release

Release `real_20261118T135341Z_d5a10b48`, source `d5a10b4846e4e3dd8ba0c30504a5d7676113b542`, is active. `founder@getazums.com` has the explicit read-only grant; its existing password and MFA were not changed. Staging was backed up and its backup archive listing verified before applying migration 32. All 30 prior migration checksums, original financial-record fingerprints and the existing database container were preserved; production containers were untouched. The server reused a verified dependency cache and cleanly rebuilt the API for the final request-envelope contract; the build recipe digest is recorded in the [release evidence](evidence/staff-access/staging-release.json).

Actual HTTPS desktop/mobile sign-in, anonymous staff API rejection, wrong-Origin/CSRF/API-key rejection, one negative login for a nonexistent example.test account, exact frontend/stylesheet/font bytes, the published contract and existing customer login passed. No API responses were intercepted. Founder credentials and authenticator codes were not used; the founder must perform the private positive sign-in themselves. Hosted frontend and real-service/payment-boundary workflows passed; the broader engineering workflow was still running at verification.

The separate unpublished recurring-billing files were preserved locally with a retained backup and stash. Their overlapping generated contract is now an unpublished 1.3 draft; those files and migration 31 are excluded from this deployed release.
