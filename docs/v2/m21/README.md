# V2 M21 — Solana fee-payer sponsorship

Status: LOCAL SOLANA FEE OBLIGATIONS VERIFIED. NATIVE SOL SPENDING, RENT, CERTIFICATION AND FULL M21 REMAIN OPEN.

This slice implements the local company-fee obligation and abuse/recovery boundary for requirements 65–67 of the [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), BR-029 of the [BRD](../../source/v2/02_BRD_Complete_Stablecoin_Infrastructure.pdf), and [architecture section 7](../../source/v2/04_Technical_Architecture_and_Integration.pdf). It uses the [M18 payout engine](../m18/README.md), independent [M19 children](../m19/README.md) and [M20 financial authorization](../m20/README.md). Business, provider, legal and formal acceptance remain deferred under existing user direction.

**No funded SOL wallet, native fee-payer transaction or actual sponsor spend is claimed.** The new key is an isolated development protocol key. The customer, provider and company fee keys are distinct, but provider/company keys share one signer process and local administrative host. This is not independent custody, HSM or policy-enforcement certification. Native transaction construction, real fee-payer signatures, actual SOL balances/spend, rent/ATA creation, independent chain reconciliation and live financial acceptance remain open. Base sponsorship belongs to M22 and is explicitly unsupported here.

## Local dashboard and authority

Run `python tools/dev_stack.py up`, open http://127.0.0.1:18080/ after MFA and select **Solana sponsorship**. Owner/admin sessions append a sponsor policy and enable/halt future test fee approvals. All seven roles may inspect usage, requests, reservations and complete selected histories. Writers use existing payout read/write scopes to request sponsorship on an unapproved Solana payout; service keys cannot change policies/controls. No new key scopes are added.

Configure a daily SOL fee budget shared across Solana USDC/USDT, modeled per-tenant SOL allowance, low-water threshold, per-payout fee ceiling, authorization rate, TTL and policy expiry. SOL inputs convert exactly to lamport strings. The allowance is a tenant-configurable development allocation, not an actual balance or a production authorization to increase company funds. There is no certified shared funded company treasury here. Appending a policy does not reset existing spend, holds or rate issuance; lowering an allowance below commitments blocks future authorizations without deleting liabilities.

Enable the M20 financial gate and an appropriate principal policy for the exact source, asset and recipient first. Create an ordinary Solana payout in **Payouts**, then select it in the sponsorship console before operator approval. This creates an immutable request only. It signs nothing and reserves nothing. The request's stable `sponsor_request_id` is distinct from HTTP `request_id` correlation metadata. Exact repeats recover the original request; changed quote scenarios conflict. Base payouts and already-approved payouts cannot be attached.

**Open payout** uses the existing separate operator/customer workflow. The customer reviews the complete token intent and bounded company fee grant before signing. The returned envelope contains the customer's signature, the provider's signature and a separate company fee-obligation signature. Successful or failed modeled execution is inspected through the same immutable payout, sponsor reservation and financial authorization histories. An auditor has no policy, halt, request or mutation controls.

## Fee obligation and atomic limits

Under the canonical organization lock, the M18 approval transaction validates the sponsor requester’s current membership/API-key authority, active sponsor policy, asset, halt, modeled quote, fee ceiling, per-day budget, cumulative modeled allowance/low water and per-minute authorization rate. It reserves the maximum fee liability before M20 principal authorization. Both reservations, the wallet/sequence lock and the complete template commit together or all roll back, including when the later financial insert fails.

The sponsor quote and financial authorization deadlines are clipped before the customer receives a signable template. A sponsorship grant binds its immutable reservation ID, policy ID/revision/digest, control revision, pinned company protocol public key, fee/rent ceilings, quote, UTC budget day and expiry. The financial authorization digest covers the completed template including this grant. A stricter financial deadline may expire the token authorization earlier than the fee grant; neither path may dispatch after the completed template deadline.

The customer and provider signatures cover the complete intent. The distinct company key signs the `solana-fee-obligation-v1` domain over the same customer proof. That signature cannot substitute for the customer's token-intent signature or the provider signature. The API, workers, lab and indexer receive no company private-key mount. Only the isolated fixture signer receives it, alongside the existing provider key. Local/sandbox keys and journals are separate. Existing envelopes omit the optional new fields and retain their prior byte representation.

Before durable dispatch the worker rechecks payout, financial and sponsor authority, exact grants, expiry and current controls. It consumes both reservations in the same transaction that records the one M18 dispatch. Exact signed HTTP retries return retained evidence, never another charge or dispatch. The halt fences dispatches not yet committed; it does not cancel a committed external attempt. Unknown, pending, signed expired, revoked and unresolved cases keep their maximum company liability. Lookup preserves the original identity instead of sending another economic transfer.

