# CCTP source preflight and event retention: local checkpoint

**The complete platform and twelve-area list remain incomplete.** This packet validates local provider protocols, not a customer CCTP execution workflow or genuine funded route.

Current source `e55016ef03728f23935c4e921134774cfc0b29353e05d9ae60cf3da3143c6d4e` passes 251 regular Rust tests, including 113 provider tests and 46 CCTP cases. Ten new cases cover source state, amount and fee bounds, fixed unsigned simulation, original event retention, exact customer signatures and archive isolation/tampering. All six recorded gates pass: format, workspace Rust tests, workspace Clippy with warnings denied, actual Rust/OpenAPI contract checks, provider frontend contract checks and secret-pattern scanning. Four infrastructure tests remain ignored in this run; their prior separately exercised evidence is in the broader checkpoint. They were not silently counted as newly exercised.

Changes since the parent-outcomes checkpoint are confined to seven Rust provider files; the Rust HTTP application, existing financial journal, migrations, OpenAPI and Lovable frontend remain byte-identical. The new source adapter and event archive do not enable a customer CCTP creation or signing route.

The source adapter verifies exact Solana Devnet identity; the finalized original blockhash and atomic canonical messenger/transmitter/program-data, remote mapping, active minter, local USDC burn limit, official initialized six-decimal mint, undelegated customer token account, ordinary customer fee payer, absent denylist and absent original event address. The Circle V2 minimum-fee calculation uses integer division by 10,000,000 and a one-unit minimum for nonzero rates. It checks the two-signature exact message fee and 428-byte event rent against separate caller budgets, payer SOL, a nonexpired original blockhash and a fixed read-only unsigned simulation with no replacement blockhash and the existing 200,000-unit single-instruction limit. It does not claim that these estimates are finalized costs or prove destination readiness.

The event archive encrypts one non-wallet event seed plus the exact original burn using AES-256-GCM, random nonces and domain-separated AAD derived from staging organization, parent, source leg and original message digest. It exposes neither seed export nor arbitrary signing. Recovered material verifies the exact customer Ed25519 signature before producing the event signature. An old archive cannot renew customer authorization. Repeated local completion produces the same original transaction. This still requires durable runtime retention of the original customer signing result and immutable event archive, along with ordinary authorization, limits and dispatch fences before it may be used financially.


Primary protocol references, pinned to Circle commit b37d577fc1dc317ce9bc0316c5063afe38744ce3:
- https://github.com/circlefin/solana-cctp-contracts/blob/b37d577fc1dc317ce9bc0316c5063afe38744ce3/programs/v2/token-messenger-minter-v2/src/token_messenger_v2/state.rs
- https://github.com/circlefin/solana-cctp-contracts/blob/b37d577fc1dc317ce9bc0316c5063afe38744ce3/programs/v2/token-messenger-minter-v2/src/token_minter_v2/state.rs
- https://github.com/circlefin/solana-cctp-contracts/blob/b37d577fc1dc317ce9bc0316c5063afe38744ce3/programs/v2/token-messenger-minter-v2/src/token_messenger_v2/instructions/deposit_for_burn.rs
- https://github.com/circlefin/solana-cctp-contracts/blob/b37d577fc1dc317ce9bc0316c5063afe38744ce3/programs/v2/message-transmitter-v2/src/state.rs
- https://github.com/circlefin/solana-cctp-contracts/blob/b37d577fc1dc317ce9bc0316c5063afe38744ce3/programs/v2/message-transmitter-v2/src/events.rs
- https://github.com/circlefin/solana-cctp-contracts/blob/b37d577fc1dc317ce9bc0316c5063afe38744ce3/programs/v2/token-messenger-minter-v2/src/lib.rs
- https://solana.com/docs/rpc/http/simulatetransaction
- https://solana.com/docs/core/fees

Remaining local core implementation: customer CCTP financial runtime, destination capacity precheck, durable original signature retention and attestation workers; full Base account/paymaster financial runtime; accepted-network screening; native USDT. Genuine device/wallet/funded/provider and production acceptance stay separate. Do not reactivate old creation attempts.


The frontend, HTTP application, migrations and public API contracts remain byte-identical to the [previous broader checkpoint](../parent-outcomes/README.md); its 133 frontend tests, build, fourteen backend gates and isolated restore belong to that original source and run. No frontend build, new financial SQL acceptance or restore is claimed for this provider-only increment. The private source ZIP passes CRC and every file digest, with no deleted files. Exact inputs, counts, scope flags and snapshot hash are in [validation.json](validation.json).
