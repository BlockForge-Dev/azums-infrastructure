# V2 M20 — Financial authorization, policies and budgets

Status: LOCAL FINANCIAL GATES VERIFIED. CERTIFIED SIGNER ENFORCEMENT, REAL FINANCIAL ACCEPTANCE AND FULL M20 REMAIN OPEN.

This engineering slice implements requirements 62–64 in the [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), BR-027/041/042 in the [BRD](../../source/v2/02_BRD_Complete_Stablecoin_Infrastructure.pdf), and the independently authorized payout/child path in [architecture section 7](../../source/v2/04_Technical_Architecture_and_Integration.pdf). It builds on the [M18 payout engine](../m18/README.md) and [M19 batches](../m19/README.md). Business, provider and formal acceptance remain deferred under the existing user instruction.

**External signer enforcement remains monitor-only.** An unrestricted customer signing key can bypass Azums, including its policy database. The fixture signer validates customer/provider protocol signatures, not an independently certified spending-policy boundary. Zero certified signer routes, real customer balances, actual principal reservations, native transactions, verified payouts, real fee charging or billing are claimed here. Full M20 requires certified external signer enforcement and independent review. No live payout may occur before signing-safety review.

## Use the local dashboard

Start `python tools/dev_stack.py up`, open http://127.0.0.1:18080/ and select **Financial policies** after MFA. Owner/admin sessions can append asset policies, enable the fixture policy gate and halt/resume future authorizations. Enabling is irreversible for that tenant. All seven existing roles may inspect policies, canonical budget usage, reservations and complete selected authorization histories. Existing payout read/write scopes are reused; service keys cannot edit policies or controls. Policy approval roles are limited to owner/admin/approver human sessions, with separate customer approval still required.

Policies specify exact asset/version, provisioned source wallet allowlist, recipient fixture allowlist, per-transfer token limit, daily token budget, human approval roles, authorization rate, authorization TTL and policy lifetime. The editor converts decimal strings exactly; USDC, USDT, Solana and Base are never pooled or converted. Lists normalize to deterministic sorted sets. Policies are immutable versions; stale writes conflict. Every policy digest binds its ID, tenant, environment, network, revision, absolute expiry and complete rules.

Existing development tenants remain explicitly monitor-only until enabled, preserving earlier fixture workflows. Once enabled, missing policies deny approval, and previously prepared ungated payouts cannot acquire new dispatch authority. A halt applies to the Azums path even before the policy gate is enabled. Enabling, halting, resuming or replacing a policy invalidates older prepared authorizations; resume does not revive them.

## Canonical authorization and budget contract

The organization lock used by IAM changes, payout approvals and workers serializes the financial decision. In the **same transaction** as M18 operator approval, the engine validates source/recipient/asset, current role, transfer limit, daily budget and per-minute rate; inserts one reservation; binds it to the complete immutable payout template; and commits approval. A denial rolls back the sequence allocation, template, reservation and audit writes together. Batch parents receive no independent spending authority: every child uses this exact path.

`authorization-day-principal-v1` counts exact raw principal against the UTC day of approval. Authorizations expire at the earliest of the template deadline, policy deadline, configured TTL and UTC midnight. They cannot carry new dispatch authority into a different budget day. Historical consumed/unknown reservations retain their original day. Reservations and modeled successful principal share the same daily cap across policy revisions. Policy replacement does not reset usage, including when the new cap is below retained commitments. Native fees, rent, sponsorship and actual customer balance sufficiency are separate, unverified concerns.

The authorization ledger is canonical. Budget reads sum immutable authorization economics and current guarded states using PostgreSQL exact numeric arithmetic; there is no mutable cached balance or audit fallback. Amounts above JavaScript safe integers and cumulative totals above uint256 remain strings. Rate limits count every issued authorization, including later released ones, per tenant/asset/version/minute across policy revisions.

The customer and provider Ed25519 signatures cover authorization ID, policy ID/revision/digest, control revision and absolute expiry as part of the template. Existing envelopes without this optional field retain their prior byte representation. These remain development envelopes, not blockchain signatures. Independent Node/OpenSSL checks both forms.

