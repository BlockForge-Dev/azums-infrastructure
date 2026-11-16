# V2 M29 - Subscriptions, metering and full billing ledger

Status: LOCAL FIXTURE BILLING ENGINEERING VERIFIED. Full M29 remains open. Approved commercial tariffs, finance signature, an approved PSP sandbox, independent review, hosted execution and production invoices remain open.

M29 implements Azums infrastructure billing separately from customer token principal and M26 business obligations. All rates, taxes, collections and cash entries are explicitly local fixtures. `PAID_FIXTURE` means an authenticated local provider event satisfied the original collection request; it never means a real PSP collected funds. There is no production `PAID` path or production invoice.

The V2 roadmap criteria 90-93 require ten-thousand-event replay safety, exact mid-cycle pricing/tax/credit calculations, authenticated provider payment evidence with recovery preserved during delinquency, and source/price links on every billed line. BR-054 through BR-058 add free sandbox, entitlements, immutable accounting, export, and dunning. Real PSP sandbox evidence and a finance signature remain separately required before full acceptance.

## Try the billing workspace

Open **Billing & usage** at `http://127.0.0.1:18080/`; the separate sandbox uses port 18090. All seven roles can inspect billing with `organization:read` and `billing:read`. Owner, admin and finance MFA humans can change test subscriptions, close test invoices, record credits/disputes and request or look up fixture collections. Service keys are read-only. `billing:write` is a human permission, not a service-key scope. The key-scope set gains only `billing:read`, for a total of 26.

The portal shows the price version, tax version, monthly admissions, accrued charges, invoice deadlines, collection attempts, authenticated local-provider provenance, credit notes and retained billing events. Usage and ledger CSV downloads preserve exact bytes; original invoice JSON remains unchanged after credits, disputes, payment and subsequent plan changes. Switching tenants clears selected invoices, draft actions and exports.

## Pricing, allowances and canonical usage

`sandbox_free_v1` is free and allows all supported fixture products. `fixture_standard_v1` and `fixture_standard_v2`, and the zero/750-basis-point tax examples, are illustrative test data. They are not a commercial offer, tax determination or production entitlement. M09 onboarding declarations remain separate and grant no real billing or production eligibility.

Prices and taxes change prospectively. Every usage record binds its canonical source, source time, subscription snapshot, immutable price/tax versions, included quantity and raw source evidence digest. A new catalog version does not silently reprice existing subscriptions or events. The first priced recognition locks each product meter's allowance for that UTC month; free informational events do not consume priced allowances. Switching versions, downgrading or closing early does not reset consumed allowances or admission counts.

Wallet provisioning, deposit destinations, finalized collection events, paid fixture checkout, ordinary finalized payouts, settled sweep proposals, completed CCTP transfers, spent sponsorship and issued evidence receipts supply canonical events. Raw HTTP traffic is not a payment meter. A sweep or CCTP source payout is excluded from the ordinary payout meter; a batch contributes its individual successful child payouts and no batch-completion charge. Deposit and checkout are distinct retained product observations; illustrative deposit pricing is zero. Later source changes require review/credit rather than rewriting or charging the original event again.

Company sponsor costs remain separate immutable cost events in lamports or wei, with explicit modeled provenance. No native cost is declared verified, converted using an invented FX rate, passed through as USD, or deducted from USDC/USDT principal. The test tariff's sponsorship service rate is a distinct illustrative fee.

Each new wallet, destination, checkout order or payout reserves a monthly admission in the same transaction as its canonical resource insertion, under the existing organization lock. Exact idempotent replay returns the original resource without another slot. Failed validation or later SQL failure rolls back its slot. Batch/sweep planning checks current eligibility without reserving a second slot for the same underlying payout. Incoming observations, original approvals/dispatch recovery, statements, disputes and exports do not use a new-intent slot.

## Invoice and ledger semantics

Money uses canonical integer USD minor-unit strings and checked integer arithmetic. Discounts apply before tax; rounding is half-up to the currency minor unit. Usage lines retain source operation IDs and price/tax versions. Subscription accrual groups all immutable segments with the same price/tax policy within a UTC month before rounding, including non-contiguous segments after plan switches; each early test close subtracts already invoiced cumulative base, discount and tax. Repeated small closes cannot reset base accrual or allowances. Historical month anchors can be previewed and closed; no future period is invoiced.

