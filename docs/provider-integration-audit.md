# Genuine provider integration audit

Scope updated by the founder on 17 November 2026: use Alchemy Solana Devnet and Base Sepolia, customer-controlled Turnkey signing, and Paystack **test mode**. These instructions authorize genuine external test environments. Production payments, live collections, unapproved tariffs and currency conversion remain disabled. The production/staging deployments and original Rust/PostgreSQL history are preserved.

## Baseline at the start of the audit

| Area | Actual repository state | Required integration |
| --- | --- | --- |
| Alchemy | No Alchemy credentials/configuration or native RPC transport. `crates/solana` and `crates/base` validate RPC-shaped fixtures; identity indexer routes and workers still use synthetic source pages. | Server-only HTTPS/WSS testnet configuration, chain identity verification, bounded RPC reads/broadcast, retained observations and provider evidence. Keep fixture workers out of hosted environments. |
| Turnkey | `crates/signer` implements an explicit fixture approval protocol, not native blockchain signing. Wallet provisioning returns no real address. | Provider-authenticated customer suborganizations, customer-owned root credentials, limited platform permissions, genuine wallet accounts and native transaction signing. Test unilateral platform signing, key export and policy escalation denial. |
| Paystack | New genuine HTTP transport initializes/verifies transactions, validates exact amount/currency/reference/metadata, persists encrypted signed webhooks, and creates append-only receipts/entitlements. It currently accepts live-mode keys only and implements manual prepaid terms. Hosted payments are disabled. | Staging-only test keys/domain verification, versioned proposed catalog, provider plan mapping, explicit recurring authorization, subscription/invoice reconciliation, cancellation and seven-day grace rules. No production activation. |
| Usage billing | Historical USD tariffs and billing collectors are explicitly illustrative fixtures. They cannot become the new catalog or proof of actual usage. | Founder-proposed USD catalog, canonical completed-operation accounting, monthly allowances for annually billed plans, separate authorized variable-usage invoices and no automatic variable collection. |

The current production and staging customer routes block all fixture financial operations. Actual identity, email, MFA, tenant membership and account records remain available. Alchemy/Turnkey access must be implemented as adapters inside the existing Rust application; a provider account or dashboard session alone is not a connected or tested service.

## Adapter implementation and dependency repair

The new `azums-providers` library is called by private operator commands in the existing `azums-api` executable. Alchemy uses fixed testnet HTTPS/WSS origins. Turnkey's documented P256 `X-Stamp` format is implemented with `ring` and exact-body verification tests; EVM public-key recovery uses `secp256k1`/libsecp256k1. The official `turnkey_api_key_stamper` 0.18.0 was evaluated but not retained because it pulled vulnerable `crypto-bigint` 0.5.5 through its elliptic-curve dependencies. The first audit failed on RUSTSEC-2026-0387; the corrected dependency graph reports zero advisories without exceptions. Local credentials retain the same public keys, encoded privately as PKCS8. After founder device approval, genuine Rust API authentication and the non-root quorum check pass. The indefinite provisioning proposal was never submitted. The founder subsequently authorized a one-hour unfunded proof: one genuine child was created, customer signatures and platform denials verified, and the temporary rule deleted. See the [scoped proof and cleanup evidence](turnkey-temporary-control-proof.md).

Sources: [Turnkey request stamps](https://docs.turnkey.com/api-reference/overview/stamps), [typed provider error categories](https://docs.turnkey.com/api-reference/overview/errors), [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html), [libsecp256k1 Rust API](https://docs.rs/secp256k1/0.31.1/secp256k1/).

## Configuration and ownership

- Alchemy: dedicated testnet application credentials, permitted Solana Devnet/Base Sepolia endpoints, bounded request/subscription budgets and server-only secret files. Verify the actual genesis/chain ID before observing or broadcasting. Two endpoints from one vendor do not establish independent-provider finality.
- Turnkey: parent organization, restricted provisioning credential, customer suborganization/root identity, wallet account IDs, permitted curves/paths, policy IDs and activity verification. Customer credentials and blockchain key material must not be provisioned into Azums server secrets. No platform root/quorum override, export or unrestricted signing authority.
- Paystack: test secret key, authenticated merchant account identity/currencies, provider test plan codes and test webhook configuration. The catalog currency remains USD. A different charge currency requires an explicit versioned quote and customer confirmation; no silent NGN conversion.

## Demo evidence required

Record genuine request/activity/transaction references, network identity, exact units, observed status/finality, negative authorization results and secret-free request commitments. Separate node connectivity, transaction retrieval, token observation, subscriptions, customer signing, transaction inclusion and production approval. Report unsupported/untested paths explicitly. No local simulated success may count as provider evidence.

## Pricing and cost findings

The supplied Launch/Growth/Scale prices are a **proposal**, not commercial approval. Turnkey currently publishes PAYG signing at $0.10/signature, 25 free signatures per account per month, and a 1K wallet limit. A one-signature-per-operation scenario costs $50/$300/$1,500 for the included Launch/Growth/Scale operations before account-wide free credits, RPC, payment processing, wallet capacity, screening and support. Collection-only operations may use no customer signature; cross-chain workflows may require multiple signatures while remaining one billable workflow. The analysis must model that mix and unsuccessful attempts rather than assuming every operation has the same cost.

Growth/Scale wallet allowances exceed the published PAYG wallet limit and need account/provider confirmation. Managed Secrets pricing is a different product and must not be substituted for wallet pricing. Enterprise "as low as" rates are not this account's contracted rates. Alchemy's reported $0.15 funding is not evidence of recurring per-customer cost.

Sources: [Alchemy testnet endpoints](https://www.alchemy.com/docs/reference/node-supported-chains), [Alchemy RPC and subscription compute costs](https://www.alchemy.com/docs/reference/compute-unit-costs), [Alchemy pricing](https://www.alchemy.com/pricing), [Turnkey pricing](https://www.turnkey.com/pricing), [Turnkey architecture](https://docs.turnkey.com/welcome), [Paystack subscriptions](https://paystack.com/docs/payments/subscriptions/), [Paystack API modes](https://paystack.com/docs/api/).
