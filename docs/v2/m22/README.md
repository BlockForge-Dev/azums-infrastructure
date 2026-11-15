# V2 M22 — Base smart-account sponsorship

Status: LOCAL BASE SMART-ACCOUNT BOUNDARY VERIFIED. NATIVE PAYMASTER EXECUTION, FUNDING, CERTIFICATION AND FULL M22 REMAIN OPEN.

This slice implements the local eligibility, authorization, abuse and fee-liability boundary for requirements 68–70 of the [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), BR-030 of the [BRD](../../source/v2/02_BRD_Complete_Stablecoin_Infrastructure.pdf) and architecture section 7. It reuses [M18 payouts](../m18/README.md), independent [M19 batch children](../m19/README.md) and [M20 principal authorization](../m20/README.md). [M21 Solana fee obligations](../m21/README.md) retain their own keys, grant domain and ledger. Business, provider, legal and formal acceptance remain deferred under existing user direction.

**No native UserOperation, account deployment, actual paymaster service, funded EntryPoint deposit or real ETH spending is enabled.** These are development protocol envelopes and modeled company liabilities. Customer, provider, Solana-company and Base-company keys are distinct. Provider/company keys share a fixture process and administrative host; this is not independent custody or certified policy enforcement. The modeled `validation_reentry` rejection is not an EVM execution or contract reentrancy assessment. EOA gasless, relay and arbitrary-call paths fail explicitly.

## Run and use the console

Run `python tools/dev_stack.py up`; after MFA, open **Base sponsorship** at http://127.0.0.1:18080/. Start the isolated sandbox with `python tools/dev_stack.py up --environment sandbox --no-build`.

1. Provision a Base customer fixture wallet through a connected strict M11 customer protocol binding. Owner/admin registers it as a **fixture smart account**. Registration does not deploy a contract, create an address, verify deployed code or certify a provider. Its immutable document binds tenant, environment, wallet, customer binding/revision, model, EntryPoint/paymaster references and a zero-value Base USDC transfer-only scope.
2. Enable an appropriate M20 principal policy. In **Base sponsorship**, append a sponsor policy listing eligible registered accounts, an ETH daily fee budget, modeled allowance and low-water floor, per-operation ceiling, modeled gas/price caps, issuance rate and authorization TTL. Only owner/admin MFA sessions manage registrations, policy and halt controls; service keys cannot grant themselves eligibility.
3. Enable test fee approvals. Create an ordinary Base USDC payout in **Payouts**, then request sponsorship before operator approval. Select the registered smart-account route. EOA and relay requests receive an explicit rejection. Selection signs nothing and reserves nothing.
4. **Open payout** uses the existing separate operator/customer approval flow. The customer signs the complete token intent and fee grant. A separate Base company protocol key signs the bounded fee obligation. Inspect principal and sponsor histories independently; no USDC principal is deducted for gas and no billing unit is created.

All seven roles can inspect account, policy, request, usage and reservation evidence. Writers use the existing payout scopes to request sponsorship. An auditor cannot register accounts, change policy, toggle eligibility or halt, or request a mutation. Tenant switches and logout clear all selected Base sponsor state. Account lists return the latest 200 rows; request/reservation/policy lists return the latest 100, while selected fee histories are complete.

## Account and signed-operation boundary

The model marker `fixture_erc4337_v0_7_transfer_only` is an internal fixture profile, not an ERC-4337 compatibility certificate or choice of a production implementation. See the [paymaster design assessment](paymaster-assessment.md). No account factory, delegated EOA, implementation upgrade, deployment cost or account owner proof is inferred from a local registration.

The Base grant binds its reservation, immutable policy/revision/hash, halt revision, Base company public key, registered account/revision/document digest, fixed model, EntryPoint/paymaster fixture references, USDC transfer selector, zero ETH call value, bounded modeled gas quote, fee ceiling, UTC budget day, expiry and complete operation digest. The operation digest also covers the existing payout's environment, tenant, customer binding, wallet, source, sequence, asset version, token, amount and recipient. This digest is SHA-256 over a documented development JSON array; it is not a native `userOpHash`, EIP-712 digest, ERC-20 calldata or blockchain signature.

The customer and provider signatures cover the full template. The company signs the same customer proof in the separate `base-paymaster-obligation-v1` domain. A Solana fee-domain signature cannot substitute, and the company key cannot replace customer approval. Both network grants cannot coexist on one template. Optional Base fields are omitted from older envelopes, preserving their previous serialization. An independent Node/OpenSSL implementation verifies the canonical operation digest and all three protocol signatures.

Account disable, even followed by reenable, changes its revision and invalidates older grants. Policy replacement, halt/control changes, requester membership/key revocation, signer binding changes and expiry also fence approval or undispatched work. None of these changes can release a possibly signed liability or restore an old one-use authorization.

## Atomic fee liability and recovery

The canonical organization transaction checks Base USDC scope, explicit account eligibility and pinned customer binding, active financial policy, requester authority, sponsor halt and policy, quote, account allowlist, ceiling, daily fee budget, cumulative modeled allowance/low water and per-minute issuance. Fee liability is reserved before M20 principal authorization. Fee reservation, principal authorization, source lock, sequence and template commit together or roll back together, including after a later financial-authorization database fault.

Both authorizations are consumed with the one durable M18 dispatch. The worker rechecks current authority and exact grants. Unknown outcomes, lost acknowledgements, crashes after dispatch, expired signed envelopes and invalidated signed authority retain conservative holds. Lookup uses the original identity; it cannot authorize another economic submission. Halting fences dispatches not yet committed and does not cancel an already committed attempt.

