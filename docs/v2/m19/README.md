# V2 M19 — Batch payout orchestration

Status: LOCAL BATCH ORCHESTRATION VERIFIED. NATIVE PAYOUTS, REAL FEES/BILLING AND FULL M19 ACCEPTANCE REMAIN OPEN.

This slice implements the batch envelope, independent child identities/approvals, partial outcomes, retained attempts, safe recovery and deterministic fixture accounting required by requirements 59–61 in the [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), BR-028 in the [BRD](../../source/v2/02_BRD_Complete_Stablecoin_Infrastructure.pdf) and section 7 of the [architecture](../../source/v2/04_Technical_Architecture_and_Integration.pdf). It builds on the [M18 development payout engine](../m18/README.md). Applied migrations 1–13 and earlier releases/evidence are preserved.

**No combined transaction or unilateral batch signing exists.** Every admitted item becomes an ordinary M18 development payout requiring its own human operator approval and separate customer/provider signed protocol envelope. These envelopes cannot be submitted to a real blockchain. Native signing/broadcast, real balances, gas/finality verification and financial acceptance remain gated. Customer funds, sponsor budgets, prices, invoices and merchant settlement are not created here. Business/provider/formal work stays deferred under the existing sequencing decision.

## Use the local dashboard

Run `python tools/dev_stack.py up`, open http://127.0.0.1:18080/ and sign in with MFA. Select **Batch payouts**. The composer supports 1–50 items and a unique merchant batch reference. Each item has its own stable reference, source fixture wallet, exact asset/version, recipient fixture reference, token amount, native-unit fee cap and development scenario. Solana USDC/USDT and Base USDC are the eligible asset paths; one parent may contain independent items on both networks. No implicit token equivalence or cross-chain transfer is performed.

**Create test batch** atomically retains the envelope and per-item admission results. Invalid wallet/token/network/amount cases can be denied independently while valid children are admitted. Malformed structure, duplicate references, private-key fields, real recipient addresses and oversized input reject the entire envelope. Each valid child remains `received_fixture`; creation does not approve, sign or submit it. Transient persistence failures roll back the complete envelope and every earlier child admission in that transaction. Requests are capped at 32 KiB only on the batch routes; other existing route limits are preserved.

Inspect a batch to see exact successful, failed, denied, unknown and pending counts. **Open payout** enters the existing M18 inspector for that child. An MFA owner/admin/approver approves the exact template; the customer helper returns the separate development envelope. Source wallets remain reserved one payout at a time, so children sharing a source must be approved sequentially. The parent never packages children into a single unrestricted transaction.

API callers reuse `payouts:read` and `payouts:write`. Human approval remains `payouts:approve` on the existing child API, excluded from service-key scopes. Finance/auditor/approver roles can read batch data; only owner/admin/developer/operator roles can create batches or request safe re-preparation. Tenant and physical-environment boundaries cover parent, item, payout, action and snapshot identities.

## Identity and recovery contract

Admission idempotency binds one tenant batch key to the immutable ordered envelope. Exact concurrent retries recover the same parent, logical item IDs and original child payout IDs. Changed economics or reference reuse conflict. Each item's original input is retained; neither amounts nor recipients can be edited after creation.

**Reprepare safe items** performs only these operations:

- Revalidate an item that has never admitted a payout, such as a known wallet whose provisioning has since completed. Permanently invalid economics remain denied.
- Create a new independently approved M18 attempt when the old attempt is explicitly `expired_fixture`, has no signed envelope, has zero dispatches and has released its reservation. The logical item ID remains stable, and the old payout/approval/attempt stays retained. The replacement gets a new payout ID, sequence and template; it cannot reuse an earlier customer proof.

Successful, signed, queued, dispatched, submitted, confirmed, failed-after-dispatch, unknown and review-held outcomes are never replaced by this retry operation. A modeled confirmed failure is not independent native evidence that another economic transfer is safe. Unknown outcomes use the original M18 lookup path; missing evidence never authorizes another transfer. Signed-but-undispatched expiry also remains ineligible. Recovery after real nonce/blockhash expiry or native failure remains a live acceptance gate.

Each retry request has its own revision check and idempotency key. Exact duplicate retry requests return one retained action receipt; a changed action body conflicts. Original creator membership and API-key authority are checked again. A different operator cannot rescue a revoked originating key by silently substituting their own authority. Each item permits at most eight admission checks/accepted attempts. Denial, success and uncertainty remain distinct, rather than becoming a generic retryable error.

## Canonical counts and immutable evidence