Immediately before durable M18 dispatch, the worker rechecks current policy/control, exact template digest, expiry, original payout authority and the approver's current membership/role. It consumes the reserved authorization in the **same transaction** that records the one dispatch identity. A unique payout authorization and dispatch prevent another consumption. Exact signed HTTP replay returns retained evidence without another reservation or submission. The halt fences dispatches that have not yet committed; it does not cancel an already committed external attempt. Post-dispatch lookups preserve facts and holds even after current authority changes.

| Reservation state | Budget treatment |
| --- | --- |
| `reserved` | Principal held before dispatch; signed unresolved or invalidated authority remains held |
| `consumed` | Principal held after durable dispatch, including timeout, pending, worker crash and unknown outcomes |
| `spent_fixture` | Modeled finalized success counts against the same approval-day cap; no real settlement claim |
| `released` | Only unsigned undispatched expiry or modeled confirmed failure releases principal; rate issuance remains counted |

A later modeled finality regression restores the hold without reducing total committed budget. Complete immutable revision snapshots retain the previous facts. No force-release, authorization reuse, budget deletion or manual success endpoint exists. Signed expired or invalidated reservations require review; there is no automated real-funds remedy here.

## API and storage

Seven new scoped routes expose capabilities, GET/PATCH control, GET/POST policies, budgets, authorization list/detail and authorization events. The cumulative [M20 OpenAPI](../../contracts/v2-m20.openapi.json) contains 110 paths and 134 operations. Latest policy versions are returned separately from the latest-100 history so one asset cannot hide another asset's active policy. Selected authorization histories are complete.

Migration 15 adds financial controls, immutable policy versions, one-use authorization reservations and immutable authorization events. Guards prohibit economic/history mutation, control downgrade and state transitions without corresponding canonical M18 payout evidence. Applied migrations 1–14 remain byte-identical. The local API, database, workers, fixture signer and host share an administrative trust domain; database-owner tamper resistance and independent custody isolation are not certified.

## Validation and release boundary

The final source passes **54 Rust tests and 329 runtime/browser groups**: 20 M20 API groups, eight financial-policy Chromium groups and 301 previous regressions. The actual 50-request race admitted seven ten-token approvals against a seventy-token cap and atomically denied 43. All 77 copied application/manifest/migration inputs match the freshly compiled Linux test image. Formatting, warnings-denied all-target Clippy, pinned actionlint 1.7.7, 110-path/134-operation contract parity and actual policy/authorization wire schemas pass. The refreshed audit covers 253 packages and 1,509 advisories at `4ef2df8e806a65e2f1ecc14f56f51249062b23d6`, with no vulnerabilities, warnings or ignored advisories. Known credentials and private key encodings are absent from non-ignored artifacts. Desktop/mobile layouts and reachability of Sign out are verified. Hosted CI and deployment were not performed. The suite exercises 50 actual concurrent approvals against a seven-item budget, strict denial before templates, exact Base uint256-scale totals, signature mutations, one-use dispatch, unsigned versus signed expiry, actual worker crash, halt after queue, retained unknowns, policy/rate revision behavior, all roles, tenant isolation, separate sandbox and batch children. Browser recordings begin after MFA, with credentials and protocol keys under ignored `.local`.

```text
python tools/check_v2_m20.py
node tools/check_v2_m20_browser.cjs
python tools/check_v2_m20_contract.py
python tools/check_v2_m20_schema.py
```

Activation retains catalog-checked database archives; full restoration and measured recovery remain untested. M19 binaries are incompatible with migration 15. Use a compatible image or a separately restored database; never alter applied migration bytes or delete active volumes to downgrade.

Full M20 remains open for real certified signer-path enforcement, unrestricted-key bypass assessment, verified principal/balance and fee accounting, independent financial/security review, hosted CI and external provider/customer acceptance. Hostinger/Zoho/Cloudflare remain user-reported purchases/accounts; no VPS/SMTP/DNS/HTTPS deployment is verified. M21 Solana gas sponsorship is next and must keep company fee liability separate from customer principal.

Evidence: [API checks](../../../evidence/v2/m20/api-checks.json), [financial scenarios and concurrency snapshots](../../../evidence/v2/m20/financial-scenarios.json), [browser checks](../../../evidence/v2/m20/browser/browser-checks.json), [engineering checks](../../../evidence/v2/m20/engineering-checks.json) and [local release binding](../../../evidence/v2/m20/release.json).