| State | Company fee accounting |
| --- | --- |
| `reserved` | Maximum fee liability held before dispatch; signed unresolved authority remains held |
| `consumed` | Maximum liability held after durable dispatch, including unknown or crashed attempts |
| `spent_fixture` | Exactly 42,000,000,000,000 modeled wei on finalized success or confirmed token failure; unused ceiling excluded |
| `released` | Only unsigned, undispatched expiry releases liability; rate issuance remains counted |

A modeled token failure releases principal under M20 while retaining the modeled company fee. A finality regression restores the conservative fee ceiling and preserves prior cost snapshots. No force-release, manual-success, grant reuse or parent batch signing endpoint exists. Each batch child independently passes the same account, sponsor and principal gates.

Usage comes from exact canonical PostgreSQL numeric sums across policy versions. Daily commitments include that day's held ceilings and modeled spent costs; cumulative held/spent costs across days constrain the modeled allowance. Policy changes do not reset earlier commitments or issuance rates. ETH inputs convert with 18 decimal places, and all wei quantities cross the API as canonical strings, including reservation/event costs above JavaScript's safe integer range.

The fixture quote uses 210,000 modeled units at 200,000,000 wei per unit. This is a deterministic rejection/accounting fixture, not an RPC gas estimate, ERC-4337 gas-field decomposition or verified Base execution/L1-data/post-operation cost. `fee_spike`, `paymaster_rejected`, `validation_reentry`, `unsupported_call` and `quote_unavailable` fail before creating a signable sponsored template. The owner-editable modeled allowance cannot authorize real company funds; funded treasury/operator authority and company-wide budgeting require a separate certified boundary.

## Storage, contract and verification

The [M22 OpenAPI](../../contracts/v2-m22.openapi.json) describes 128 paths and 159 operations, including ten new Base sponsorship routes. Only the new policy POST has a 16 KiB body bound for its 200-account allowlist; ordinary requests retain their existing bounds. Migration 17 adds explicit fixture account registrations, sponsor controls, immutable policies and requests, one-use reservations and immutable fee snapshots. Economics and evidence cannot be changed or deleted; guarded fee transitions require canonical payout evidence. Applied migrations 1–16 stay byte-identical.

Activation retains both databases and their catalog-checked pre-activation archives; full restore and measured recovery remain untested. M21 binaries are incompatible with migration 17. Use a compatible image or a separately restored database; never alter an applied checksum or delete active volumes to downgrade. Initialization creates separate Base sponsor protocol keys without replacing existing customer, provider or Solana keys. API, worker, lab and indexer have no Base company private-key mount.

The final Linux source passes **62 Rust tests and 151 selected runtime/browser groups**: 22 M22 API groups, eight M22 Chromium groups and 121 selected compatibility/recovery groups across M18–M21 and the shared foundation. The actual 100-request fee race admitted seven 42,000,000,000,000-wei obligations under a 294,000,000,000,000-wei cap and denied 93 atomically: 86 exhausted fee budgets and seven existing source-wallet locks. All 100 proposals use 50 principal-allowlisted sources under the unchanged M20 limit. All 83 copied application/manifest/migration inputs match the freshly compiled test image. Formatting, warnings-denied all-target Clippy, pinned actionlint 1.7.7, 128-path/159-operation contract parity and actual account/grant/fee schemas pass. The refreshed audit covers 253 packages and 1,509 advisories at `4ef2df8e806a65e2f1ecc14f56f51249062b23d6`, with no vulnerabilities, warnings or ignored advisories. Credential scans cover text and known private-key encodings in binary artifacts. Desktop/mobile layouts and logout reachability are checked. These selected local regressions are not a claim that every historical suite or hosted CI was rerun. Local verification covers eligibility/EOA rejection, 100 competing fee approvals across 50 principal-allowlisted sources (the existing M20 source limit), rollback after a later principal insert fault, signature/operation mutations, fee string precision, allowance floors, rejected paymaster paths, signed/unsigned expiry, lost acknowledgements, actual worker crash, halt, account disable/reenable, role/key revocation, tenant/sandbox isolation, batch children and independent canonical fee sums. Browser recordings start after MFA and exclude credential setup.

```text
python tools/check_v2_m22.py
node tools/check_v2_m22_browser.cjs
python tools/check_v2_m22_contract.py
python tools/check_v2_m22_schema.py
```

Full M22 remains open until a vetted deployed account/EntryPoint/paymaster/bundler combination executes a customer-authenticated token operation with actual sponsor-paid gas, independently reconciled ETH fees and deposit accounting, contract fraud/reentrancy/rejection assessment, certified signer/key control and provider/customer/security acceptance. Native and hosted acceptance from earlier milestones remains open. Hostinger, Zoho and Cloudflare purchases are user-reported; no VPS/SMTP/DNS/HTTPS deployment is verified here. Next engineering milestone: M23 customer treasury registration and auto-sweeping, with customer asset authority and actual chain transport separately gated.

Evidence: [API checks](../../../evidence/v2/m22/api-checks.json), [account/sponsor scenarios](../../../evidence/v2/m22/sponsor-scenarios.json), [browser checks](../../../evidence/v2/m22/browser/browser-checks.json), [engineering checks](../../../evidence/v2/m22/engineering-checks.json) and [local release binding](../../../evidence/v2/m22/release.json).
