# Provider readiness as verified on 19 November 2026

Connectivity is separate from completed workflows and production approval. The existing Rust backend and PostgreSQL records remain authoritative. No new financial database, authentication provider, mock public balance or sample payment destination was introduced.

| Provider | Configured | Authenticated connection | Tested in this acceptance | Production approved |
| --- | --- | --- | --- | --- |
| Alchemy | Yes, private server configuration | Yes, refreshed read-only identity checks | Solana Devnet and Base Sepolia RPC identity; this does not prove WebSockets, native dispatch or USDT observation | No |
| Turnkey | Yes, non-root service identity | Yes, refreshed read-only identity check | Durable guard concurrency/expiry tests locally; no new customer workspace was armed or created | No |
| Paystack | Yes, test credentials | Yes, refreshed test API access | Genuine initial card checkout, exact verified receipt and balanced journal passed; recurring setup failed its exact-price check and the external test artifact was cancelled | No |
| AnChain Data API | Yes, private server configuration | Yes, one genuine Rust address-intelligence request | The public Solana system address returned invalid/no score; valid customer screening, sanctions clearance and supported product-network coverage are unaccepted | No |

The task-created signup completed hosted email verification, MFA and ordinary organization creation. The setup key and recovery codes remain hidden by default with deliberate reveal/copy/download controls. Confirmation email contains recovery guidance without secrets. The requested sign-in footer was removed. Founder credentials and staff roles were unchanged.

The current staging release is `53d39f4798f9ff9df4bd5104b53a6bc9c0d7081d`, with 36 migrations and all prior checksums preserved. Production containers were preserved. The single-workspace Paystack acceptance window was closed after its one payment because the returned renewal amount differed from explicit consent. One verified initial payment and paid term remain; there is no accepted recurring subscription or renewal invoice. Exact evidence is in `evidence/provider-acceptance/2026-11-19/` and the hosted checkout report.

Turnkey's conditional approval remains unexecuted. No reusable creation grant was restored, no provider creation was submitted and no funds were moved. The customer-bound manual passkey handoff and independent timeout watchdog must be demonstrably connected before arming the reviewed one-off guard. There is therefore no effective Turnkey expiry or activity ID for this attempt. See `staging-wallet-activation.md` for the exact pending authority boundaries.

Collections, native payouts, treasury execution, sponsorship, CCTP, production Verified Outcomes and recovery execution remain unaccepted. Provider account access does not establish those integrations. Real-money execution and production Paystack collections remain disabled.

Local Rust, frontend, isolated PostgreSQL and SMTP checks are separate from hosted-provider acceptance. GitHub Actions did not start because the account's payment/spending limit requires attention; no hosted CI pass is claimed.
