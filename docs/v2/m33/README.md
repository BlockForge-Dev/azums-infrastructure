# V2 M33 — Pilot and benchmark preparation

Status: LOCAL PILOT/BENCHMARK PREPARATION VERIFIED. Actual companies, written customer reports, independent baseline measurements, pricing feedback, signed commercial commitments and full M33 remain open.

The V2 roadmap criteria 103–105 require two companies to complete an agreed full baseline workflow and provide written acceptance/objections, measured setup/reliability/cost/reconciliation comparison, and a signed paid/conditional pilot or an explicit response to unwillingness to pay. The founder previously deferred recruitment and commercial work. This slice prepares the executable journey, recorded product demo, exact measurement/report tooling and real-trial protocol without inventing customers or outreach.

## Run the scripted product journey

```powershell
python tools/check_v2_m33_benchmark.py
python tools/check_v2_m33.py
python tools/check_v2_m33_evidence.py
node tools/check_v2_m33_demo.cjs
```

The runner requires the existing frozen M30 local stack, Node, Python/jsonschema and the pinned local Playwright/Chromium tooling for recording. It creates a new synthetic owner/tenant, external customer protocol helper and illustrative subscription. The M30 Rust application, SDK and 25 migrations remain unchanged. No deployment, provider connection, service stop, real chain transaction, real PSP payment or customer message is performed.

The [workload](workload.json) fixes two sequential trials per asset: Solana USDC, Solana USDT and Base USDC. Each follows nine phases: wallet provisioning; deposit assignment; collection/order; synthetic finalized receiving; sponsored payout; separately customer-approved manual treasury sweep; business assertion/issuer receipt/export; unknown-outcome recovery using original identity; and exact infrastructure invoice/fixture collection. A fixture invoice must be reconciled through its authenticated simulated callback before the next trial, preserving the existing dunning gate.

Every outgoing instruction uses customer/provider protocol signatures and retained dispatch identity. Gas sponsorship is separately authorized by the modeled company fee key. A Node verifier checks the receipt and protocol statements; it is a second implementation, not an external assessor or native chain verifier. Recovery retains an actual local timeout/unknown hold before lookup resolves the same modeled submission without another dispatch. Customer finance assertions and issuer receipts do not establish ERP delivery or native settlement.

The runner writes canonical release evidence only once. It refuses to replace existing observations/report directories before admitting a new journey. Reproduce in a separate checkout or preserve the existing Git-bound artifacts before an intentional new measurement run. Failed development attempts retain their synthetic database history and private diagnostics; they are not included as successful release trials.

## Interpret the measurements

```powershell
python tools/benchmark_m33.py evidence/v2/m33/observations.json --output evidence/v2/m33/report-copy
# Optional: --baseline <independently-retained-matching-internal-observations.json>
```

Elapsed values are exact `perf_counter_ns` strings. They include scripted operator/customer helper work, polling and unchanged API quota pacing. The separate scripted bootstrap timer is not human developer setup time. These are end-to-end local fixture phase measurements, not API latency, throughput, blockchain finality time, production reliability or a target service level. Each asset/phase has only two samples: the report shows min, nearest-rank p50 and max; p95 remains unknown for fewer than 20 samples.

Expected trials stay in the denominator when observations are missing, failed or unknown. Unknown does not become failure or success. The summary calls this a **scripted completion ratio**; actual payment reliability and human setup time remain null.

Modeled company fees are kept per asset and per ordinary-payout/manual-sweep phase. Solana amounts remain exact lamports; Base amounts remain exact wei. They are never summed across currencies, converted to USD, charged as pass-through or presented as actual spend. Illustrative invoice totals are immutable infrastructure snapshots, not per-transaction marginal costs or approved commercial prices. A `CONFIRMED_FIXTURE` collection is neither a real PSP payment nor a paid-pilot commitment.

There is no comparator in the current evidence. Without one the tool emits `NO_COMPARATOR_EVIDENCE` and no improvement ratio. An optional internal comparison requires the same canonical workload digest, complete successful samples and exact asset/phase/sample matches; self-comparison is rejected, zero baselines have no ratio, and output remains arithmetic on internal observations. External/incumbent, human and native records cannot be relabeled into this fixture schema. Real incumbent comparison requires the separately agreed [pilot protocol](pilot-protocol.md), verified source observations and customer review. No superiority or willingness-to-pay claim follows from this tool.