Invoice snapshots are immutable. Credit notes preserve the original invoice, bound net/tax credit amounts and append separate balanced entries. A credit against a paid invoice creates an Azums billing credit; it is not a token reversal or automatic cash refund. Cross-invoice application or payout of a credit balance requires a separately approved finance workflow; this slice does not silently net one invoice against another. Disputes append attributable history without inventing payment. Receivable, product revenue, tax payable and fixture cash journals balance in exact currency units; deferred database constraints reject incomplete or unbalanced journals.

Exports are complete within explicit bounds: 2,000 usage lines per invoice/export, 5,000 ledger rows, 1,000 provider events per invoice and 200 invoice metadata rows. Larger complete captures fail instead of silently truncating. These are local slice bounds; scalable pagination, production finance and retention review remain later gates.

## Collection and dunning safety

An MFA collection request binds one invoice hash, currency, exact outstanding amount, actor and stable attempt identity. Its durable dispatch commits before contacting the local PSP fixture. No HTTP response marks an invoice paid. Only a correctly authenticated callback bound to that original request creates fixture cash and `PAID_FIXTURE`.

The provider protocol uses a dedicated per-environment HMAC key mounted only into the API verifier and local lab provider. It is distinct from identity, transport, receipt and asset-protocol keys. The worker has no provider MAC key. The MAC covers `azums-fixture-psp-callback-v1`, the transport timestamp and exact raw body bytes; transport freshness, strict fields, environment, invoice, request digest, currency, amount and event deduplication are checked. Original request bytes, callback bytes, signature, transport timestamp and their digests remain available for audit. This is shared-key authentication in the local trust domain, not an independently approved PSP connector.

A timeout, absent record, pending result, lost callback or expired dispatch lease stays `UNKNOWN` and blocks a replacement collection. Lookup redelivers the original provider event without another economic call. Only an authoritative decline permits a new attempt. Creator authority is rechecked before queued dispatch; revocation blocks it. A late contradictory provider event remains evidence and cannot duplicate cash or rewrite terminal payment history. Credits cannot race a queued, dispatched or uncertain collection.

Test invoices are due immediately and have a five-second fixture grace period to exercise dunning. This is not a commercial payment term. Overdue invoices block new intents at canonical admission. A plan downgrade does not bypass debt. Original in-flight recovery, callbacks, dispute resolution, billing reads, customer evidence and exports remain available. Billing does not set the separate IAM organization-suspension flag.

## Validate

```powershell
python tools/check_v2_m29.py
python tools/check_v2_m29_contract.py
python tools/check_v2_m29_schema.py
node tools/check_v2_m29_browser.cjs
```

The suite compares real local HTTP/SQL/worker behavior with an independent integer/fraction invoice calculation. It covers 10,000 event replays, concurrent idempotent/distinct admissions, post-admission rollback, price/tax changes, cumulative closes, credits, disputes, paid-history retention, separate native costs, unknown/declined collections, callback forgery/replay, queued authority revocation, dunning recovery, all roles and physical namespace isolation. No real billing credentials, customer asset keys or real card data are used. See [billing recovery runbook](runbook.md).

## Observed local validation

81 Linux Rust unit tests pass with every one of the 105 copied source inputs independently matched to the final test image. The M29 suite has 23 API groups and eight rendered browser groups. Selected M07, M18 and M28 regressions bring the observed total to 90 API/browser groups. Actual billing, payout and recovery wire schemas, exact invoice calculations and source provenance pass independently. Formatting, strict Clippy, refreshed dependency audit and credential/key artifact scans pass.

Both separate local/sandbox stacks run the same checked M29 runtime, with fourteen services in total and 24 exact-checksummed migrations per environment. Pre-activation archives have valid PostgreSQL catalogs; a restore exercise remains open. The OpenAPI snapshot has 199 paths and 243 operations.

Evidence: [API checks](../../../evidence/v2/m29/api-checks.json), [billing scenarios](../../../evidence/v2/m29/billing-scenarios.json), [browser checks](../../../evidence/v2/m29/browser/browser-checks.json), [Linux source/test record](../../../evidence/v2/m29/rust-tests.json), [engineering checks](../../../evidence/v2/m29/engineering-checks.json) and [local release binding](../../../evidence/v2/m29/release.json). The local annotated tag is `v2-m29-fixture-local-v0.1.0`; it is not a remote publication or independent attestation.

## Acceptance boundary

Full M29 requires approved rates/contracts/tax treatment, finance-signed sample invoices and an approved provider's real sandbox evidence. These are not satisfied by this local protocol fixture. No production invoice, actual cash collection, customer-principal debit, automatic on-chain fee deduction, hosted deployment or independent certification is enabled.

Next engineering milestone: **M30 - Dashboard, API docs, SDK, website and customer support**.
