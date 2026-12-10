# Native Base paymaster integration

Migration 0063 connects Base sponsorship to the existing Rust financial journal and Lovable Gas/Payouts screens. The [current local checkpoint](../evidence/local-financial-acceptance/2026-11-21/native-base-runtime/README.md) passes fourteen backend gates, 262 regular Rust tests, 37 Rust/OpenAPI response checks, 146 frontend tests, TypeScript, lint, build and a network-isolated 209-table restore. No provider policy, customer signature request, sponsorship charge, broadcast, funding or deployment has been performed by this local work. Operator activation and genuine funded acceptance remain separate; all execution flags remain off.

## Protocol boundary

The encoder supports Base Sepolia chain 84532, EntryPoint 0.7 and an already-deployed, single-owner LightAccount 2.0.0. The source release is pinned to `dd4187d1d50751cd2b7a6d6079d87c3114b32f98`. It permits one exact six-decimal USDC transfer through `execute`, zero native value and the default nonce lane. Factory deployment, arbitrary calldata, token approvals, ownership changes, upgrades and alternative account versions are excluded.

All financial integers remain canonical strings. The encoder binds gas fields and paymaster data into the packed UserOperation hash, with a separate EIP-191 customer signing preimage and LightAccount EOA signature-type prefix. Public signature checking requires the exact owner, recovery parity and low-s signature. The UserOperation hash remains distinct from the eventual bundler transaction hash. A checked signature is not a receipt or financial admission.

The fixed isolated vector in `crates/providers/fixtures/native-userop-v07.json` was independently calculated using OpenSSL Keccak-256. Tests compare the complete calldata, paymaster packing, hash, signing preimage, digest and prefund ceiling. These are protocol vectors, not provider or customer acceptance.

## Fresh account and provider boundaries

An opaque ownership snapshot requires genuine finalized RPC reads of the owner EOA, deployed proxy, implementation slot, fixed factory derivation, account owner, EntryPoint, default nonce and separate smart-account balances. Contract bytecode must match explicit operator-reviewed hashes. All observations bind one finalized block and reject a changed block. Review files expire within 24 hours; snapshots expire after 60 seconds. Exact approval content is hashed, so retaining an approval ID while changing its contents cannot reuse the original snapshot.

A private Gas Manager policy contains its provider policy identifier, approved paymaster, expiry and finite per-request prefund ceiling. The financial engine must still persist tenant/global budgets and an original provider-request fence before calling the adapter. A missing reply must not trigger an automatic repeat.

The adapter makes one fixed Base Sepolia `alchemy_requestGasAndPaymasterAndData` call and validates the exact v0.7 response. The provider cannot replace the account, owner, nonce, recipient, token call or request budget. Legacy response shapes, unexpected fields, malformed quantities, a different paymaster and excessive fees are rejected. A quote remains separate from actual gas coverage, customer signing authority and settlement. Private policy identifiers and estimation signatures are omitted from public binding documents.

## Remaining financial integration

- Registration of existing deployed customer-controlled accounts is implemented in migration 0057 and the existing Lovable Gas screen. First smart-account deployment and funded acceptance remain separate requirements.
- Reserve smart-account USDC separately from EOA balances, while preserving organization-wide limits, existing payout/batch/treasury controls and billing rules.
- Persist tenant/global company fee budgets, original quote-request admission and uncertain provider results.
- Retain one immutable customer request, signature, UserOperation hash and irreversible bundler dispatch fence in the existing financial journal.
- Reconcile the original EntryPoint operation, inclusion block, nonce, success, exact token effects and actual sponsorship cost. Failed execution creates no successful-payment usage; uncertain execution cannot authorize a replacement.
- Connect actual Rust contracts to the existing Lovable Gas and Payouts screens and restricted monitoring, then exercise concurrent admission, revocation, lost replies, restart and restore scenarios.
- Complete separately reviewed deployment, account ownership, approved policy/budget, funded staging and recovery acceptance before asserting a connected workflow.

## Primary references

