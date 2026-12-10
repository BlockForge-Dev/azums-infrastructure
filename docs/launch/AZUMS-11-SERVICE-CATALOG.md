# Azums 11-service catalog

## Company and launch scope

Azums is a unified non-custodial stablecoin infrastructure platform for fintechs and payment businesses. Wallet infrastructure gives businesses a starting point for collections, checkout, payouts, gas, treasury, cross-chain settlement, risk checks, verified outcomes, recovery and developer tooling. Customer-controlled keys and authorization remain central to the operating model. [V2 founder charter](../v2/m00/charter.md) · [Adopted Financial Correctness Strategy](../strategy/2026-11-22/README.md)

**Track A** proves the first authorized testnet journey with two independent fintechs. The immediate priority is ordinary self-service wallet setup. **Track B** records certification decisions for all eleven services and completes the mandatory launch gates for each route. The Track B backlog can advance alongside the scoped Track A pilot. [Release gates](PRIVATE-BETA-RELEASE-GATES.md)

## Product scope and definition of done

| Service | Scope | Definition of done |
| --- | --- | --- |
| 01 Azums Wallets | Customer-controlled provisioning and bring-your-own-wallet connection, Solana and Base, external signers, ownership proof, recovery, revocation, subscription capacity, pagination and monitoring | Customers repeatedly provision or connect genuine wallets through ordinary authenticated workflows. Evidence proves holder ownership, tenant isolation and customer-only transfer authority. |
| 02 Azums Collections | Dedicated destinations, USDC and intended USDT monitoring, exact asset identity, finality, attribution, signed notifications and indexing recovery | Genuine supported deposits reconcile to the correct customer after interrupted observation with one canonical credit per deposit. |
| 03 Azums Checkout | Merchant branding, hosted checkout, payment links, order expiry, partial, excess, late and wrong-token handling, status and signed events | An independent tester completes a genuine testnet order through the payer interface and can verify its business outcome. |
| 04 Azums Payouts | Authorized single and batch transfers, beneficiary and amount binding, signing policies, idempotency, finality, partial batch failures and uncertain recovery | Genuine authorized payments settle, negative requests are denied and a retry or failure cannot create a duplicate transfer. |
| 05 Azums Gas | Solana fee-payer and supported Base account-abstraction paymaster, eligibility, tenant budgets, spending limits, abuse controls and fee reconciliation | Each enabled route independently records actual fees and denies ineligible or over-budget activity. |
| 06 Azums Treasury | Owned wallet connection, restricted sweep policies, thresholds, scheduling, beneficiary control, fees, reconciliation and recovery | Customer-authorized sweeps obey the permitted source, destination, amount, budget and time, and reconcile on both sides. |
| 07 Azums Cross-Chain | Certified native USDC Solana and Base CCTP routes, source authorization, burn, attestation, mint, destination evidence, fees and uncertain recovery | Each supported route reaches verified destination finality and reconciles fees and message identity through the original workflow. |
| 08 Azums Risk & Compliance | Business KYB, supported sanctions and blockchain risk checks, monitoring, reviewer policy, cases, restrictions and provider failure handling | The approved provider and internal controls enforce the route’s policy, preserve decisions and hold processing when required evidence is unavailable. |
| 09 Azums Verified Outcomes | Business obligations and allocations, settlement evidence and provenance, customer ledger acknowledgment, signed receipts, independent verification and discrepancies | A business or auditor independently reconstructs the outcome and distinguishes chain settlement from fulfillment of the underlying obligation. |
| 10 Azums Recovery | Uncertain state, original operation identity, reconciliation, recovery after signing, network and delivery failures, investigation and audit | Each certified workflow survives injected failures with accepted operations retained, unsafe retries prohibited and unresolved cases traceable. |
| 11 Azums Developer Platform | Tenant onboarding, scoped credentials, OpenAPI, TypeScript SDK, sandbox, signed webhooks, dashboard, support, incidents, Command Center, provider monitoring, billing and invoices | An independent business uses the supported SDK and documented APIs to integrate an enabled service without manual engineering intervention from Azums. |

Commercial infrastructure is mandatory across the platform. Track pricing, entitlement, costs, overage, metered usage, invoices, processor acceptance and renewals independently from customer principal. Add SDK languages when design partners supply concrete demand and integration requirements. [Commercial and billing readiness](COMMERCIAL-AND-BILLING-READINESS.md) · [M33 pilot protocol](../v2/m33/pilot-protocol.md)

## Launch evidence

- [Service certification and status](11-SERVICE-CERTIFICATION-MATRIX.md)
- [Service evidence, blockers and next actions](SERVICE-BY-SERVICE-ACCEPTANCE.md)
- [Exact network, asset and signer routes](NETWORK-ASSET-SIGNER-READINESS.md)
- [Platform reliability requirements](PLATFORM-RELIABILITY-REQUIREMENTS.md)
- [Private beta release gates](PRIVATE-BETA-RELEASE-GATES.md)
