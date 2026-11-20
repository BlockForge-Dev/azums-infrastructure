# **AZUMS — How the Entire Platform Works, Service by Service**

To understand Azums properly, we need to look at it from three perspectives:

1. **Azums as a company:** What infrastructure are we actually selling?
2. **The integrating business:** What happens when a fintech uses our services?
3. **Reliability:** What exactly are we promising, and what happens when something goes wrong?

I reviewed the Azums V2 founding and engineering blueprint. Its central idea is important:

**Azums is not simply a payment processor, wallet provider or reconciliation tool. It is a B2B stablecoin infrastructure platform that allows businesses to build financial products without independently building all the underlying blockchain infrastructure.**&#x20;

AZUMS_V2_Complete_Founding_Engineering_Blueprint.pdf



We're initially targeting USDC and USDT on Solana, and native USDC on Base, with USDC cross-chain transfers through CCTP as a separately certified capability.

One distinction throughout this explanation: these are the **intended workflows and reliability commitments**. They don't mean every service has already passed real-provider testing or production certification.

## **1. The complete picture of Azums**

Imagine a fintech called **GlobalPay** wants to launch a product where customers can receive digital dollars, make payments and send money internationally.

Without Azums, GlobalPay might need to integrate wallet infrastructure, blockchain RPCs, token indexers, signing services, transaction monitoring, compliance providers, webhook delivery and reconciliation systems independently.

With Azums, GlobalPay integrates a unified infrastructure platform.

## **GlobalPay**

The fintech's own app, customers, brand and financial ledger

## **AZUMS**

One API · One operational platform · Unified financial evidence

Wallets

Collections

Checkout

Payouts

Gas

Treasury

Cross-chain

Risk

Outcomes

Recovery

Developer APIs

Billing

**Blockchain networks**

Solana · Base

**External signing**

Turnkey / approved signers

**RPC infrastructure**

Alchemy / fallback providers

**External intelligence**

Approved KYT / KYB providers

Conceptual architecture. Provider accounts and integration plans are not evidence of production readiness.

An important point about money ownership:

**Azums does not need to hold GlobalPay's customers' USDC.** The stablecoins remain in customer-controlled or fintech-controlled wallets, according to the actual signing arrangement. Azums coordinates operations and maintains reliable records of what happened.

GlobalPay remains responsible for its own customer-facing service and financial ledger. Azums provides the infrastructure events and evidence GlobalPay needs.

## **2. The shared workflow behind every service**

Every Azums service should follow a consistent lifecycle, even when its particular blockchain operations are different.

**1. Business sends an API request**

Authenticated organization, environment and request identity

**2. Azums validates and evaluates policies**

Assets, permissions, risk, limits, signing requirements

**3. Azums records a durable operation**

Idempotency, audit history and recoverable execution state

**4. The required external action occurs**

Signing, blockchain observation, transaction submission or vendor processing

**5. Azums independently verifies the result**

Provider truth · Blockchain evidence · Finality · Matching

**6. Business receives status and evidence**

API · Signed webhook · Dashboard · Receipt · Recovery case if needed

The most important rule is:

**Receiving an API request is not the same as successfully completing a financial transaction.**

Likewise, submitting a transaction to Solana or Base is not the same as proving it settled—or proving a business invoice was paid.

That distinction is central to Azums's reliability design.

## **3. Workflow of every Azums service**

### **Service 1 — Azums Wallets**

**What businesses buy:** The ability to create or connect blockchain wallets for their own customers without building wallet provisioning and signing infrastructure.

Workflow

GlobalPay requests wallet → Azums checks authorization → Turnkey or an approved signer provisions wallet → Azums records ownership and signing capabilities → GlobalPay receives wallet ID and public address

Suppose GlobalPay onboards a customer named Ada. It asks Azums to provision a Solana wallet for Ada, using the approved customer-controlled signing arrangement.

Azums returns an address that GlobalPay can display inside its own app. Ada can then receive supported stablecoins through that wallet.

Alternatively, if GlobalPay already uses its own compatible wallet/signing provider, it can connect that infrastructure without requiring a new wallet.

