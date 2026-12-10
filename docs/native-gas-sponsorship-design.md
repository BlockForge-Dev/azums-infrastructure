# Native gas sponsorship implementation boundary

The Solana implementation is now wired into canonical native admission, customer-first signing, original dispatch checks, finalized fee accounting and the Lovable customer screens. Isolated PostgreSQL checks and a network-isolated 188-table restore have passed; full regression checks are in progress. It is not activation of a provider permission, signing key, funded fee account or budget. Customer asset authority remains with the customer's wallet. Base paymaster execution is a separate account-abstraction integration; an EOA fee quote is not a paymaster.

## Solana protocol

Extend the existing `SolanaUsdcTransfer` with an optional fee-payer identity. Omit absent fields during serialization so previously retained plans and their digests remain valid. Existing one-signature transactions keep their exact encoding. A sponsored transaction contains one TransferChecked instruction and six distinct accounts in this order: company fee payer, customer owner, source token account, destination token account, official Devnet USDC mint, SPL Token program. Its header is two required signatures, one read-only signed account and two read-only unsigned accounts. The instruction uses source/mint/destination/customer indices 2/4/3/1. The company signer has no token authority and no instruction may transfer SOL or create an account.

Verify the customer signature over the exact frozen message before asking the separate company fee signer to sign. A one-signature sponsored message must never become a `VerifiedTransaction`. Verify both signatures before constructing the two-signature wire transaction. Its original transaction ID is the first, company fee-payer signature. Signed-plan reconstruction and receipt validation must verify both signatures, the exact message, both token-account deltas and the fee-payer-only native balance change. The existing original dispatch fence remains the only network-submission path.

The existing Turnkey request still signs with the customer's address and customer passkey. No platform user becomes a customer root, signer, exporter or recovery authority. The company fee signer is a separate liability. Any local company-key adapter must be restricted to Solana Devnet and purpose-bound private configuration, with no default key, no frontend secret and no production signing capability. Real secret provisioning and testnet funding require later review; local tests use isolated known keys only.

## Authoritative budgets

Company authorization must come from reviewed operator configuration, not a customer API request. Require a finite approval ID and expiry, exact lamport caps, a fixed public fee payer, an overall daily cap and explicitly allowed organizations with individual caps. Missing, expired, changed or revoked approval prevents new sponsorship. A customer can choose a lower opt-in budget but cannot allocate company funds to itself without the operator allocation.

Reserve maximum approved fees atomically in PostgreSQL during original financial admission. Check global company balance and outstanding reservations across organizations, plus company and tenant daily limits. Use a consistent organization-then-company locking order in every path. Customer USDC reservations remain customer liabilities; sponsored lamports must not be reserved against the customer's SOL balance. The original approval identity, fee payer, limit, balance observation and budget day remain immutable.

Before signing and dispatch, recheck current approval, customer authority, manual review holds, expiry, original message identity, fresh fee quote and company balance coverage. Do not replace the original message, refresh its signed blockhash or re-sign an uncertain customer request. Local deterministic company signing must not release or expose a usable sponsored transaction before its original durable admission is committed. Provider-backed company signing would require its own durable original-activity fence and explicit permission approval.

Unsigned cancellation/expiry can release a reservation only when the existing financial state machine proves no signing or dispatch attempt. Signed and uncertain originals retain reservations. Finalized success or failure consumes actual observed fees without counting a failed payment as successful usage. Fees above a reviewed budget must remain truthful evidence and trigger review; never truncate them, reject real settlement facts or pretend the fee was refunded. Fee reimbursement is not authorized customer billing without separately approved terms.

## Acceptance

- Exact two-signature message and wire identity; one signature, wrong signer, changed recipient/amount/mint/program/blockhash and unexpected native value movement rejected.
- Existing one-signature plans, signatures, observations and original digests remain readable.
- Fresh source/token/destination/network/fee-payer evidence, exact native units and zero-customer-SOL sponsored admission.
- Concurrent tenant/global budget admission, immutable original replay and no implicit UTC rollover allowance.
- Approval revocation, policy changes, lost acknowledgments, process interruption, uncertain signing/dispatch and finalized failure preserve the original financial boundaries.
- Actual Rust schemas, typed TypeScript requests, the Lovable Gas/Payouts screens and restricted administrative monitoring.
- Isolated database restore and genuine funded Solana Devnet acceptance separately recorded.

