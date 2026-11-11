# Three draft customer workflow hypotheses

Version: 2.0.0 | Status: DRAFT HYPOTHESES — ZERO CUSTOMER VALIDATIONS

These are research prompts derived from V2 scope, not customer stories or acceptance evidence. No named customer, transaction volume, provider defect, timing improvement or purchase intent is claimed. Each must be revised with a real customer and its review evidence before entering customer-scenarios.csv.

## S01 — Customer-wallet collections and treasury on Solana USDT

Hypothesis: a payment fintech needs customer-specific deposit attribution and reliable consolidation into its own treasury before business payouts.

Journey: qualify organization -> provision/connect customer-controlled external-signer wallet -> map official-USDT deposit destination -> create checkout/payment order -> observe and finalize incoming USDT -> attribute customer/order -> apply risk and restricted sweep authorization -> move eligible funds to registered customer treasury -> authorize a same-chain payout -> link required outcome evidence and customer-ledger acknowledgment -> generate a separate, reproducible infrastructure usage invoice.

Acceptance to negotiate: correct wallet/customer/asset mapping; no duplicate deposit attribution or economic payout under replay; sweep destination/limits/revocation enforced; chain finality and customer credit distinct; net principal, sponsor fees and infrastructure charges explained. Verify wrong-mint, missing gas, under/overpayment, late deposit, signer outage and uncertain sweep without blind resubmission.

Customer evidence needed: actual wallet/signing provider and control model, current onboarding hours, deposit and payout counts/window, cost of manual attribution, incident examples, required success thresholds, technical owner and budget process. All currently UNKNOWN.

## S02 — Merchant/marketplace checkout and settlement on Base USDC

Hypothesis: a platform needs checkout orders linked to customers and traceable merchant-treasury settlement before paying sellers or refunds.

Journey: register merchant/customer scope -> provision/connect supported wallet and native-USDC destination -> create expiring checkout -> match finalized payment to order -> distinguish partial, excess, wrong-asset and late funds -> apply certified sponsor path when eligible -> authorize treasury sweep -> approve merchant/seller payout -> verify required obligation and customer ledger acknowledgment -> export outcome evidence and separate usage invoice.

Acceptance to negotiate: exact chain/asset/recipient/amount binding, transparent sponsorship with budget limits, independent asset authorization, no invented order payment or customer credit, correct partial/late handling, observable reorg/finality changes and no duplicated charge under webhook replay. Test payout timeout and a substituted treasury recipient. A fiat bank settlement is outside this scenario.

Customer evidence needed: actual checkout flow/provider, merchant ledger model, financial reviewer, current integration time, checkout/payment volumes, manual exceptions, platform take-rate/business model and customer-defined settlement expectations. All currently UNKNOWN.

## S03 — Funded business payout batches with recovery on Solana USDC

Hypothesis: a business-payment or contractor platform needs incoming funding linked to its customer, authorized treasury consolidation and a safely recoverable payout batch.

Journey: onboard business -> provision/connect its wallet and deposit destination -> create funding order -> detect/finalize/attribute incoming native USDC -> authorize limited sweep to its treasury -> reserve approval/fee budgets -> submit independently authorized payout children -> record partial failures and unresolved children separately -> reconcile completed obligations and customer acknowledgments -> produce per-operation evidence and replay-safe invoice.

Acceptance to negotiate: retries preserve immutable economic identity; one unknown child does not relaunch successful children; unauthorized budget/destination change denied; fee payer cannot authorize asset spend; failed or unresolved flows retain evidence and an assigned recovery action. A timeout alone never proves failure. CCTP may be a separate optional trial only after its sandbox flow is ready; live cross-chain is not promised here.

Customer evidence needed: actual funding source and wallet model, payout cadence/count/window, batch approval policy, current exception resolution time, known switching costs, supported networks, finance owner and willingness-to-pay evidence. All currently UNKNOWN.

For each customer version record its interview ID, organization, source artifacts, complete journey, agreed thresholds and explicit review date. The three drafts do not satisfy roadmap item 4.
