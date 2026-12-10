# Customer-held browser wallet authorization

The selected replacement for **new staging wallet enrollments** is a customer-held P-256 browser key. Existing passkey enrollments retain their original credential and records. This work does not disable account authentication, MFA, tenant permissions, financial admission, signing policy or finality verification.

## Customer workflow

1. Sign in to the existing Azums account and choose the organization.
2. Prepare a browser wallet key. The browser generates it, encrypts a recovery backup with the customer's passphrase, and retains a nonextractable signing `CryptoKey` in IndexedDB. No private key or backup passphrase enters an Azums request.
3. Download the encrypted backup and acknowledge that it has been saved. The browser sends the public key and a stable enrollment ID to the existing Rust wallet API.
4. Review and complete the original registration. The browser signs the exact server-issued registration document. Rust checks the user, organization, origin, enrollment, public key and challenge. A changed key or document is rejected.
5. Provider creation uses the existing bounded provisioning approval, durable one-attempt dispatch and reconciliation mechanisms. An uncertain response remains unresolved and is looked up by the original public key; it cannot authorize another creation. Another unresolved enrollment in the organization blocks a new provider creation.
6. Rust verifies the actual provider child, sole customer root, sole registered API key, disabled alternate authentication, expected wallet/accounts and denial of platform signing. It then exposes the genuine Solana Devnet and Base Sepolia addresses.
7. The customer proves control by signing a separate purpose-bound ownership challenge. This is not a financial transaction authorization. No WebAuthn counter is manufactured for browser credentials.
8. Balance refresh reads the existing provider observer. QR codes contain the actual validated address, with the network displayed separately. Amounts preserve raw integer units and each supported asset's decimals.
9. Financial requests use existing policies, screening, budgets, reservations and immutable transaction intent. The browser approves the exact stored provider request. Rust verifies the original customer public key before recording its single signing attempt. Lost signing replies use original-signature/activity reconciliation; they cannot trigger a new signature.
10. If browser data is lost, the customer restores the encrypted backup locally with the original passphrase. The public identity must match the same user, organization, origin and enrollment. Recovery does not replace a provider root or create a wallet.

## Implementation and deployment boundary

- Backend: `crates/identity/src/browser_wallets.rs`, the existing native-wallet/ownership/financial/observer modules, and `crates/providers/src/browser_key.rs`.
- Storage: migration 75 adds an explicit credential mode plus append-only public registration and ownership evidence. Migrations 1–74 and old enrollment guards retain their original meaning. Runtime receives only SELECT/INSERT on the two new evidence tables.
- Frontend: existing Lovable React/TypeScript screens, `wallet-browser-key.ts`, `browser-wallet-setup.tsx` and `browser-wallet-helpers.ts`. Payout and CCTP signing use the same mode-aware customer authorization.
- Contracts: existing Rust service OpenAPI and generated TypeScript contracts include the two explicit authorization modes. The historical capability `mode` remains compatible; clients select from `authorization_methods`.
- Activation requires `AZUMS_NATIVE_WALLETS_ENABLED=true`, `AZUMS_BROWSER_WALLET_KEYS_ENABLED=true`, schema 75 and correctly separated database roles. Creation also needs the existing exact provider provisioning configuration and approval; setting the browser flag grants no provider permission.
- No provider permission, mainnet access, funds, worker activation, live database change, push or deployment is introduced by this local implementation.
- A future staging rollout must preserve Lovable UI, take a backup, apply migration 75 with the separate migrator, apply the revised grants, install the tested API/frontend and then verify the genuine customer flow. Existing uncertain or historical cases must be reconciled under their original evidence policy, not relabeled or bypassed.

The previously verified wallet `05ba8803-e999-564d-aa99-7287d58ef568` is an **operator-controlled provider creation smoke test**. It is not a browser customer enrollment and is not ownership acceptance for this new flow. Its evidence remains separate.

## Explicit limitations

- A nonextractable browser key protects against a simple private-key export; same-origin malicious JavaScript can still request signatures. This model lacks the independent device/user-presence assurance of a passkey. CSP, dependency review and protection against script injection remain production prerequisites.
- The browser temporarily exports newly generated private bytes in memory solely to encrypt the backup before importing the retained key as nonextractable. The encrypted file and passphrase together control recovery. Azums cannot restore a lost passphrase or a lost backup.
- Backup scope includes the exact origin. Staging backups are deliberately rejected on production or another organization. Origin migration needs a separately designed customer-authorized process.
- Provider keys and the underlying wallet are not intrinsically testnet-only. Testnet enforcement belongs to the existing Azums transaction policy and fixed network routes. Customers holding root authority must not fund these accounts with real assets during acceptance.
- Parent provider creation authorization remains necessary. The customer's previous restriction against leaving a reusable creation permission accessible to the application still applies to the founder's one-off activation. A local simulator cannot satisfy that external condition.
- Local simulated-provider success, real-browser storage success, genuine provider creation and genuine customer ownership are separate acceptance claims. Only executed evidence may close each claim.

## Reproducible local checks

```text
python tools/check_browser_wallet_key_storage.py --execute --native
node tools/check_browser_wallet_persistence.mjs
python tools/check_browser_wallet_flow.py --execute --restricted-database
cargo test -p azums-providers --lib --offline -j 1
cargo test -p azums-identity --lib --offline -j 1
python tools/generate_commercial_contract.py --check
python tools/generate_provider_frontend.py --check
```

The local flow harness is compiled only into the Rust test executable. Its transport is bound to a random loopback listener and uses disposable generated credentials and an explicitly named disposable SQL database. It cannot activate an emulator in the normal API or financial workers.

Frontend acceptance additionally runs TypeScript, lint, the production build and the wallet/signing regression suite. The immutable closure packet records actual results and remaining hosted/provider prerequisites.
