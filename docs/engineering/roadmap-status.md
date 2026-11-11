# Current roadmap — V2 M00–M35

Updated: 11 November 2026. Source: [V2 roadmap](../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), version 2.0.

Active: [V2 M01 discovery and pilot-design packet](../v2/m01/README.md). The user requested advancing after M00 planning approval. M01 preparation proceeds with the unsigned M00 charter still explicitly open. The user replaced the previous source documents and requested starting from the beginning. The previous skip-ahead sequencing no longer defines the active roadmap. Obinna Victor approved M00 planning scope, change control and authority boundaries on 11 November 2026. The formal charter signature is still pending, so M00 is not complete. The [V1 roadmap snapshot](roadmap-status-v1.md) is historical and superseded.

| V2 milestone | Required result | Current state |
| --- | --- | --- |
| M00 | Founder charter, company category and ownership | PLANNING APPROVED — FORMAL SIGNATURE PENDING |
| M01 | Buyer discovery and paid-pilot design | ACTIVE — preparation ready; 0/12 buyer interviews, 0/3 customer-grounded scenarios, 0/2 agreed sandbox partners; actual measurements/WTP open |
| M02 | Incorporation, finance and legal entity formation | NOT STARTED UNDER V2 |
| M03 | Jurisdiction, product compliance and non-custodial legal opinion | NOT STARTED UNDER V2 |
| M04 | Competitive product scope and parity matrix | NOT STARTED UNDER V2 |
| M05 | BRD, PRD, API contracts and financial threat model | NOT STARTED UNDER V2 |
| M06 | Signing, RPC, gas, KYT and PSP provider selection | NOT STARTED UNDER V2 |
| M07 | Revenue model, tariffs, subscription and unit economics | NOT STARTED UNDER V2 |
| M08 | Greenfield repository, CI/CD and secure environments | NOT CERTIFIED UNDER V2 — historical local implementation overlaps; gap review required |
| M09 | Multitenancy, team access, KYB and onboarding | NOT CERTIFIED UNDER V2 — historical local implementation overlaps; gap review required |
| M10 | Asset and network registry + source connection | NOT STARTED UNDER V2 |
| M11 | External non-custodial signer adapter and key-boundary proof | NOT STARTED UNDER V2 |
| M12 | Programmable customer wallet provisioning (Solana + Base) | NOT STARTED UNDER V2 |
| M13 | Dedicated deposit destinations and user attribution | NOT STARTED UNDER V2 |
| M14 | Solana USDC and USDT indexer and finality | NOT STARTED UNDER V2 |
| M15 | Base USDC indexer and finality | NOT STARTED UNDER V2 |
| M16 | Collection API, deposit detection, webhooks and unmatched queue | NOT STARTED UNDER V2 |
| M17 | Payment order and hosted stablecoin checkout | NOT STARTED UNDER V2 |
| M18 | Payout transaction engine for Solana and Base | NOT STARTED UNDER V2 |
| M19 | Batch payout orchestration and partial success | NOT STARTED UNDER V2 |
| M20 | Financial authorization, policies and budgets | NOT STARTED UNDER V2 |
| M21 | Solana gas fee payer sponsorship | NOT STARTED UNDER V2 |
| M22 | Base sponsored gas on certified smart-account path | NOT STARTED UNDER V2 |
| M23 | Customer treasury registration and auto-sweeping | NOT STARTED UNDER V2 |
| M24 | KYT, sanctions, KYB and risk control integration | NOT STARTED UNDER V2 |
| M25 | USDC CCTP transfer orchestration on Solana and Base | NOT STARTED UNDER V2 |
| M26 | Verified Outcomes: orders, invoices, payout obligations | NOT STARTED UNDER V2 |
| M27 | Proof receipts, reconciliation exports and evidence verifier | NOT STARTED UNDER V2 |
| M28 | Recovery engine and Financial Failure Lab | NOT STARTED UNDER V2 |
| M29 | Subscriptions, metering and full billing ledger | NOT STARTED UNDER V2 |
| M30 | Dashboard, API docs, SDK, website and customer support | NOT STARTED UNDER V2 |
| M31 | Independent signing, treasury, product and billing security assessment | NOT STARTED UNDER V2 |
| M32 | Production SRE, provider redundancy, backup/restore and customer support | NOT STARTED UNDER V2 |
| M33 | Pilot customers, comparator benchmark and pricing feedback | NOT STARTED UNDER V2 |
| M34 | Full finance, legal and go-to-market launch readiness | NOT STARTED UNDER V2 |
| M35 | Founder launch certificate and gated private beta | NOT STARTED UNDER V2 |

## Historical implementation mapping

| Historical label | Overlapping V2 work | Boundary |
| --- | --- | --- |
| V1 M06 engineering foundation | V2 M08 | Existing Rust/API/worker/PostgreSQL/Compose and local tests; V2 fake signer/indexer, delivery/environment/hosted gates still need review. |
| V1 M07 identity sandbox | V2 M09 | Existing organizations, roles, MFA, keys and UI; KYB, pricing-plan/legal eligibility and isolation of future financial objects remain open. |
| V1 next M08 asset registry | V2 M10 | Not implemented; V2 M06 provider dependencies must be tracked. |

The existing code, database, SQL migration bytes, tags and evidence are preserved. Old test counts certify only their recorded local scope. No V2 milestone becomes complete through renumbering. No deployment, provider contract, customer interview, legal approval or live payment is implied by this planning reset.