**What GlobalPay experiences:** An API to provision or connect wallets, an inventory of customer wallets, public addresses, supported assets and signing status.

**What reliability means here:** No phantom wallet creation, no duplicate customer mapping, no leaked private keys and no claim that a wallet is usable until provisioning and control evidence are verified.

If Turnkey times out during provisioning, Azums must determine whether the wallet was actually created before trying again.

### **Service 2 — Azums Collections**

**What businesses buy:** The ability to receive stablecoins and automatically identify which customer or business obligation each deposit belongs to.

Deposit destination → Customer transfers USDC/USDT → Chain observer detects transfer → Token and finality verification → Customer attribution → Signed notification

Imagine Ada sends **100 USDC on Solana** to her GlobalPay deposit address.

Azums monitors the relevant blockchain events, verifies the actual token mint, destination, amount and finality, then identifies Ada's wallet mapping.

GlobalPay receives a signed deposit event and can update Ada's balance in its own ledger according to GlobalPay's rules.

**What GlobalPay experiences:** Deposits appear automatically in its system, with clear pending and verified states. Its developers do not need to build a complete blockchain indexing system.

**What reliability means here:** No missed deposits after an RPC interruption, no double-credit from duplicated events, and no acceptance of a counterfeit token simply because it uses the symbol USDC.

### **Service 3 — Azums Checkout**

**What businesses buy:** The ability to accept stablecoin payments through hosted payment pages, branded checkout and API-driven payment orders.

Merchant creates order → Azums generates checkout link → Buyer sends supported stablecoin → Azums detects and verifies payment → Order status updated → Merchant notified

Suppose a marketplace uses Azums to sell a $250 service.

The marketplace creates a payment order for 250 USDC. Azums generates a hosted page displaying the network, token, exact amount, destination and expiration details.

The payer transfers the stablecoin. Azums tracks it and updates the order's financial state.

**What the business experiences:** It can embed a payment button or redirect customers to a hosted checkout, then use signed webhooks to update the order in its own application.

**What reliability means here:** A 200 USDC payment toward a 250 USDC order is not incorrectly marked fully paid. Late payments, overpayments, wrong-token transfers and expired orders are handled explicitly.

### **Service 4 — Azums Payouts and Batch Transfers**

**What businesses buy:** The ability to send authorized stablecoin payments to one recipient or thousands of recipients, without building all the execution and tracking machinery.

Create payout → Validate recipient, asset and limits → Screen risk → Customer-controlled signing → Broadcast → Verify outcome → Deliver receipt

GlobalPay needs to pay a supplier 1,000 USDC on Base.

It sends an authorized payout request. Azums validates the payment, coordinates approval with the permitted signer, prepares and submits the transaction, and checks the blockchain result.

For a batch of 1,000 suppliers, Azums tracks every child payout separately.

**What GlobalPay experiences:** A payout API, progress statuses, detailed transaction history, beneficiary records and a clear result for each payment.

**What reliability means here:** A timeout must not lead to a second 1,000 USDC payout unless the first attempt has been safely resolved.

If 998 batch payments succeed, one fails and one remains uncertain, the batch must clearly report those three outcomes rather than simply declaring everything successful or failed.

### **Service 5 — Azums Gas**

**What businesses buy:** An easier experience for eligible blockchain transactions, without forcing every end user to manage the network's native fee token personally.

Gas sponsorship requested → Check eligibility and budgets → Estimate fee → Apply approved sponsorship mechanism → Execute authorized transaction → Record actual expense

Consider a GlobalPay user with USDC but no SOL.

For an eligible Solana transaction, Azums could coordinate a separate fee payer to cover the network fee while the customer still authorizes movement of their USDC.

On Base, the comparable experience depends on a supported smart-account and paymaster configuration.

**What GlobalPay experiences:** Customers can have a smoother transaction experience on certified paths. GlobalPay sees sponsorship eligibility, actual network expenditure, limits and usage reports.

**What reliability means here:** Gas sponsorship cannot be abused to drain Azums's operational funds. Limits must be enforced under concurrency, and sponsored transactions must retain the customer's required asset-signing authorization.

### **Service 6 — Azums Treasury**

**What businesses buy:** Automated consolidation and management of stablecoins between their own customer-controlled or business-controlled wallets.