Owned reads calculate current counts from canonical child payout rows and retained attempt links under the tenant lock. They do not use an audit-log fallback or a cached summary as financial truth. Five mutually exclusive buckets partition every logical item. Dispatching/unknown/review-held children are classified as unknown; submitted or confirmed but unfinalized children stay pending. A finalized fixture child is a successful **test item**, not a real verified payout.

A background snapshot worker appends complete immutable batch snapshots when canonical items/accounting change. Reads expose `snapshot_stale` when a newer canonical view has not yet been recorded. Existing snapshots remain byte-identical, including after a child crash, expiry, failed revalidation or re-preparation. Latest-100 event lists and scoped event-detail reads expose complete snapshot bodies and SHA-256 digests. Latest-50 batch lists do not truncate any selected batch's items or attempt accounting.

Migration 14 adds five tables: batch envelopes, logical items, accepted attempt links, immutable snapshots and immutable retry receipts. It guards economics, successful child links, counters and historical evidence against mutation/deletion. M18 remains the sole dispatch path; no new native transaction sender or signer service is introduced.

## Deterministic fixture accounting v1

`batch-fixture-accounting-v1` defines:

| Measure | Canonical rule |
| --- | --- |
| Logical instruction units | One per logical item that has admitted a payout; safe re-preparation adds zero units |
| Submitted logical units | Distinct items with a retained durable M18 dispatch identity |
| Dispatch attempt units | Unique retained child payout dispatches, never inferred from an audit event |
| Principal quantities | Exact raw strings grouped by network, asset and version; a logical item is counted once |
| Modeled terminal fees | One modeled fee per terminal child attempt, grouped separately by network/native unit |
| Unsettled fee attempts | Dispatched outcomes without a terminal modeled fee; unknown is not zero-cost proof |
| Billable units and actual verified costs | Zero; real tariffs, fee verification, finance recognition and billing remain disabled |

No Solana lamports/Base wei or USDC/USDT amounts are added together. Exact cumulative principal can exceed one Base uint256 transfer without overflow or JavaScript floating-point conversion. Retry requests, approval exchanges, lookups, snapshots and duplicate HTTP requests do not create another logical instruction unit. This is a deterministic development accounting contract, not an approved commercial tariff or the M29 billing ledger.

## Validation and release boundary

The final source passes **50 Rust tests and 301 runtime/browser groups**: 20 M19 API groups, eight batch Chromium groups and 273 previous regressions. All 74 copied application/manifest/migration inputs match the freshly recompiled Linux test image. Formatting, warnings-denied all-target Clippy, pinned workflow lint, 103-path/125-operation contract parity and actual-evidence schemas pass. The refreshed audit covers 253 packages and 1,509 advisories at `4ef2df8e806a65e2f1ecc14f56f51249062b23d6`, with no vulnerabilities/warnings or ignored advisories. Known local credentials and private key encodings are absent from non-ignored artifacts. The mobile check includes long merchant references and scoped horizontal table scrolling; the desktop sidebar scrolls to keep Sign out accessible as modules are added. Hosted CI and deployment were not performed. The API suite exercises 100 actual concurrent admissions, 100 concurrent safe-retry requests, genuine mixed outcomes, a real worker exit after dispatch, signed/unsigned expiry distinction, a database fault in the second child, delayed projections, all seven roles and physically separate sandbox execution. Browser recordings start only after MFA; private credentials/protocol keys remain under ignored `.local`.

```text
python tools/check_v2_m19.py
node tools/check_v2_m19_browser.cjs
python tools/check_v2_m19_contract.py
python tools/check_v2_m19_schema.py
```

Preserve exact applied SQL bytes. M18 binaries cannot run against migration 14. Activation retains catalog-checked database archives; full restoration and measured recovery are still untested. Use a compatible image or separately restored database, never delete active volumes or edit migration checksums to downgrade.

Full M19 requires M18's real customer-controlled external signer/native chain acceptance, independently reviewed retry/finality semantics, approved real fee/meter/tariff treatment and hosted/customer acceptance. No live payout may occur before signing-safety review. M20 financial authorization, policies and budgets is next; source-wallet workflow reservations here are not verified spend/gas budgets. Hostinger/Zoho/Cloudflare remain user-reported purchases/accounts, with no VPS/SMTP/DNS/HTTPS deployment verified.

Evidence: [API checks](../../../evidence/v2/m19/api-checks.json), [batch scenarios](../../../evidence/v2/m19/batch-scenarios.json), [browser checks](../../../evidence/v2/m19/browser/browser-checks.json), [engineering checks](../../../evidence/v2/m19/engineering-checks.json) and [local release binding](../../../evidence/v2/m19/release.json).
