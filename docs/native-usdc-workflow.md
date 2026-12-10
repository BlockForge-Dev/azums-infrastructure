# Native USDC implementation and remaining acceptance

The existing Rust provider crate now contains native USDC message encoders,
customer-signature verification, read-only preparation and correlated receipt
observations for Solana Devnet and Base Sepolia. These are provider primitives;
they do not create customer wallets, authorize a payment, post a financial ledger
entry or enable an HTTP financial product. The Lovable TypeScript interface,
existing identity service, PostgreSQL records and financial state machines remain
the integration targets.

## Exact asset and transaction binding

Amounts are canonical positive integer strings in **six-decimal raw USDC units**.
`1000001` means `1.000001 USDC`; no floating point or two-decimal currency
conversion is used. The encoder has a 100-USDC staging ceiling, which grants no
entitlement, spending limit approval or permission to execute a transaction.

Asset identifiers reuse the existing balance adapter constants:

| Network | Token | Native fee asset |
| --- | --- | --- |
| Solana Devnet | `4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU` | SOL |
| Base Sepolia, chain 84532 | `0x036CbD53842c5426634e7929541eC2318f3dCF7e` | ETH |

The [Circle contract registry](https://developers.circle.com/stablecoins/usdc-contract-addresses)
identifies these testnet assets. They have no mainnet financial value. USDT is not
silently substituted or claimed as connected.

Solana encodes one legacy SPL `TransferChecked` instruction, with the fixed mint,
token program, exact source/destination token accounts, customer authority and
six-decimal amount. Genuine existing account reads must match each expected
owner, initialized state, mint and precision. Frozen, delegated, native, missing,
stale or conflicting accounts fail preparation. The implementation does not
guess associated-token-account addresses or create an account. The customer
Ed25519 signature must match the exact original message and recent blockhash.
See the [SPL instruction source](https://github.com/solana-program/token/blob/main/interface/src/instruction.rs).

Base encodes an ERC-20 `transfer` to the fixed USDC contract, with **zero ETH
principal**, exact calldata, nonce, gas terms and the EIP-155 test-chain binding.
Recovered customer identity, low-S signatures and valid parity are required.
Existing ETH transfer verification shares the same signature verifier; its
regressions remain passing. See [ERC-20](https://eips.ethereum.org/EIPS/eip-20)
and [EIP-155](https://eips.ethereum.org/EIPS/eip-155).

## Receipt observations

The Alchemy adapter verifies network identity before preparing or observing a
transfer. Preparation is read-only and does not reserve a nonce or authorize
signing. The existing financial admission transaction must perform those steps
before this primitive can support payouts.

Base observations bind the original signed transaction bytes and hash, recovered
sender, chain, contract, zero native value, calldata, receipt status, block,
transaction index and one exact USDC Transfer event. Missing events, false-return
transfers, partial/wrong amounts, wrong recipients/assets, removed or duplicate
logs and inconsistent inclusion records fail. A finalized-head read and a second
inclusion-block read check provider consistency.

Solana observations require the exact original serialized signed bytes, successful
execution, reported finalized signature status and consistent slot. Both token
balance deltas must equal the authorized amount under the expected owner, mint,
token program and decimals. Unexpected loaded accounts or native-value movement
fail. Signature status is re-read before returning.

These checks produce `single_provider_reported_finalized` observations with
`ledger_credit_created=false`, `billing_operation_created=false` and
`independent_finality_certified=false`. They are not independent consensus proofs
or customer-facing settlement receipts. They must not be fed into legacy fixture
payment handlers or counted as completed billable operations.

## Acceptance and remaining wiring

| Module | Accepted evidence | Still required |
| --- | --- | --- |
| Exact native encoding | Local wire vector, precision and staging-boundary tests | Genuine prepared-message acceptance against customer-bound provider accounts |
| Customer signatures | Local Ed25519 and ECDSA verification; changed intent, wrong signer, high-S and invalid scalars rejected | Real customer-controlled Turnkey signing with no platform signing authority |
| Receipt validation | Local failed/missing/partial/duplicate/wrong-asset/finality cases rejected | Genuine authorized transfer, inclusion/finality readback and fault scenarios |
| Wallet | Real public customer passkeys accepted; scopes closed safely | Complete provider/device creation, ownership binding and actual balance observations |
| Native financial admission | Existing financial state machines retained | Canonical native wallet/source bindings, idempotent admission, nonce/holds, limits and risk controls |
| Durable dispatch | Existing safety rules retained | Persist exact approved provider message and uncertainty before any external signing/broadcast effect; reconcile original requests without blind retries |
| Collections and checkout | Existing amount/expiry/partial-payment models retained | Genuine backend-issued receiving destinations, QR, observations, ledger settlement and webhooks |
| Payouts, treasury and sponsorship | Native token primitives implemented | Connect through approved canonical financial dispatch, real fee budgets and customer authorization |
| Billing and outcomes | Existing exact billing and provenance rules retained | Count only accepted completed workflows; reconcile actual invoices and native outcomes |

The wallet's approved replacement ended before device submission; its consumed
guard stays closed. See [the wallet checkpoint](staging-wallet-activation.md).
Only an unfunded creation was approved. Genuine test-token funding/signing needs
a separately bounded authorization after customer control is proved. Production
money and Paystack collections remain disabled. No new mock records or sample
payment destinations are introduced by this module.

The provider code is locally validated work pending deployment; the hosted wallet
correction is separately recorded at source `436b5aa1283597d8eddb257211be90a654259b69`.
See [local native validation](../evidence/native-usdc/2026-11-20/local-validation.json).

Local validation reports 147 passing Rust tests, three explicitly ignored
database suites, 25 provider tests (13 new USDC tests), warnings-denied workspace
Clippy, formatting, generated contract checks and the credential-pattern gate.
Committed source bytes match the recorded validation hashes.

The implementation was published as
[`cd8318e`](https://github.com/BlockForge-Dev/azums-infrastructure/commit/cd8318e6e3d4f46ff9360ff02d9f2f4b8444023d).
GitHub created five runs with seven jobs for that exact source, but all seven
were blocked before executing a step by the account billing/spending-limit
condition. This is not a hosted CI pass. Account settings and runner permissions
were not changed. See [hosted check evidence](../evidence/native-usdc/2026-11-20/hosted-ci.json).