| Canonical sponsor state | Company fee accounting |
| --- | --- |
| `reserved` | Full fee ceiling held before dispatch; signed/invalidated unresolved authority stays held |
| `consumed` | Full liability held after dispatch, including worker crash, timeout and unknown outcome |
| `spent_fixture` | Modeled fee 5,000 lamports recorded on either finalized success or confirmed failure; unused ceiling no longer held |
| `released` | Only unsigned, undispatched expiry releases the liability; rate issuance remains counted |

Modeled token failure releases customer principal under M20 while the company still incurs its modeled network fee. No USDC/USDT principal is reduced for gas, and no product fee/invoice/billing unit is created. A later modeled finality regression restores the conservative ceiling hold and retains the previous cost snapshot as history. No force-release, manual success or authorization-reuse endpoint exists.

## Quotes, rent and reconciliation limits

The standard development quote is 5,000 lamports, bounded by the lower of the sponsor policy ceiling and the customer’s existing native fee cap. `fee_spike`, `rent_required` and `quote_unavailable` are explicit negative fixtures. They cannot create a signable sponsored template. Native ATA creation and rent estimation are unverified, so rent-required paths are blocked; the modeled rent line is zero because no account is created, not because real rent has been verified free.

Usage derives from canonical reservation rows using exact PostgreSQL numeric sums, not an audit log or mutable cached balance. Daily committed fees combine that day’s held ceilings and modeled spent costs across both eligible tokens and all policy revisions. Cumulative held/spent costs across all days constrain the modeled allowance and low-water floor. A known unused fee ceiling is excluded from terminal modeled spend. Independent checks compare exact ledger sums with API usage, but neither those checks nor signatures prove actual on-chain SOL expenditure. Requirement 67 remains open pending real fee-payer transport and independent chain cost evidence.

## API, storage and verification

The [M21 OpenAPI](../../contracts/v2-m21.openapi.json) has 118 paths and 145 operations. Eight new routes provide capabilities, GET/PATCH control, GET/POST policies, GET/POST requests, usage, reservation list/detail and complete selected event histories. Latest-100 lists are bounded; current policy is returned separately. Wire flags keep actual SOL balance/spend, rent verification, native signing, customer-principal charges, Base sponsorship and billing disabled.

Migration 16 adds sponsor controls, immutable policy versions, immutable requests, one-use fee reservations and immutable event snapshots. Guarded fee transitions require corresponding canonical payout evidence. Applied migrations 1–15 remain exact. Startup initializes a separate sponsor protocol key without replacing provider/customer keys. Activation retains catalog-checked database archives; full restoration and measured recovery remain untested. M20 binaries are incompatible with migration 16. Use a compatible image or a separately restored database, never altered checksums or active-volume deletion.

The final source passes **58 Rust tests and 357 runtime/browser groups**: 20 M21 API groups, eight sponsorship Chromium groups and 329 prior regressions. The 100-request race admitted seven 5,000-lamport obligations against a shared 35,000-lamport cap and atomically denied 93. All 80 copied application/manifest/migration inputs match the freshly compiled Linux test image. Formatting, warnings-denied all-target Clippy, pinned actionlint 1.7.7, 118-path/145-operation contract parity and actual policy/reservation/envelope schemas pass. The refreshed audit covers 253 packages and 1,509 advisories at `4ef2df8e806a65e2f1ecc14f56f51249062b23d6`, with no vulnerabilities, warnings or ignored advisories. Known credentials and private key encodings are absent from non-ignored artifacts. Desktop/mobile layouts and Sign out reachability are verified. Hosted CI and deployment were not performed. The API suite includes 100 actual competing approvals against a shared USDC/USDT fee cap, atomic rollback after a later principal-authorization database fault, independent three-signature verification and sponsor-only substitution attacks, failed-transfer costs, quote/rent rejection, allowance thresholds, rate/policy revisions, signed versus unsigned expiry, real worker crash, lost acknowledgements, halt after queue, role/key revocation, tenant isolation, distinct sandbox keys, batch children and exact fee-ledger sums. Browser recordings begin after MFA; keys and credentials remain under ignored `.local`.

```text
python tools/check_v2_m21.py
node tools/check_v2_m21_browser.cjs
python tools/check_v2_m21_contract.py
python tools/check_v2_m21_schema.py
```

Full M21 requires actual customer token signatures and company fee-payer SOL execution, independently reconciled fees/rent/allocations, certified signer/policy/key-control paths, fraud/security review, provider/customer and hosted acceptance. Hostinger/Zoho/Cloudflare remain user-reported accounts/purchases; no VPS/SMTP/DNS/HTTPS deployment is verified. M22 Base sponsorship is next and must stay restricted to a certified smart-account/paymaster path; no universal EOA gasless claim is supported.

Evidence: [API checks](../../../evidence/v2/m21/api-checks.json), [sponsor scenarios and concurrency snapshots](../../../evidence/v2/m21/sponsor-scenarios.json), [browser checks](../../../evidence/v2/m21/browser/browser-checks.json), [engineering checks](../../../evidence/v2/m21/engineering-checks.json) and [local release binding](../../../evidence/v2/m21/release.json).