Register treasury wallet → Verify control → Configure sweep policy → Monitor confirmed balances → Approve/authorize sweep → Transfer → Reconcile

Suppose GlobalPay has 2,000 customer deposit wallets.

Rather than manually inspecting and consolidating funds, it can configure a supported policy that sweeps eligible confirmed balances from designated wallets into its own treasury wallet.

The actual transfers must follow enforceable authorization policies.

**What GlobalPay experiences:** Treasury balances, sweep configuration, minimum thresholds, scheduled or triggered sweep records and exception reporting.

**What reliability means here:** No unauthorized treasury movements, no switching the destination address, no double sweep following a timeout, and no assumption that a deposit disappears because a later sweep fails.

### **Service 7 — Azums Cross-Chain**

**What businesses buy:** A unified way to move native USDC between Solana and Base through a supported CCTP route.

Authorize USDC transfer → Burn on source chain → Verify source → Obtain CCTP attestation → Mint on destination → Verify receipt → Complete

Suppose GlobalPay holds 5,000 native USDC on Solana but needs that amount on Base.

Azums coordinates the permitted CCTP workflow.

**What GlobalPay experiences:** A cross-chain transfer request and a single progress view showing source, destination, supported fees and actual transfer state.

**What reliability means here:** A successful source burn is not the same as successful destination delivery.

If the attestation or destination mint is delayed, Azums must keep the transfer in transit and investigate. It must never automatically burn another 5,000 USDC simply because a timer expired.

This service is for supported **native USDC routes**, not unrestricted USDT bridging or automatic currency conversion.

### **Service 8 — Azums Risk and Compliance**

**What businesses buy:** Risk checks, wallet screening integrations, authorization policies and investigation workflows around their stablecoin activity.

Wallet or payment request → Sanctions/risk checks → Policy evaluation → Allow, review or deny → Record evidence → Continue only if authorized

Suppose a GlobalPay payout targets an address flagged by a verified external intelligence source.

Azums can pause the proposed payment for review under the configured compliance policy.

The business's compliance team can inspect the evidence and take an authorized decision.

**What GlobalPay experiences:** Risk decisions, alerts, compliance cases, approval requirements and an auditable history.

**What reliability means here:** An unavailable screening API must not silently translate to "wallet is safe." Risk decisions should include reasons, timestamps and evidence quality.

The in-house Azums Intelligence engine we've discussed would supplement this service, initially through sanctions data and internal monitoring rules. It would not automatically replace a specialist blockchain-intelligence provider.

### **Service 9 — Azums Verified Outcomes**

This is one of Azums's most strategically important capabilities.

**What businesses buy:** Evidence not merely that a transaction appeared on-chain, but whether the corresponding financial obligation was satisfied.

Consider a merchant invoice requesting **500 USDC**.

| Payment authorized            | &#x20;Yes           |
| ----------------------------- | ------------------- |
| Blockchain transfer finalized | &#x20;Yes           |
| Actual amount received        | **400 USDC**        |
| Invoice requirement           | **500 USDC**        |
| Business obligation           | Partially satisfied |

The blockchain transaction succeeded. But the invoice is not fully paid.

Azums should preserve both facts.

**What the business experiences:** An outcome view linking blockchain settlement, payment allocation, invoice status, optional ledger acknowledgment and supporting evidence.

**What reliability means here:** Azums must not equate "transaction succeeded" with "business completed."

Where supported, it can provide a cryptographically signed receipt that identifies independently verified facts and distinguishes them from claims supplied by the business.

### **Service 10 — Azums Recovery**

**What businesses buy:** The ability to understand and safely resolve unsuccessful, delayed, inconsistent or uncertain financial workflows.

Operation becomes uncertain → Preserve original identity → Investigate provider/chain evidence → Determine what happened → Safely resume, reconcile or escalate

Suppose GlobalPay requests a payout, and Azums loses its connection to Solana immediately after transaction submission.

Azums doesn't know yet whether the transfer settled.

A weak system might submit another transaction.

A reliable Azums implementation preserves the original transaction identity, checks the network and signer records, and decides what can safely happen next.

