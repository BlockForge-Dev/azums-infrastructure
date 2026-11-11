# Azums V2 founder charter

Version: 2.0.1 | Updated: 11 November 2026 | Status: PLANNING APPROVED — FORMAL SIGNATURE PENDING

Source: supplied V2 Founder Charter pp. 1–5; BRD pp. 1–3; PRD pp. 1, 5–6; Roadmap p. 2. The source PDFs define the target; this working charter records decisions without certifying delivery.

## Company purpose and buyer

Azums is a B2B non-custodial stablecoin infrastructure platform. It enables fintechs and payment businesses to launch a customer-wallet, collection, checkout, payout and treasury product through unified APIs and managed orchestration, with financial controls, evidence and recovery throughout the lifecycle.

The recommended first buyer is a payment fintech with end-customer deposits and business payout workflows. Fintechs, payment providers, remittance businesses, marketplaces and embedded-finance developers are potential business customers; their end users are not automatically Azums contractual customers. Initial buyer fit, willingness to pay and comparative advantage require M01 evidence.

## Baseline product commitment

The [product-line manifest](product-lines.csv) is the detailed scope inventory. P0 is planned baseline scope, not a claim of working functionality.

- Wallet issuance/provisioning through approved external non-custodial signing providers, plus connection of existing wallets, ownership checks and capability labels.
- Dedicated customer deposit destinations, exact token identity, balance observations, deposit monitoring, finality, customer attribution, backfill and unmatched-payment handling.
- Payment orders, hosted checkout and payment links with expiry, partial, excess, wrong-token and late-payment handling.
- Single payouts and batches of independently authorized child payments, with explicit partial-failure handling.
- Gas sponsorship through certified Solana fee-payer and Base smart-account/paymaster paths, with fee disclosure, limits and abuse controls.
- Customer treasury registration and automatic sweeps only under restricted, revocable, enforceable signing authorization. Unsupported signing paths permit manual sweep only.
- Business onboarding/KYB gates, sanctions/KYT vendor integration, risk review, role separation, approval rules, beneficiary restrictions and spending budgets.
- Verified Outcomes, invoice/order/payout obligation linkage, source-attributed receipts, reconciliation, cases, safe recovery and a failure-testing environment.
- Organization identity, MFA, scoped keys, environment separation, sandbox, TypeScript SDK, API documentation, signed webhooks, dashboard, support, usage metering, subscription billing and invoice records.
- CCTP sandbox workflow and source/destination USDC verification. Live CCTP is P1, with its own independent release gate.

Core acceptance journey: a fintech onboards, provisions/connects a wallet, maps a deposit destination, creates checkout, receives and attributes funds, performs an authorized treasury sweep and payout, verifies the required business outcome, and reconciles a separately billed Azums invoice. Each approved chain/asset/signing path must be tested. Omitting a mandatory P0 feature narrows the release claim; it does not silently remove the feature from the baseline.

## Assets and custody

| Network / route | Planned assets | Boundary |
| --- | --- | --- |
| Solana | Circle native USDC and Tether-issued USDT (USDt) | Exact mint, program, decimals and provider capabilities verified at M10/M11 and dependent modules |
| Base | Circle native USDC | Exact contract and chain identity; no Base USDT promise |
| Solana ↔ Base | Native USDC via CCTP | Sandbox P0; separately certified live route P1; no USDT cross-chain route |

Azums must not store/reconstruct customer private signing keys, become the sole asset signer, gain unilateral spend authority or pool customer payment principal. Customer control may be held by the fintech, end user or an approved external signer under its verified model. End-user self-custody is a separate assertion and must not be assumed.

Wallet provisioning must use an actual external signing/derivation solution. A mapped deposit destination may be a wallet, derived address, token account or allocated destination; an address mapping is not proof of creation of a new private key.

Azums-owned fee-sponsor funds and revenue accounts are separate company operating funds. Sponsoring fees does not authorize a customer's asset transfer. A sweep must bind the permitted destination, asset, amount/budget, expiry and signer authority. Monitor-only integrations must be labeled accurately.

USDC and USDT are separate assets. No implicit conversion or assumption of interchangeability is allowed. Customer principal is never silently deducted to pay Azums subscription fees.

## Financial outcomes and recovery

Request acceptance, signing approval, submission, chain confirmation, finality, customer attribution and customer-ledger acknowledgment are distinct facts. Payment status and invoice/order fulfillment require their own declared evidence. Receipts identify independent observations, provider statements and customer assertions.

Timeouts remain unresolved until evidence establishes the outcome; they do not authorize duplicate economic transfers. Amounts use exact integer base units. Billable operations derive from authoritative unique product events; retries and duplicate webhooks must not create duplicate charges.

## Commercial model and differentiation hypotheses

Proposed model: free developer sandbox, production subscriptions and contracted usage fees, with separately priced eligible sponsorship, premium evidence and support. Price amounts, tariffs, margins and collection providers remain unapproved at M07/M29.

The five product bets are provider choice/portability within actual provider constraints, evidence-backed business outcomes, deterministic recovery, signer-enforced policy/treasury controls, and explainable total cost. They are hypotheses to measure against customer alternatives, not established market superiority.

## Exclusions and release target

The initial release does not promise fiat/bank account issuance, an exchange, stablecoin issuance, customer-key custody, broad swaps, cards, lending/yield, every chain, a proprietary bridge or autonomous agent finance. Later expansion requires separate product, partner, security and legal decisions.

May 2027 is a conditional private-beta target. Complete P0 infrastructure claims require the certified feature/chain/asset/signer matrix, legal authorization, independent security evidence, customer acceptance, billing integrity and operating readiness. If gates fail, the honest delivery is a narrowed, labeled sandbox preview. A working repository or signed founder charter does not activate live money.

## Founder and approval record

Obinna Victor is the user-named solo founder and leads the build through launch. On 11 November 2026, the founder approved charter/product scope 2.0.0, change control and the solo-founder authority boundaries. This 2.0.1 revision records those administrative facts; product scope is unchanged. The [approval record](approvals/2.0.0-planning.json) binds the exact reviewed 2.0.0 commit and manifest digest. [Ownership and authority](ownership-and-authority.md) records responsibilities, user-supplied identity and unresolved IP/equity matters. [Change control](change-control.md) is approved for planning revisions.

| Approval field | Recorded value |
| --- | --- |
| Founder name | Obinna Victor — user supplied; identity not independently verified |
| Founder model | SOLO FOUNDER — USER CONFIRMED |
| Charter / packet version | 2.0.1 administrative record; reviewed scope 2.0.0 approved; not formally signed |
| Scope adoption | PLANNING APPROVED — explicit user reply, 11 November 2026 |
| Change-control approval | PLANNING APPROVED — same reply |
| Version-bound approval date / reference | 11 November 2026; [reviewed 2.0.0 approval record](approvals/2.0.0-planning.json) |
| Signature artifact | NOT PROVIDED |
| Legal entity / shares / IP assignments | PENDING; M02 |

The preparer has not signed for the founder or assigned shares, advisers, vendors or legal authority.
