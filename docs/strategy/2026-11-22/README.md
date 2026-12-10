# Azums strategy adoption and local implementation

Azums — Stablecoin Infrastructure Built for Financial Correctness.

Adopted direction: one existing non-custodial platform, focused initially on marketplaces and stablecoin-native fintechs. Verified Outcomes and recovery support the platform; they do not replace wallets, collections, checkout, payouts, treasury, gas, cross-chain, risk, developer infrastructure or billing.

The supplied strategy-adoption instructions are the authority for this work. The separately named **Financial Correctness Strategy & Product Expansion** document was not included in the attachment and was not found in the repository/attachment search. Its location was requested. The unrelated Downloads `strategy.md` is not an Azums strategy source. Additional decisions in the missing document are not inferred or adopted by implication.

## Deliverables

1. [Architecture assessment](architecture-assessment.md).
2. [Capability and implementation matrix](capability-matrix.md), with [whole-source inventory](audit-source-inventory.json).
3. [Financial correctness gap analysis](correctness-gaps.md).
4. [Prioritized milestones and definitions of done](implementation-plan.md).
5. [Marketplace Payments Kit](marketplace-kit.md).
6. [Stablecoin Fintech Infrastructure Kit](fintech-kit.md).
7. [Agentic Payments RFC](agentic-payments-rfc.md), deferred and not enabled.
8. [Website, customer dashboard and Command Center changes](customer-experience.md).
9. [RSG-02 protection and dependencies](rsg02-dependencies.md).
10. [Test evidence and remaining acceptance](acceptance.md).

Implementation is in `.local/strategy/2026-11-22-correctness`, copied from the exact verified checkpoint. No application changes are merged into the root working tree or the RSG-02 candidate. [Final manifest](final-manifest.json) identifies the review patch, exact changed-file ZIP, standalone proposed SDK package and source hashes. No separate financial processor, database, custody/signing provider or authentication system is introduced.

The audited RSG-02 foundation candidate is source `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`; its execution approval remains absent in local records. This assignment authorizes no SSH, deployment, provider operation, worker restart, wallet creation or real-money action.