**What GlobalPay experiences:** An understandable status, investigation history, support escalation and evidence-backed resolution—not a permanent spinner or an unexplained failure.

**What reliability means here:** Unknown must remain unknown until there is evidence to resolve it. Recovery must never create unauthorized duplicate financial movement.

### **Service 11 — Azums Developer Platform**

**What businesses buy:** A unified integration experience across the underlying infrastructure.

Register business → Configure sandbox → Generate scoped API credentials → Integrate SDK/API → Configure webhooks → Complete tests → Request production activation

GlobalPay's developers shouldn't have to independently learn multiple wallet vendors, indexers and blockchain systems for every routine workflow.

They should interact with documented Azums APIs and use the dashboard for configuration, monitoring and diagnostics.

**What GlobalPay experiences:** A developer portal, SDKs, API keys, sandbox, webhooks, logs, documentation and technical support.

**What reliability means here:** Versioned API behavior, consistent error messages, verifiable webhook signatures, safe retries and test environments that never accidentally initiate production transactions.

### **Service 12 — Azums Billing**

This is different from stablecoin payment processing.

**What businesses buy:** A subscription to Azums infrastructure, with included usage and separately disclosed eligible charges.

Subscribe → Use infrastructure → Meter canonical operations → Apply allowances → Generate invoice → Collect approved payment → Reconcile billing

GlobalPay pays its Azums subscription through a supported billing provider such as Paystack, where approved.

Meanwhile, its customers' USDC remains completely separate.

**What GlobalPay experiences:** A predictable plan, usage dashboard, fee explanations, invoice history and subscription-management controls.

**What reliability means here:** No double billing from retried API requests or webhooks, no hidden charges, and no marking a Paystack invoice paid before the payment is actually verified.

The V2 blueprint explicitly separates customer principal, operational gas expenditure and Azums's own SaaS revenue.&#x20;

AZUMS_V2_Complete_Founding_Engineering_Blueprint.pdf



## **4. What does reliability actually mean for Azums?**

This is the heart of the company.

A stablecoin infrastructure platform can have excellent API uptime and still be financially unreliable.

Imagine a system with 99.99% uptime that occasionally pays a supplier twice. A business will not trust that platform.

Or one that reports a successful payment when the merchant actually received the wrong amount.

**Reliability at Azums means making financial operations correct, durable, observable, secure and recoverable—even when networks, providers, servers or users behave unexpectedly.**

I would define it across six dimensions.

**1. Financial correctness**

No unauthorized payouts. No duplicate financial actions caused by retries. Correct assets, amounts, destinations and approval policies.

If Azums cannot establish the truth, it must not manufacture a successful or failed result.

**2. Durability**

When Azums accepts a financial operation, the relevant record must survive application restarts, worker crashes and temporary infrastructure outages.

A customer should not lose transaction history because a service restarted.

**3. Availability and continuity**

APIs, dashboards, transaction observers and workers should remain available according to defined service objectives.

When an external provider is unavailable, Azums should degrade predictably, preserve pending work and resume safely after recovery.

**4. Transparency**

Businesses should know whether an operation is awaiting approval, submitted, pending settlement, finalized, partially completed or unresolved.

They should have access to the underlying evidence, subject to their permissions.

**5. Recoverability**

Failed callbacks, RPC interruptions, stale indexes and uncertain transaction outcomes should have documented recovery procedures.

Recovery should preserve the original financial intent, avoid unsafe replay and explain the eventual outcome.

**6. Security and policy enforcement**

Tenant isolation, non-custodial signing boundaries, spending limits, permissions and compliance controls must remain effective even under failures, concurrency or malicious behavior.

### **How we measure reliability**

The blueprint proposes a **99.9% API availability objective**, but explicitly treats it as a target to validate, not a proven SLA.

For Azums, I would build a reliability scorecard around these measurements:

