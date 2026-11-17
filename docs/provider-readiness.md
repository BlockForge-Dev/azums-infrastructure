# Provider readiness matrix

Statuses are independent: an account can exist while credentials are not configured, connectivity is untested or production approval is absent. Updated from actual provider evidence on 18 November 2026. Local connector checks do not imply hosted product readiness.

| Provider / capability | Account | Azums configuration | Connected | Tested | Production approved |
| --- | --- | --- | --- | --- | --- |
| Alchemy Solana Devnet | PAYG verified | Dedicated Azums Staging app; only two test networks enabled; private local key | Yes, genuine Rust RPC | Genesis, finalized slot, official USDC supply/decimals, transaction and finalized status retrieved | No |
| Alchemy Base Sepolia | Same account | Dedicated testnet app | Yes, genuine Rust RPC | Chain 84532, head/finalized block, official USDC decimals, transaction/receipt block binding | No |
| Alchemy subscriptions | Node API and Websockets enabled; other app services disabled | Fixed-host bounded WSS adapter | Yes, both networks | Genuine acknowledgment + notification + explicit close; 174 / 1929 bytes in this sample | No |
| Turnkey customer wallet provisioning | Dashboard verified | Separate private platform/customer P256 credentials; non-root service-user form prepared | Waiting for founder's device passkey approval | No provider provisioning proof yet | No |
| Turnkey customer-only signing | Parent account is not custody proof | Native message verification implemented; root isolation and genuine signing/export/escalation denial remain required | Not yet | Local native signature-binding tests pass; provider custody proof absent | No |
| Paystack test subscriptions | Authenticated test API verified | Private test key captured; six exact USD proposed plans requested by the integration design | Test API connected; USD plan preparation blocked | Provider returned HTTP 400: "USD not a supported currency". No application checkout, subscription or invoice lifecycle demonstrated | No |
| Paystack live collections | Ready account reported; eligibility/currency approval unverified | Deliberately disabled | No | No | No |
| Proposed USD catalog | Founder proposal received | Rust-owned exact-cent configuration, public pricing route and proposed-plan UI implemented | Not applicable | Arithmetic/overflow checks; signing cost scenarios show unvalidated economics | No |
| Compliance/screening | No external provider supplied | Not connected | No | No | No |

Customer test credentials, provider API keys, signed request stamps, raw authentication records and reusable Paystack authorizations must not appear in this document or committed evidence. Update each state only from retained provider evidence. An end-to-end demonstration requires genuine provider responses and testnet transactions, with exact remaining gaps listed separately.

Evidence: [Alchemy observations](../evidence/providers/2026-11-18/alchemy-testnet-observations.json), [Rust Paystack preflight](../evidence/providers/2026-11-18/paystack-rust-preflight.json), [exact USD rejection](../evidence/providers/2026-11-18/paystack-usd-rejection.json), [cost model](../evidence/providers/pricing/analysis.json). The Launch plan attempt was not repeated; a separate one-time Growth configuration request established the exact provider error. Both are test configuration, not customer payments.

End-to-end status: **incomplete**. Genuine read/subscription observations have been demonstrated. Customer-controlled funded wallet transfers await Turnkey approval and custody proof; Paystack checkout awaits supported currency terms. No fabricated receipts, customer balances, paid subscriptions or production approval substitute for these missing steps. USDT testnet, compliance, native hosted financial workflows and independent finality remain unverified.
