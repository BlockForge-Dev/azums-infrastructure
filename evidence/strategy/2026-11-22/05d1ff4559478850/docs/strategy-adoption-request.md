# AZUMS — Strategy Adoption, Execution Priorities & RSG-02 Protection

I have provided the document **AZUMS — Financial Correctness Strategy & Product Expansion**.

I want this adopted as the strategic direction for Azums.

However, understand the following instructions carefully.

## 1. This Is Not a Restart

Azums is already a substantial B2B non-custodial stablecoin infrastructure platform.

We have implemented wallets, collections, checkout, payouts, gas sponsorship, treasury, cross-chain, compliance, Verified Outcomes, recovery, developer infrastructure and billing.

Our RSG-01 local reliability acceptance has passed.

RSG-02 real-provider integration and Hostinger staging acceptance are underway.

**Do not rebuild capabilities we already have.**

Do not introduce another financial execution engine, separate database, duplicate compliance system or incompatible authorization architecture.

## 2. Protect RSG-02 First

Before doing anything, inspect the current RSG-02 status.

Our existing Hostinger staging rollout has strict approval boundaries.

If the staging wallet foundation rollout has completed, verify and document its actual result.

If it has not completed, preserve its existing authorization and execution state.

Do not assume any previous approval authorizes additional deployment, SSH access, database changes or provider operations.

Do not restart paused financial workers or enable Turnkey wallet creation.

Keep all new strategy-related development isolated from the existing staging release candidate until it passes the relevant tests.

No production or staging deployment is authorized through this strategy assignment.

## 3. Audit Before Implementing

Read the complete existing codebase.

Create a capability matrix showing:

- What is fully implemented.
- What is partially implemented.
- What is missing.
- What is already tested.
- What still requires real-provider acceptance.
- What needs improvement to support the new strategy.

Map each proposed improvement to the existing Rust module, API, database model, SDK and frontend component.

Identify whether any proposed change would require a schema migration, break an API contract or invalidate existing reliability evidence.

**Do not implement a replacement for something that already works.**

## 4. Prioritize the Financial Correctness Foundation

Our primary differentiation is:

**Stablecoin infrastructure built for financial correctness.**

Prioritize improvements to:

1. Durable financial operation identities.
2. Customer-controlled authorization.
3. Policy enforcement at the signer and backend boundaries.
4. Verified Outcomes.
5. Accurate business obligation matching.
6. Safe financial recovery.
7. Evidence integrity and independently verifiable receipts.
8. Provider independence where technically supported.
9. Operational monitoring and investigation.
10. Consistent APIs, SDKs and webhooks.

Preserve our non-custodial architecture.

Never relax signing, security, financial correctness, tenant isolation, idempotency or spending-budget guarantees.

## 5. Build Two Focused Solution Kits

After identifying existing capabilities, prepare:

**Azums Marketplace Payments Kit**

A reusable integration experience covering customer wallets, stablecoin checkout, attributed collections, seller payouts, financial evidence and recovery.

**Azums Stablecoin Fintech Infrastructure Kit**

A reusable integration experience covering wallet provisioning, deposits, payments, treasury, authorization, compliance controls, reconciliation and operational monitoring.

Both solutions must use our existing infrastructure.

Do not create independent payment-processing systems for these verticals.

Deliver working sandbox examples and TypeScript SDK integration guides where the existing APIs support them.

Do not claim unsupported or unverified real-money capabilities.

## 6. Agentic Payments Must Remain Separate

Create a technical RFC for safe AI-agent-initiated financial operations.

It must cover delegated authorization, spending limits, one-use permissions, agent identity, approvals, revocation, prompt-injection resistance and safe recovery.

This is a future capability.

Do not implement or enable autonomous live-money execution during RSG-02.

Do not let agent-generated instructions become financial authorization.

## 7. Strengthen the Customer Experience

Audit the existing customer dashboard, internal Command Center and premium public website.

Produce accurate content and integration changes supporting the positioning:

**Azums — Stablecoin Infrastructure Built for Financial Correctness.**

Explain our complete platform, not just Verified Outcomes.

Show how wallets, collections, checkout, payouts, treasury, risk and recovery work together.

Create the Marketplace and Stablecoin Fintech solution experiences.

Preserve existing frontend routes, authentication and API contracts.

Do not publish claims of production readiness or superiority that have not been demonstrated.

## 8. Engineering Rules

For every proposed improvement:

- Identify the actual existing implementation.
- Document the defect, limitation or opportunity.
- Explain the intended customer benefit.
- Preserve existing financial invariants.
- Write positive and adversarial tests.
- Include concurrency and failure-recovery coverage where applicable.
- Test authorization and tenant isolation.
- Verify API and SDK compatibility.
- Re-run affected RSG-01 regression gates.
- Preserve source and evidence integrity.

Keep RSG-02's accepted release candidate isolated from these changes.

Use additive, reviewable changes rather than broad rewrites.

## 9. Execution Order

Follow this order:

**Phase A — Current-state audit**

Review the provided strategy document, actual codebase and RSG-01/RSG-02 status.

**Phase B — Gap analysis**

Identify only the changes that meaningfully improve the existing platform.

**Phase C — Implementation plan**

Prepare a dependency-ordered plan covering correctness, product integration, solution kits and developer experience.

**Phase D — Local implementation**

Implement safe, additive improvements that do not conflict with RSG-02 or require unauthorized external actions.

**Phase E — Reliability acceptance**

Run affected tests and record evidence before proposing integration into the staging candidate.

**Phase F — Future capabilities**

Document Agentic Payments, expanded provider integrations and additional SDKs separately.

Do not begin future expansion features before the core correctness improvements and real-provider acceptance are addressed.

## 10. Final Deliverables

Provide:

1. Current Azums architecture assessment.
2. Existing capability versus proposed capability matrix.
3. Financial correctness gap analysis.
4. Prioritized implementation milestones with definitions of done.
5. Marketplace Payments Kit specification.
6. Stablecoin Fintech Infrastructure Kit specification.
7. Agentic Payments RFC.
8. Public website and customer dashboard improvements.
9. RSG-02 integration and dependency assessment.
10. Test evidence and remaining acceptance requirements.

Classify the engineering work as:

- Already implemented — no changes needed.
- Requires strengthening.
- Missing and appropriate to build now.
- Deferred until after RSG-02.
- Requires founder approval.

## FINAL DIRECTIVE

We are building one coherent Azums financial infrastructure platform.

Financial correctness is our engineering foundation.

Non-custodial authorization is our security foundation.

Verified Outcomes and recovery are our reliability differentiators.

Marketplaces and stablecoin-native fintechs are our initial customer focus.

**Do not confuse adding strategic differentiation with rebuilding the entire company.**

Preserve everything that already works, strengthen what needs improvement, and produce evidence for every significant claim.

Continue protecting RSG-02 and its deployment boundaries.