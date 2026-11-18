# Native wallet integration boundary

18 November 2026. The existing Rust/Axum API, PostgreSQL identity, tenant
permissions, sessions, MFA, CSRF, historical financial records and fixture
transition guards remain authoritative. New provider identity tables do not
replace the financial ledger or authorize transfers.

## Implemented slice

Staging-only routes provision a customer-owned Turnkey passkey root and initial
Solana Devnet/Base Sepolia accounts, retain tenant bindings, reconcile the
original uncertain creation and query genuine Alchemy balances. The React wallet
screen uses those routes; it never imports the Lovable mock client.

Passkey creation requires a direct browser gesture, the backend's original
challenge and exact deployment RP/origin. Only public attestation leaves the
device. The provider root must be exclusively that credential, with no platform
root, additional API credentials, OAuth/wallet authenticator or platform recovery
override. The parent service user remains non-root. Authenticated platform
signing-denial probes use bounded non-payment challenges, never transactions.

Provisioning requires all of: human wallet-write/MFA authority, an active tenant,
a trusted operator approval document, the exact provider policy readback, a
window of at most one hour and a **global maximum of one creation**. PostgreSQL
serializes that allowance across tenants and concurrent requests. Dispatch is
persisted before the provider POST. Unknown outcomes consume the allowance and
can only be reconciled by the original credential, never recreated automatically.
An original response remains replayable after the provisioning policy expires.

The earlier one-hour provider permission was deleted. This implementation does
not recreate it or enable continuous provisioning. This bounded acceptance slice
does not yet implement large-scale end-customer address allocation.

Native SOL/ETH and official USDC testnet balances use exact string units and
9/18/6 decimals. Base reads pin the finalized block and recheck its hash. Solana
reads retain separate native/token finalized contexts and enforce token owner,
mint, program and decimals. Missing provider observations remain unavailable,
never fabricated zeros. Observations explicitly grant **no ledger credit or
spendable balance** and establish only single-provider reported finality.

## Configuration and deployment

`AZUMS_NATIVE_WALLETS_ENABLED=true` is accepted only with `AZUMS_ENV=staging`.
`AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE` supplies the restricted platform credential;
`AZUMS_ALCHEMY_SETTINGS_FILE` supplies the dedicated two-testnet RPC settings.
`AZUMS_TURNKEY_PROVISIONING_APPROVAL_FILE` is required only for a fresh bounded
creation. No customer-local signing key is uploaded. The browser sees no API
credential or private stamp. Missing configuration/policy means unavailable.

Migrations 29 and 30 append native identity/observations and reference pricing
tables. They preserve migrations 1–28 and historical financial rows. Before any
hosted application, validate a database backup and preserve migration checksums.
After migration, operational rollback uses this schema-aware binary with the new
features disabled; an old 28-migration binary is not a valid rollback target.

## Acceptance and remaining work

- [x] Exact native/token balances, uint256 boundaries, changed-origin/RP/body and
  user-verification preflight tests.
- [x] Real Alchemy observations against both retained unfunded test accounts.
- [x] PostgreSQL one-creation concurrency, uncertain outcome allowance,
  irreversible dispatch and cross-tenant binding tests.
- [x] Frontend response validation, original request identity, CSRF and no-retry tests.
- [x] Dedicated real-service OpenAPI; immutable historical M30 contract preserved.
- [x] Staging migrations 29/30 applied with original checksums and financial
  counts preserved; backup archive listing verified. A full restore drill remains separate.
- [x] Genuine hosted non-root Turnkey identity and unfunded Alchemy balance reads.
- [x] Actual staging browser rejects unauthenticated wallet mutation before dispatch;
  published OpenAPI bytes match the committed real-service contract.
- [ ] Hosted founder signup with genuine email/MFA and browser passkey enrollment.
- [ ] New explicitly bounded provider window, followed by verified removal.
- [ ] Genuine hosted passkey activity and independent customer-control evidence.
- [ ] Native transaction admission, customer approval, signing, broadcast,
  unknown-outcome recovery and independent settlement integrated with the
  existing financial state machines.
- [ ] Large-scale B2B address allocation, custody/recovery governance and
  independent review. No USDT testnet mint has been invented.

The original device-local Turnkey control proof and new wallet balance reads are
genuine provider observations. They are not an end-to-end hosted financial
payment or production custody certification.