| Reliability indicator            | What Azums must measure                                                |
| -------------------------------- | ---------------------------------------------------------------------- |
| API availability                 | Percentage of successful, available API service time                   |
| Deposit attribution accuracy     | Deposits assigned to the correct customer and asset                    |
| Deposit detection lag            | Time between chain observation/finality and recorded status            |
| Unauthorized duplicate transfers | Count of duplicate economic actions caused by execution/retry failures |
| Payout outcome accuracy          | Agreement between Azums status and verified blockchain result          |
| Webhook delivery                 | Delivery success, delay and eventual redelivery                        |
| Recovery resolution              | Time to resolve ambiguous or failed operations                         |
| Reconciliation accuracy          | Agreement between on-chain events, orders and recorded obligations     |
| Signing policy violations        | Unauthorized transfers prevented and violations detected               |
| Billing correctness              | Whether charges can be reconstructed from unique billable operations   |

We must set numeric production targets after testing the actual Alchemy, Turnkey, blockchain and deployment behavior—not invent them for marketing.

The blueprint also requires failure testing, independent evidence, recovery drills and operational readiness before live certification.&#x20;

AZUMS_V2_Complete_Founding_Engineering_Blueprint.pdf



## **5. What reliability means to a fintech integrating Azums**

This is different from what reliability means internally.

An Azums engineer thinks about queues, PostgreSQL transactions, RPC health, worker crashes, idempotency keys, finality and signer policies.

A fintech using Azums thinks about business outcomes.

| What GlobalPay wants           | What reliability should mean to GlobalPay                                    |
| ------------------------------ | ---------------------------------------------------------------------------- |
| Create 10,000 customer wallets | Every usable wallet has a correct owner and signing configuration            |
| Accept customer deposits       | Deposits are detected and correctly attributed, even after temporary outages |
| Accept merchant payments       | Merchants receive truthful payment status and can fulfill safely             |
| Pay 1,000 suppliers            | No unintended duplicates, accurate per-recipient outcomes                    |
| Sponsor transaction gas        | Users receive the intended experience without unexpected spending            |
| Automate treasury transfers    | Only explicitly authorized balances move to approved destinations            |
| Transfer USDC across chains    | Source and destination results are separately tracked and recoverable        |
| Enforce risk policies          | Restricted transactions cannot bypass enforceable controls                   |
| Investigate disputed payments  | Finance staff can retrieve trustworthy supporting evidence                   |
| Recover from incidents         | Previously accepted operations don't silently disappear                      |
| Pay for infrastructure         | Bills are transparent, predictable and independently reconcilable            |

So the central value proposition is not merely:

"We make it easy to send USDC."

It is:

**"We give your business infrastructure to build and operate stablecoin financial products, with predictable authorization, trustworthy transaction states, and evidence-backed recovery when things go wrong."**

That is a substantially more valuable promise.

## **6. What happens when something goes wrong?**

The following table is especially important. This is where Azums should differentiate itself in practice.

| Incident                              | Unreliable behavior                         | Expected Azums behavior                                                          |
| ------------------------------------- | ------------------------------------------- | -------------------------------------------------------------------------------- |
| Solana RPC becomes unavailable        | Deposit monitoring stops permanently        | Preserve checkpoints, switch provider where supported, backfill missing activity |
| Payout submission times out           | Send the money again                        | Keep outcome uncertain, reconcile original attempt before retry                  |
| Customer sends wrong token            | Mark invoice paid based on ticker/amount    | Detect actual token identity and flag unsupported payment                        |
| Customer pays only part               | Mark checkout successful                    | Record partial payment and remaining obligation                                  |
| Webhook delivery fails                | Merchant never receives payment information | Retry durably; merchant can also query canonical status                          |
| Turnkey signing request is denied     | Pretend transfer succeeded                  | Preserve denial and never broadcast an unauthorized transfer                     |
| Gas sponsorship limit reached         | Continue spending company funds             | Deny additional sponsorship under the approved policy                            |
| CCTP destination mint delayed         | Repeat the source burn                      | Keep transfer in transit and investigate original bridge lifecycle               |
| Compliance provider unavailable       | Treat address as low risk                   | Hold or route affected actions for review under approved policy                  |
| Business account suspended            | Abandon in-flight transfers                 | Block disallowed new activity while preserving monitoring and lawful recovery    |
| Paystack payment verification delayed | Activate subscription immediately           | Keep invoice pending until the payment is independently verified                 |

Reliability does **not** mean every transfer will always succeed or that every blockchain will always be available.

