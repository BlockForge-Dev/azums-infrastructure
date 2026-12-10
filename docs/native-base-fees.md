# Base native fee evidence and budgets

Native USDC transfers retain the customer-signed original nonce, calldata, gas price and gas limit. Read-only preparation now obtains a block-bound quote from OP's fixed GasPriceOracle predeploy. The quote covers execution gas, estimated L1 data and estimated operator fees. It binds the exact unsigned bytes, expires after sixty seconds and never claims an on-chain cap.

Canonical admission requires the complete quote to fit the reviewed fee budget and the current policy to contain explicit Base fee-estimate consent. Migration 0052 defaults existing policies to no consent. Solana policies remain usable without accepting Base terms. The Lovable transfer policy and review dialog disclose the distinction between an estimate and the eventual network charge.

Before submission Rust rechecks source ownership, nonce, balances, all retained reservations, the original message's fresh complete fee estimate, policy consent and review holds. It never signs a replacement message. A Base EOA cannot enforce a hard cap on future L1 or operator charges; an acceptable quote is not such a guarantee.

After finalized success or failure, an independent read verifies the original signed transaction and receipt again. L1 fee comes from its receipt; operator fee is read at that same canonical block. Unknown refund semantics, incomplete responses or changed block identity remain unresolved. Migration 0051 stores extra evidence append-only, with fenced ninety-second leases, bounded automatic attempts and explicit manual read-only reconciliation. A worker does not submit or sign anything during fee reconciliation.

Complete fee evidence can enrich the current view without rewriting the original finalized evidence, billing effects or already signed as-of receipt. Conflicting economic evidence enters review. Terminal scheduling and fee evidence cannot be reset or deleted. A failed transaction still contributes zero successful payment operations while retaining its network fee.

The protocol follows the primary [OP GasPriceOracle contract](https://github.com/ethereum-optimism/optimism/blob/develop/packages/contracts-bedrock/src/L2/GasPriceOracle.sol). Genuine provider fee acceptance and customer risk approval remain separate from isolated arithmetic and storage tests.