- [Alchemy deployed contract addresses](https://www.alchemy.com/docs/wallets/smart-contracts/deployed-addresses) and [LightAccount versions](https://www.alchemy.com/docs/wallets/smart-contracts/other-accounts/light-account).
- [Pinned LightAccount release](https://github.com/alchemyplatform/light-account/releases/tag/v2.0.0), [its signature behavior](https://github.com/alchemyplatform/light-account/blob/dd4187d1d50751cd2b7a6d6079d87c3114b32f98/src/LightAccount.sol), and [factory derivation](https://github.com/alchemyplatform/light-account/blob/dd4187d1d50751cd2b7a6d6079d87c3114b32f98/src/LightAccountFactory.sol).
- [EntryPoint v0.7 packed operation specification](https://github.com/eth-infinitism/account-abstraction/blob/v0.7.0/contracts/core/UserOperationLib.sol).
- [Alchemy gas and paymaster response contract](https://www.alchemy.com/docs/wallets/api-reference/gas-manager-admin-api/gas-abstraction-api-endpoints/alchemy-request-gas-and-paymaster-and-data).

## Source-bound local registration checkpoint

The [registration checkpoint](../evidence/local-financial-acceptance/2026-11-20/native-base-registration/README.md) passes 228 regular Rust tests, 131 frontend tests, all fourteen backend and four frontend gates, twenty-six actual Rust/OpenAPI response checks and a network-isolated restore of 195 tables. Five authenticated source archives and two independently verified company receipts survive the restore. Admin wallet monitoring includes smart-account registrations; payments monitoring shows one cross-chain parent and excludes internal legs. This evidence binds its recorded source and does not certify later changes, funded routes, full financial integration or production.

## Original operation reconciliation

The provider layer now authenticates a retained original UserOperation with a backend AES-256-GCM envelope bound to the authorized tenant, original transfer and operation hash. Its exact LightAccount customer signature, historical code review, nonce and original owner observation remain separate from any current permission. Recovery can inspect that original after the admission review expires; it cannot renew ownership, sign or submit.

The read-only Alchemy adapter treats a missing receipt as unresolved. A successful bundle alone is insufficient. A bounded canonical v0.7 `handleOps` decoder requires one exact original operation and signature. Its ordered EntryPoint event inventory, reviewed inclusion code, finalized block, bundle membership, paymaster, nonce, execution result and original USDC log positions must agree. Other operations in the same bundle may use the same account without becoming this payment. A failed operation records zero transferred USDC and its actual EntryPoint paymaster charge; the explicit exhausted-prefund event is handled separately. EntryPoint charges do not assert a complete OP-stack fee or a provider invoice.

These provider checks are isolated protocol evidence. Migration 0063 now supplies the financial journal described below; its local checks must pass independently. Neither protocol vectors nor synthetic journal projections certify genuine funded acceptance. Execution remains gated.

References: [pinned EntryPoint v0.7 implementation](https://github.com/eth-infinitism/account-abstraction/blob/v0.7.0/contracts/core/EntryPoint.sol), [its event interface](https://github.com/eth-infinitism/account-abstraction/blob/v0.7.0/contracts/interfaces/IEntryPoint.sol), [ERC-7769 receipt semantics](https://github.com/ethereum/ERCs/blob/master/ERCS/erc-7769.md), [Alchemy original receipt lookup](https://www.alchemy.com/docs/wallets/api-reference/bundler-api/bundler-api-endpoints/eth-get-user-operation-receipt), and [Solidity ABI offsets](https://docs.soliditylang.org/en/latest/abi-spec.html).


## Original financial journal and operator configuration

`GET native/gas/base` exposes only the authorized workspace's allocation, policy, requests, retained liabilities and accepted EntryPoint charges. `POST native/gas/base/policy`, `POST native/gas/base/payouts` and `POST native/gas/base/requests/{id}/close` use existing session/API authorization. Every mutation requires payout read/write/approval and human MFA. Preparing a payout additionally requires wallet read access. Request identities and exact financial strings are defined by Rust/OpenAPI.

The operator must independently review three private files: `AZUMS_BASE_ACCOUNT_CODE_FILE`, `AZUMS_BASE_GAS_POLICY_FILE` and `AZUMS_BASE_GAS_ALLOCATION_FILE`. The allocation binds the exact provider approval digest, approved paymaster, reviewed `alchemy_v07_company_native_only` profile, paymaster runtime-code SHA-256, expiry, finite company budget and explicit tenant ceilings/request quotas. Approval IDs cannot be reused with changed contents. Runtime code is read at the owner snapshot before a quote and again before submission; its observation is retained. A code hash does not establish semantics by itself: review must cover customer-token charging, proxy/upgradability controls and the applicable provider policy. No such genuine policy or code approval is created by local tests. Extended ERC-20 charge payloads are rejected; only the selected 97-byte native-only paymaster-data layout is admitted.

One organization lock and a company budget lock protect USDC principal and company wei reservations. Ordinary EOA liabilities remain separate from smart-account USDC. Outstanding liabilities survive UTC midnight and approval rotation. A durable one-attempt quote claim precedes the potentially billable provider call. A lost or rejected quote response retains its original identity and quota history; the application does not blindly request another quote. Closing an unlinked quote neither submits a transfer nor asserts a provider-credit refund.

The original operation uses the existing native transfer, policy, customer passkey, signing-activity journal and irreversible dispatch fence. The registered owner signs the exact EIP-191 preimage. The frontend binds the reviewed transfer ID, recipient, asset, amount and UserOperation hash before requesting its passkey. A quote neither signs nor submits. New signing requires the current original gas allocation and policy. A known original customer proof is retained even after authority expires, with a separately authenticated admission archive and signed original archive. Recovery never renews authority or replaces the operation.

Only one `eth_sendUserOperation` may follow a committed dispatch claim. Every submission reply remains uncertain until the exact original receipt is observed. A UserOperation hash is shown separately from its verified bundler transaction. Verified success/failure, native finality, one canonical usage effect, webhook outbox and one immutable EntryPoint charge commit atomically. Failed operations retain gas costs and create no successful-payment usage. Shared bundles are metered by the original token-log identity rather than suppressing neighboring operations. A complete OP-stack fee, provider invoice or customer gas collection is not inferred from EntryPoint cost.

New execution also requires both `AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED` and `AZUMS_NATIVE_BASE_PAYMASTER_EXECUTION_ENABLED` to be explicitly enabled under a later reviewed acceptance plan. Those flags do not bypass any of the controls above. This implementation supports already-deployed reviewed LightAccount instances; account deployment, arbitrary operations, new root authority, mainnet execution and automatic customer gas collection remain excluded.

The selected basic paymaster-data shape is documented in the [Alchemy Gas Manager FAQ](https://www.alchemy.com/docs/wallets/reference/gas-manager-faqs). That format check does not independently approve a provider policy or establish complete provider-invoice costs.