It means the system handles those realities correctly and provides the business with an accurate explanation of what happened.

## **7. What does Azums look like inside an integrating business?**

This is where the product becomes real.

Let's say GlobalPay integrates Azums Wallets, Collections, Checkout and Payouts.

GlobalPay doesn't need to show the Azums logo to all its users.

It may build the entire customer experience under its own brand.

## **GlobalPay**

Illustrative customer app

Example

Available stablecoin balance

# **1,250.00 USDC**

Receive

Send

Activity

Recent activity

USDC received

Solana · Example finalized deposit

+500 USDC

Supplier payout

Base · Example pending payout

−200 USDC

Conceptual experience only. Balances, transactions and states are illustrative, not live Azums data.

Behind this simple customer-facing app is the complete Azums infrastructure.

GlobalPay's frontend handles its customer interactions. GlobalPay's backend maintains its business ledger and calls Azums. Azums performs the supported infrastructure workflows and returns evidence-backed statuses.

### **Meanwhile, GlobalPay's operations team sees something different**

## **Azums · GlobalPay Workspace**

Conceptual business operations dashboard

Simulated

# **1,482**

Verified deposits

# **328**

Completed payouts

# **3**

Open exceptions

# **99.1%**

Example webhook delivery

Operations requiring attention

Payout — PO-1042

Uncertain outcome

Provider response timed out after submission. Original transaction is being reconciled before any retry is authorized.

Evidence and case history available

This is the key to understanding our customers:

**A business integrates Azums's infrastructure to build its own customer experience. Azums provides the APIs, operational dashboard, transaction evidence and recovery tooling behind that experience.**

The business doesn't necessarily need to buy or use every module.

A merchant may use only Checkout. A remittance business may use Wallets, Payouts and Risk. An enterprise may use Treasury, Gas and Verified Outcomes.

That modularity is important to both product design and pricing.

## **8. A complete example: from a customer deposit to a verified supplier payout**

Here is the experience I would use as Azums's flagship demonstration.

1. **GlobalPay integrates Azums**

   It creates an organization, configures supported wallets, credentials, policies and webhooks, passes sandbox tests and receives production authorization where approved.
2. **Ada receives a wallet**

   GlobalPay requests a Solana wallet for Ada. Azums provisions it through an authorized signing integration and returns the address.
3. **Ada receives 500 USDC**

   Another party sends USDC. Azums observes the transfer, checks token identity and finality, and informs GlobalPay of the verified deposit.
4. **GlobalPay credits Ada's account**

   GlobalPay updates its own customer ledger. Azums retains blockchain evidence but does not become the owner of Ada's funds.
5. **Ada requests a 200 USDC payment**

   GlobalPay sends Azums a payout request. Azums verifies policy, coordinates authorized signing and submits the transaction.
6. **Azums verifies the actual result**

   The system checks the transaction and settlement evidence. If uncertain, it investigates rather than guessing or blindly submitting again.
7. **GlobalPay receives the outcome**

   Azums produces the supported evidence and signed webhook. GlobalPay can update the payment status in Ada's app.
8. **GlobalPay reconciles and operates**

   Its finance team sees the matching records, any unresolved exceptions and relevant fees. Azums charges GlobalPay separately for contracted infrastructure usage.

That complete journey—not just one successful API response—is what we need to demonstrate to fintech customers.

## **9. What belongs to Azums, and what belongs to the business?**

One of the most important things to get right before launching is the responsibility boundary.

| Responsibility                    | Azums                                         | Integrating business                                      |
| --------------------------------- | --------------------------------------------- | --------------------------------------------------------- |
| Wallet infrastructure APIs        | Provides and operates supported integrations  | Chooses and authorizes wallet model                       |
| Customer signing authority        | Coordinates authorized signing                | Retains required signing control                          |
| Stablecoin principal              | Does not take custody                         | Controlled through customer's approved wallet arrangement |
| Blockchain observation            | Provides tracking and verified events         | Uses events in its products                               |
| Customer balances and liabilities | Provides supporting transaction facts         | Maintains its own authoritative customer ledger           |
| Payment execution                 | Coordinates supported authorized workflow     | Authorizes requested payment                              |
| Risk and compliance               | Provides controls, data adapters and evidence | Retains applicable business-specific legal obligations    |
| Customer support                  | Supports infrastructure incidents             | Owns its end-user support relationship                    |
| Service reliability               | Owns Azums platform behavior                  | Owns its application and integration behavior             |
| SaaS billing                      | Bills for Azums services                      | Pays agreed infrastructure charges                        |

