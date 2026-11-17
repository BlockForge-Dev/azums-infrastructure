# V2 M34 — Finance, legal and go-to-market readiness preparation

Status: LOCAL PREPARATION VERIFIED. Company/service permissions, counsel and finance approvals, actual vendor liabilities/funding, hosted support/status, real customer proof and full M34 remain open.

V2 roadmap criteria 106–108 require a verified entity and jurisdiction/service permissions, reconciled billing/accounting close plus funded vendor/sponsor reserves, and accurate public feature/support/incident claims. This packet implements the local finance reconstruction and structured readiness checks, and prepares specialist review material. It does not execute a contract, select a jurisdiction, approve tax/accounting treatment, publish a status service or enable live use. Earlier deferred work stays open.

## Run the local checks

```powershell
python tools/check_v2_m34_finance.py
python tools/check_v2_m34.py
python tools/readiness_m34.py
```

The finance runner captures a repeatable-read snapshot of the declared M33 **synthetic** organization. It queries only selected billing/fee records; no credential, private key, raw provider token or real customer population is captured. It does not create invoices, collect money, refresh expired policies or modify ledger rows. The M30 Rust runtime/SDK and all 25 applied migrations remain unchanged.

The independent integer reconstruction checks original document hashes; canonical unique usage; exact allowance, discount, tax and cumulative proration arithmetic; invoice/usage allocations; credit provenance; confirmed fixture request/receipt/callback relationships; and every expected journal posting. A merely balanced but incorrectly attributed journal fails. Missing/orphan/duplicate postings, invoice drift and crossed native units fail. No floating point is used for money.

`UNKNOWN` provider attempts do not book payment solely because a modeled receipt suggests an effect. Company credit after a paid invoice may create a negative receivable without becoming a token refund. USD minor-unit books, Solana lamports and Base wei remain separate. Source callback provenance is retained, not independently reauthenticated against a real PSP.

## Financial interpretation

The current cohort has six illustrative invoices, 62 canonical usage events, 11 journals and 28 postings. Debits and credits each reconstruct to **708 USD minor units**. Five fixture collections total **354 USD minor units**; one zero-value invoice needs no payment. Receivable is zero. This is simulated bookkeeping, not cash in an Azums bank account, approved revenue recognition, a commercial tariff or a paid pilot.

| Item | Current evidence | Actual acceptance |
| --- | --- | --- |
| Infrastructure receivable/fixture cash | Exact retained invoice, callback and posting reconstruction | Real PSP/bank settlement and finance policy unverified |
| Company Solana fee expense | 40,000 modeled lamports across retained obligations | Actual SOL balance/spend/funding unknown |
| Company Base fee expense | 168,000,000,000,000 modeled wei across retained obligations | Actual ETH balance/spend/funding unknown |
| Reserve headroom | Arithmetic against illustrative allocation and low-water values | Not funded reserves; actual balances remain null |
| Vendor liabilities | No actual vendor invoice population verified | Unknown, never silently zero |
| Tax and pricing | Versioned illustrative rules recompute exactly | Counsel/finance commercial approval pending |

Both retained fixture fee policies are expired at the captured cutoff. The readiness report adds an explicit blocker; it does not renew them or authorize another sponsored operation. Positive modeled headroom cannot prove actual funds or valid current authorization.

## Readiness and public claims

[Readiness policy](readiness-policy.json) covers all 17 charter product lines. It preserves financial-policy `LOCAL_MONITOR_ONLY`, treasury `MANUAL_FIXTURE`, simulated risk, separately gated live CCTP, future roadmap products and explicit initial exclusions. USDT CCTP, Base USDT, EOA gasless guarantees, certified non-custody, automatic live sweeps, real PSP, actual funded reserves and unsupported live claims are rejected.

The checker reconstructs the saved finance report before trusting it. It compares local `/site`, `/assets/website.js` and `/developers` bytes with checked source and checks selected explicit sandbox/route disclosures. This is not a comprehensive review of every marketing sentence or a legal assessment. The current site is a local capability page, not a deployed incident/status service.

No status URL, uptime promise, actual responder, SMTP channel, signed SLA, executed terms, verified entity/country, jurisdiction allowlist or external approval is invented. A typed signature/approver field cannot turn this local checker into trusted counsel or finance authority. It has no live-enable flag: a consistent packet returns **`DO_NOT_ENABLE_LIVE`**, `approved_to_publish=false` and `full_m34_done=false`.

## Specialist and company handoff

- [Counsel review brief](counsel-brief.md): entity/service scope, customer/provider responsibilities, terms/liability, privacy/DPA, KYB/risk, regions and tax questions. It supplies no jurisdiction opinion or executed legal terms.
- [Data inventory](data-inventory.md): observed implementation and missing privacy/retention approvals. Documented controls are not compliance certification.
- [Company operations checklist](company-operations.json): owners by role and required evidence, with actual approval records still null.
- [Status, support and incident communication drafts](communications.md): unpublished templates and escalation requirements, no messages sent or SLA promised.

The user named Obinna Victor as solo founder and approved a planning packet earlier. That is not verification of incorporation, legal permissions, professional appointments, a finance close signoff or a launch decision. No outreach, specialist engagement, payment, contract execution or publication is performed here.

## Recorded validation

All 36 offline finance/readiness tests pass. The read-only [finance check](../../../evidence/v2/m34/finance-checks.json) reconstructs the [retained close input](../../../evidence/v2/m34/finance-input.json), [close report](../../../evidence/v2/m34/finance-close.json) and [trial balance](../../../evidence/v2/m34/trial-balance.csv). The [readiness report](../../../evidence/v2/m34/readiness.json) covers 17 features and nine open gates, returning `DO_NOT_ENABLE_LIVE`.

The [environment check](../../../evidence/v2/m34/environment-checks.json) verifies 14 original services, 25 exact applied migrations in each environment and all 155 frozen M30 runtime inputs/recipes. The 84 M30 Rust tests are inherited evidence, not rerun for this documentation/tooling change. Local credential scans pass; hosted CI and independent review remain unverified. The [release binding](../../../evidence/v2/m34/release.json) records the exact source and separate local tag; it is not a launch approval.

Next engineering milestone: **M35 — founder launch-certificate and gated private-beta preparation**. A local certificate checker cannot manufacture real company, customer, security, legal, finance, operations or native-provider approvals.
