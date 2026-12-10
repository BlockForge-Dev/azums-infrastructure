# Native Solana USDT integration boundary

Status: proposed implementation boundary; native USDT financial processing is not implemented or accepted. This document does not enable any network, change a wallet permission, configure a provider or authorize signing/broadcasting.

The current genuine native runtime admits Solana Devnet USDC and Base Sepolia USDC. The historical mainnet asset registry already identifies Solana USDt, but its operation flags are false. A registry entry and historical fixture tests do not constitute a connected native financial workflow.

## Exact asset and network

Tether's [official protocol listing](https://tether.to/en/supported-protocols/) publishes mint `Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB` for Solana USDt. The current registry binds it to Solana mainnet, six decimals, the original SPL Token program and a u64 raw-unit bound. No official Devnet deployment has been established in this work. Reusing that address on Devnet or creating a private mint would not establish genuine Tether issuance there.

Native support therefore requires explicit mainnet network handling. It cannot be implemented safely by changing a UI symbol, replacing the Devnet USDC mint, enabling the unsigned historical manifest or reusing a testnet policy.

## Required changes within the existing platform

1. Add an explicit reviewed mainnet asset/network capability to the existing provider boundary and journal, with real-money execution disabled. Preserve current Devnet/Sepolia contracts. Network identity, exact issuer mint, token program and observed decimals must agree.
2. Provision or explicitly bind the customer's existing Solana key to the new network through the existing wallet model. Do not silently promote a Devnet enrollment into mainnet payment authority. Preserve the customer's sole root/signing control and require the exact customer signature for every transfer.
3. Add asset-specific token-account discovery, balance/receipt observation and original TransferChecked encoding. Reject frozen/delegated/wrong-mint/wrong-program accounts, changed block/transaction identities and decimal mismatch. Missing destinations remain missing; no sample address or invented token account is allowed.
4. Extend canonical receiving orders, checkout, payouts, bounded batches, treasury proposals, recovery, receipts, webhooks and billing within the same PostgreSQL journal. Token principal must be separated by network/asset; shared SOL/rent liabilities must aggregate every applicable asset. Existing USDC/CCTP reservations must remain conserved.
5. Require actual supported-network screening and an approved financial risk policy for mainnet admission. The current `testnet_unscreened_acknowledged` decision cannot authorize mainnet. Intelligence observations must not be mislabeled as sanctions clearance or a provider guarantee.
6. Keep mainnet signing/submission and any company fee payer behind separate finite operator approvals. Existing Devnet signer files, gas budgets, provider credentials and execution switches must not implicitly activate mainnet.
7. Extend typed OpenAPI/TypeScript contracts and the existing Lovable screens with exact asset-aware amounts and explicit network availability. Preserve Paystack fiat minor units and USDC-only CCTP. Do not bill a USDT transfer as a CCTP workflow.

## Local acceptance before any activation review

- Official mint/network/decimals and token-account rejection vectors; exact amounts above the JavaScript integer boundary and u64 overflow checks.
- Exact original customer signature/message binding, original lookup, failed-finalized and uncertain-result recovery, with no blind retries or replacement transaction.
- Concurrent multi-asset principal admission and shared SOL/rent budgets; one canonical completion/outbox/usage effect.
- Partial, late and overpaid checkout states; asset-aware signed receipts and immutable invoice snapshots.
- Actual Rust response contracts, tenant/scoped-key/MFA checks, Lovable workflow tests and a network-isolated restore containing USDT records.
- Synthetic projections must remain explicitly isolated; none may count as a genuine deposit, official Devnet USDT deployment, mainnet provider approval or production certification.

Genuine mainnet ownership, funded receipt/transfer acceptance, screening coverage, provider/regulatory approval and production reliability remain subsequent review gates. No such action is authorized or performed by this document.

## Authorized isolated test asset

On 21 November 2026 the founder authorized fake funds and providers for local testing. Migration 0064 and the feature-gated SPL codec add a distinct `TEST_USDT` asset, exact six-decimal balances, receiving accounts, payout/batch/treasury admission, company fee sponsorship, original finality and signed company outcomes. Its test mint is an internal identity in the loopback ledger; it is not a public Tether deployment. No profile is seeded and normal services reject test-token admission.

The [local provider test system](local-provider-test-system.md) tests this codec through the actual native handlers. Local USDC and TEST_USDT reserves are separate; their native gas liabilities remain shared. Test transactions retain local provenance, including locally prepared USDC. The normal external RPC client rejects them. The independent receipt verifier rejects TEST_USDT unless the caller supplies both the trusted QA issuer/context and the explicit isolated-test option.

This is test-asset processing support. It does not change the official USDT/mainnet prerequisites above, enable a public USDT deposit flow or certify Tether issuance.

The completed [isolated local acceptance report](../evidence/local-financial-acceptance/2026-11-21/local-funded-system/README.md) records funded TEST_USDT processing through the native financial handlers, asset-aware API/UI checks and restore of the resulting records. The test-token outcome independently verifies only with explicit isolated-test opt-in. The normal service feature graph excludes this harness. Official USDT prerequisites remain unchanged.