External providers and blockchain networks add additional responsibilities, which must be formally defined in integration and customer agreements.

The distinction matters because **Azums should never promise to be the authoritative owner of customer funds or the legal fulfiller of every business transaction merely because it observes settlement**.

## **10. How we prove Azums is actually reliable**

We shouldn't claim reliability merely because the backend was developed in Rust or because the system passes unit tests.

I would put every major service through four levels of proof.

| Level                | What we demonstrate                                                                                |
| -------------------- | -------------------------------------------------------------------------------------------------- |
| Functional           | The workflow works correctly under normal conditions                                               |
| Adversarial          | Invalid amounts, forged events, unauthorized signing and concurrent requests are safely rejected   |
| Failure and recovery | Crashes, timeouts, RPC outages, incomplete transfers and duplicate callbacks are handled correctly |
| Production pilot     | Real authorized usage is monitored, measured and reconciled with independent evidence              |

Then we need to compare Azums with what customers currently use.

For example, if a fintech previously spent several hours investigating an uncertain payout, we want to demonstrate that Azums can reliably present the evidence and shorten that investigation.

If onboarding previously required five integrations and weeks of development, we want to measure whether Azums reduces that burden.

If customer support repeatedly has to investigate missing deposits, we want to measure detection lag, attribution accuracy and the number of manual investigations.

Those measurements are what turn reliability from engineering language into a purchasing reason.

The V2 blueprint's north-star metric is particularly useful: **the number of active businesses completing an entire wallet → receive/checkout → payout/sweep → verify → reconcile workflow without manual intervention from Azums.**&#x20;

AZUMS_V2_Complete_Founding_Engineering_Blueprint.pdf



## **11. What the Azums company should ultimately stand for**

I see three levels of value.

**Level 1 — Infrastructure**

Wallets, collections, checkout, payouts, gas, treasury and cross-chain operations.

Businesses use Azums to build stablecoin-powered products.

**Level 2 — Financial reliability**

Authorization, durable execution, finality verification, safe retries, risk controls, reconciliation and recovery.

Businesses use Azums to operate those products with greater confidence.

**Level 3 — Verifiable business outcomes**

Evidence linking financial movement to the actual customer obligation, with explainable outcomes and reproducible records.

Businesses can understand, substantiate and reconcile what their financial workflows actually accomplished.

Our differentiation should come from **how well those three levels work together**.

Privy can help a company build wallets. Other providers can handle stablecoin collections, payouts and treasury. Several competitors also offer reliability features.

Azums's opportunity is to make the full financial lifecycle more coherent, verifiable and recoverable for the fintechs we target.

That advantage still has to be proven through real integrations and customer results.

## **My recommendation: the next test Azums should perform**

Before adding another major service, create one end-to-end **Financial Reliability Demonstration** in the existing Azums sandbox.

Use a fictional fintech with 100 customer wallets. Demonstrate valid deposits, partial checkout payments, authorized payouts, treasury sweeps, a deliberately interrupted RPC connection, a rejected signing request and a duplicated webhook delivery.

Require the system to preserve correct balances and operation identities, avoid unauthorized duplicate transfers, show truthful statuses, resolve supported recovery scenarios and produce independently inspectable evidence.

Once Alchemy and Turnkey are genuinely integrated, repeat the appropriate scenarios in the actual provider test environments.

This would give you something extremely valuable: **a demonstrable explanation of what Azums does, why reliability matters, and why a business should pay to integrate it.**

Ultimately, I want a fintech founder to be able to say:

> We use Azums because it gives us the infrastructure to build our stablecoin product, and when a payment, wallet operation or blockchain provider behaves unexpectedly, we can still understand exactly what happened and what to do next.

**That is the kind of trust Azums should build its company around.**