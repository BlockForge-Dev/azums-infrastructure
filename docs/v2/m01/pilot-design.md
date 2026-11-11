# Sandbox pilot and commercial discovery design

Version: 2.0.0 | State: PROPOSED — NO PARTNER AGREEMENT OR PRICE APPROVED

Objective: let a qualifying fintech evaluate a complete customer-wallet-to-collection/checkout-to-treasury/payout flow, identify adoption blockers and establish a credible purchase process. Owner: Obinna Victor. Seek two independent business partners; two stakeholders at the same business are not two partners.

## Readiness and boundaries

The preserved application currently supports identity and simulated diagnostics. It does not implement the wallet, collection, checkout, sweep, payout or billing journey proposed below. Do not invite a partner to test absent functionality as if it were ready. Early interviews may use labeled diagrams and prototypes. Schedule the full integration trial only when its dependencies, representative signer/chain fixtures and documentation pass readiness checks.

The pilot uses isolated sandbox data, fake/test signers and clearly labeled simulated assets where appropriate. It proves only the tested sandbox semantics. No customer production credentials, private keys, real funds, live fee-sponsor funding or guaranteed May launch date are required or promised. Provider certification and independent/live acceptance remain separate.

The proposed evaluation cadence is up to four weeks after mutual readiness, not a committed calendar deadline: baseline/access setup -> guided end-to-end integration -> failure and finance review -> customer acceptance and commercial decision. A partner may agree a different documented cadence. Missing readiness postpones the trial rather than silently reducing scope.

## Acceptance scorecard to agree with each partner

| Measure | Required baseline / trial evidence | Threshold status |
| --- | --- | --- |
| Integration effort | Engineer hours and elapsed time for the same journey; separate approvals/waiting | Customer-agreed threshold PENDING |
| Collection attribution | Test deposits mapped once to correct customer/order, with explicit unmatched cases | Correctness mandatory; workload/latency target PENDING |
| Authorization and treasury | Destination/asset/amount/expiry and revocation checks; restricted signer evidence | Forbidden actions denied in tested sandbox corpus |
| Recovery | Duplicate requests, signer/provider outage, uncertain broadcast, replay and batch partial failure | Zero unauthorized duplicate economic intents/effects in defined sandbox corpus; resolution-time target PENDING |
| Financial explanation | Principal, gas, sponsor charges, outcome evidence and separately billed infrastructure units | Reproducible sample ledger/invoice with no duplicate usage |
| Developer usability | Customer engineer follows published quickstart without hidden operator intervention | V2 under-90-minute first integration is a proposed target to measure, not achieved evidence |
| Adoption decision | Named decision maker, blockers, engineering commitment and documented willingness to pay | Customer-specific conditions PENDING |

Record numerator/denominator, test corpus, environment, commit, provider/fixture mode, retries and unresolved cases. Compare equivalent workflows; do not advertise sandbox speed as production savings or a benchmark against an incumbent without matched evidence.

## Paid-pilot discovery, not an invented tariff

Ask for current spend/currency/unit, proposed purchasing unit, budget owner, willingness-to-pay amount or range, procurement process, evaluation budget and conversion conditions. Record a refusal, uncertainty or a zero budget honestly. Separate pilot participation, stated willingness, an approved quote, signed commitment, invoice issuance and paid receipt.

No price amount, free-to-paid promise, discount or guaranteed ROI is authorized here. A quote should state currency, effective period, included operations, support effort, sponsorship/pass-through treatment, taxes if applicable, caps, acceptance and exit rules. Tariffs/unit economics belong to M07. An actual binding contract, invoice or collection requires the appropriate M02/M03 authority and a specific founder-approved commercial decision. M01 can capture intent without fabricating an executed contract or payment.

Customer principal remains outside Azums subscription collection. Failed or unpaid SaaS billing must not erase evidence or abandon in-flight customer payments.

## Trial closeout

Use the [acceptance template](pilot-acceptance-template.md). Each partner identifies its current provider, wallet/control model and business model, nominates reviewers, agrees the exact sandbox scope and records outcomes and exceptions. Accepted, rejected and inconclusive results remain distinct. No response is not acceptance. Add only an evidence-backed agreement to design-partners.csv; record any later withdrawal or scope change.