JSON duplicate keys, noncanonical numeric values, crossed native units, mismatched cost/invoice resource identities, altered workload, missing success evidence, false commercial/live flags and unconfined/overwritten report outputs fail validation. CSV exports retain exact CRLF bytes; timestamps are UTC and source digests bind the runner/report code.

## Product demo and pilot handoff

The recorded demo starts only after login/MFA in a separate unrecorded browser context, with a visible synthetic/no-live-payment disclaimer. It inspects the retained wallet, checkout, collection, payout, treasury, transaction-cost, receipt/recovery and billing surfaces. It creates no financial instruction through the browser. Desktop/mobile captures and the video remain local engineering evidence, not an independent usability study or customer report.

[Acceptance register](acceptance.json) contains three unassigned slots, zero actual companies, zero independent developers, zero paid pilots and zero real pricing-feedback items. Do not replace pending customer evidence with the scripted tenant. Use [pilot protocol](pilot-protocol.md) and [feedback template](feedback-template.json) when actual companies are recruited; no contact is made by this milestone. Real contact details, contracts and customer-sensitive artifacts belong in approved private storage, never the public fixture evidence folder.

CCTP, real provider/RPC/signing paths, KYB/KYT, native receiving/finality, restricted auto-sweep delegation, legal/finance signoff, hosted SRE and actual responders retain their earlier gates. The current journey is the declared three-asset wallet-to-treasury fixture scope, with manual sweeps and no CCTP measurement. Agree any additional baseline feature coverage explicitly before a customer trial.

## Observed local validation

All **6 scripted trials / 54 phases**, **24 offline benchmark tests**, **6 canonical database reconstructions** and **6 rendered demo checks** pass. The retained state contains 18 original payout dispatches, 12 modeled company-fee records, six receipts/recovery cases and six reconciled illustrative invoices. Five positive invoices have one confirmed fixture collection each; the zero-value invoice is `NO_PAYMENT_DUE` with zero collection effects.

| Asset | Trials | Sponsored payout p50 (s) | Manual sweep p50 (s) | Modeled fee per payout or sweep sample |
| --- | --- | --- | --- | --- |
| USDC_SOL | 2 | 11.052 | 13.248 | 5000 lamports |
| USDT_SOL | 2 | 11.290 | 13.247 | 5000 lamports |
| USDC_BASE | 2 | 10.043 | 9.559 | 42000000000000 wei |

These are nearest-rank p50 **scripted phase** times with only two samples, including helpers, polling and quota pacing. They are not chain speed, isolated API latency or production performance. Actual native fees, human setup and payment reliability remain unknown. The report has `NO_COMPARATOR_EVIDENCE`, zero improvement ratios and zero independent/company/commercial acceptance.

The [recorded product demo](../../../evidence/v2/m33/demo/scripted-product-demo.webm) starts after MFA with a synthetic disclaimer. [Desktop transaction tracing](../../../evidence/v2/m33/demo/transaction-costs.png) and [mobile invoice inspection](../../../evidence/v2/m33/demo/invoice-mobile.png) were visually inspected. Source Rust/runtime/SDK inputs remain unchanged; both original environments retain 14 running services in total and 25 exact migration checksums each. The 84 Rust tests remain inherited M30 evidence; no Rust rebuild/deployment or hosted CI run is claimed.

Evidence: [raw observations](../../../evidence/v2/m33/observations.json), [benchmark report](../../../evidence/v2/m33/report/benchmark-report.json), [exact latency CSV](../../../evidence/v2/m33/report/latencies.csv), [offline tests](../../../evidence/v2/m33/tool-checks.json), [retained-state checks](../../../evidence/v2/m33/retained-state-checks.json), [demo checks](../../../evidence/v2/m33/demo/demo-checks.json), [environment checks](../../../evidence/v2/m33/environment-checks.json), [credential scans](../../../evidence/v2/m33/credential-checks.json) and [source binding](../../../evidence/v2/m33/release.json). Annotated local tag: `v2-m33-pilot-preparation-local-v0.1.0`. No remote publication is implied.

Next engineering milestone: **M34 — finance, legal and go-to-market readiness preparation**. Real specialist approvals and launch readiness cannot be supplied by internal tests.