## Base paymaster prerequisites

A genuine Base paymaster requires a customer-controlled smart account, reviewed account implementation/factory and EntryPoint version, on-chain ownership/code checks, bundler/paymaster protocols and provider-approved sponsorship policy. Preserve original user-operation identity separately from its eventual network transaction. Never label an EOA transfer or company-funded ETH transfer as paymaster execution. Implement this additively in the existing Rust financial engine, preserving customer ownership, original dispatch fences and exact fee budgets. No smart-account deployment or provider policy is authorized by this design document.


## Implemented local scope (migration 0054)

`native_company_fee_approvals` retains public allocation snapshots. `native_gas_policies` stores immutable customer revisions. `native_company_fee_reservations` binds one exact native transfer and retains uncertain liability across UTC rollover. A payer-wide advisory lock serializes competing organizations even at midnight. Finalized fee observations consume the actual lamports; an over-budget actual charge closes into review. Unsigned cancellation requires zero signing and dispatch attempts.

Customer signatures are cryptographically checked and encrypted in `native_company_fee_customer_proofs` before company signing. Missing or changed company approval preserves the original customer proof and signing fence. Reconciliation can finish the same original; it never requests another customer signature. Completed encrypted signatures reconstruct without reading a company key. The original Solana message and blockhash never change.

A Solana transaction ID is its first signature. Sponsored transfer, recovery and outcome projections therefore omit that ID before the irreversible dispatch fence. Raw co-signatures and complete executable wires are never returned to customers before dispatch. Internal reconciliation retains the original identity.

`GET .../native/gas` returns only the authorized tenant's allocation, policy and bounded reservation history. `POST .../native/gas/policy` requires original idempotency, a current owner or administrator, MFA and payout write/approval scopes. Customers can lower approved allowances or pause them; they cannot allocate company funds. No API creates or uploads a company key. Operator configuration is optional, purpose-bound, staging-only and finite; this work provisions no actual operator key or funded account.

Payouts, batch intents and manual/automatic unsigned sweeps can explicitly request Solana sponsorship. Legacy intents omit false/absent fields and preserve original serialization and hashes. Base requests fail closed until a genuine smart-account/paymaster integration exists. The restricted infrastructure projection reports actual reserved lamports and fee exceptions.

The local storage check covers cross-tenant balance contention, zero customer SOL, company-key interruption, changed approval rejection, concurrent original completion, hidden pre-dispatch IDs, failed finalized fee consumption, unsigned release and immutable restored evidence. These are isolated protocol/storage checks. RPC identity, actual funding, device-owned wallets, external dispatch and production safety are separate acceptance gates.


## Cancellation and expiry serialization

Admission, unsigned cancellation and expiry all acquire the organization lock before the company fee lock. Expiry closes at most 100 original requests per tick, each in its own transaction so a workspace with multiple historical fee payers cannot invert payer lock order. A current unsettled Solana request is checked before another reservation is created and returns an explicit conflict. Nonterminal state updates do not acquire the fee-closure lock. Original signing and dispatch fences are unchanged.

The integrated PostgreSQL check races cancellation against a new exact request from the same Solana wallet. It accepts either the known original conflict or one subsequently admitted replacement, never a database deadlock/error or duplicate unsettled liability. Complete encrypted signatures remain readable after the company configuration file disappears; this does not authorize another customer signature or dispatch attempt.


Local checkpoint: [validation and remaining acceptance](../evidence/local-financial-acceptance/2026-11-20/native-sponsorship/README.md). This does not certify the full platform or activate any company budget, key or account.


The [Base paymaster integration record](native-base-paymaster.md) now documents the pinned UserOperation codec, read-only account ownership boundary and bounded provider quote adapter. These later protocol changes are under local validation; the complete Base financial journal, budget, signing/dispatch, receipt and Lovable execution workflow remain incomplete.
