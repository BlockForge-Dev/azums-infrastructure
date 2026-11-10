# Azums founder charter

Version: 0.1.2 | Prepared: 10 November 2026 | Status: DRAFT FOR FOUNDER REVIEW

Source: Founder Charter v1.0, 10 November 2026, amended by the user's Solana USDT decision (SC-001). This is a business/product charter, not a signed incorporation document or legal opinion.

## 1. Company purpose

Azums enables fintechs and payment businesses to build and operate stablecoin financial products through one non-custodial integration, with inspectable evidence of what each payment accomplished.

Mission: Make controlled, verifiable stablecoin payments accessible through developer-friendly infrastructure.

Product promise: Connect customer-controlled signing, operate supported payments, reconcile them against declared obligations, and expose the highest outcome state justified by evidence.

## 2. Buyer and initial problem

Initial buyer: B2B fintech/payment product and engineering teams operating repeat deposits or payouts, with an existing customer ledger and an engineer plus finance/operations contact for a pilot. Serviceable customer geographies remain a legal/product decision.

Problems to validate at M01: multi-vendor integration burden; unsafe or ambiguous retries; manual invoice matching; missing settlement visibility; and difficulty explaining unresolved payments. Willingness to pay and comparative advantage remain hypotheses until measured with customers.

## 3. MVP scope

| Network | Included asset | Boundary |
| --- | --- | --- |
| Solana | Native USDC | Exact issuer mint, program, decimals and environment verified at M08 |
| Solana | Issuer-issued USDT | Exact issuer mint, program, decimals and environment verified at M08; SC-001 |
| Base | Native USDC | Exact issuer contract, chain ID, decimals and environment verified at M08 |

Included capabilities: tenant isolation, roles and scoped API keys; customer wallet and signer connections; asset-aware balances and deposit monitoring; externally signed same-chain payouts; enforceable policy/approval paths where signer capabilities support them; payment obligations and allocation; source-attributed outcome evidence and signed receipts; recoverable exception workflows; signed webhooks; developer dashboard; TypeScript SDK; isolated sandbox; and separate subscription/usage billing.

CCTP V2 between Solana and Base remains conditional and USDC-only. Solana USDT does not add Base USDT, USDT cross-chain transfers, or an Azums bridge.

## 4. Customer custody and authority

Customer funds and private keys remain controlled by the customer and its external signing systems. Azums does not accept, generate, escrow, export or recover customer private keys in the MVP.

The customer controls its own account ledger. Azums records public wallet references, authorized requests, observations and reconciliation evidence. An Azums infrastructure administrator does not automatically become a customer payment approver or signer.

Spend controls are enforceable only where the integrated signer rejects instructions lacking valid policy authorization. Other integrations must be described as observe-only. Azums cannot prevent an unrestricted wallet owner from transferring outside Azums.

## 5. Payment and evidence rules

Payment request acceptance, signing authorization, broadcast, chain finality, customer ledger acknowledgment and verified business outcome are distinct facts.

Amounts use exact asset base units and currency minor units, never floating point. USDC and USDT are separate assets: an obligation for one is not satisfied by the other without a separately approved conversion/allocation contract. The MVP has no automatic conversion.

An immutable intent and idempotency key identify one economic instruction. A timeout produces an unresolved state until evidence establishes what happened; it does not authorize a fresh payment. Unknown in-flight operations retain reservations according to the eventual safety contract.

Outcome verification requires every condition declared by the customer's outcome contract. A signed Azums receipt proves integrity of Azums's statement; source attribution distinguishes chain observations from customer-provided ledger claims. Missing evidence remains visible.

## 6. Commercial model

The business customer pays Azums through separate subscription and contracted usage billing. Customer payment principal is not an Azums balance or default source of subscription fees. Gas and partner charges are separately attributed where supported.

Billable units are contracted unique operations, not HTTP retries, repeated scans or webhook attempts. Prices, allowances, taxes, billing currency and collection provider are pending M04 decisions. Source-document example prices are not an approved tariff.

## 7. Explicit exclusions

Outside MVP: customer key/fund custody; own token or stablecoin; direct fiat accounts or conversion; card issuance; lending/yield; arbitrary tokens or networks; proprietary bridges; automatic USDC/USDT swaps; unrestricted ERP integrations; and guaranteed universal finality.

This is a greenfield project. Previous Azums code, tests, milestones, deployments and certifications are not inherited. Any future reuse must pass this project's requirements and validation.

## 8. Launch and governance

Target: a gated private beta in May 2027. Dates do not override applicable legal permission, external security assessment, financial correctness, customer acceptance or operational readiness.

Production access defaults disabled. This charter does not authorize mainnet money movement or binding customer/vendor contracts. Binding authority requires an established legal entity/authorized signatory and the recorded authority register.

The user has confirmed that they are the solo founder and will lead Azums from the ground up through launch. The founder owns company direction, product decisions and technical delivery. Founder legal name, legal share records, incorporation jurisdiction, actual entity status, legal adviser, available funding and spending thresholds remain pending. No co-founder or additional engineering hire is assumed.

## 9. Adoption and amendment

User-confirmed direction: build the supplied greenfield Azums product. User-confirmed scope amendment: add USDT on Solana. User-confirmed operating model: solo founder leading the build through launch. Formal charter adoption, business authority and financial commitments remain pending.

Changes to assets, networks, custody, signing authority, fiat activity, billing or launch geography require a recorded scope decision, affected requirements, accountable owner and relevant acceptance evidence before activation.

## 10. Founder approval record

| Field | Value |
| --- | --- |
| Founder legal name | PENDING |
| Founder model | SOLO FOUNDER - user-confirmed |
| Co-founders | NONE - user-confirmed |
| Other authorized representatives | NONE APPOINTED IN THIS PACKET |
| Legal entity and jurisdiction | PENDING |
| Approved charter version and artifact digest | PENDING |
| Approval/signature reference | PENDING |
| Approval date | PENDING |

This blank approval record is not a signature. An actual founder approval must identify the version approved; this artifact is not marked signed until that record exists.
