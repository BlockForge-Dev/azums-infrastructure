# Discovery interview and redacted evidence template

Use a 30–40 minute conversation. Start with the participant's recent real workflow; show the Azums concept after describing the current process to reduce leading answers. Request consent for notes/recording and intended sharing. Use a redacted participant ID in Git; record role, organization alias and whether the person is a potential buyer, user or industry expert.

## Questions

1. What product do you operate, who are its customers, and how does it earn money? Which part of the payment workflow do you personally own?
2. Walk through the last customer wallet or payment integration: provisioning/connection, deposit destination, checkout or collection, attribution, treasury movement, payout, reconciliation and infrastructure bill. Which steps are absent or handled manually?
3. Which wallet/signing, chain/RPC, payment, risk and billing services do you use today? Who can sign or recover keys, approve payouts and change treasury destinations? Ask for descriptions, not credentials.
4. Which networks and exact stablecoins are actually required? Would Solana USDC/USDT and Base USDC cover a useful workflow? Record unmet rails as gaps, without promising expansion.
5. How long did your last integration take from first access to the first end-to-end test and then live operation? Separate waiting for approvals from engineering hours; record source and measurement window.
6. In a stated recent period, how many active wallets, deposits, checkout orders, payouts, sweeps and failed/unknown operations did you process? Separate counts from monetary value, and separate observed records, estimates and withheld figures.
7. Describe the last unresolved, delayed, duplicated, wrong-token, late or partially paid transaction. What broke, who investigated, how long did it take and what did it cost? Request a redacted artifact if permitted.
8. How do you fund gas, consolidate funds and obtain sweep authorization? What happens when gas runs out, the signer is unavailable or a transfer times out?
9. When does your system credit a customer or close an invoice? Which evidence comes from the chain, provider, merchant or internal ledger? Which disagreements require manual review?
10. What would make replacing or adding infrastructure too expensive? Include migration, address/key portability, contract/export limits, compliance, retraining, lock-in and engineering effort. What works well with your incumbent?
11. Who chooses a provider, who controls budget and what approval/procurement process applies? What do you currently pay, in which currency/unit/period, and what can you disclose?
12. Show the concept: one non-custodial wallet-to-collection/checkout-to-treasury/payout flow with risk controls, recovery and outcome evidence. Which part would change a real result for your team? Which missing feature would prevent adoption?
13. What measurable result would justify paying? Ask for a customer-proposed price range/currency/unit, budget owner, timing and conditions before showing any hypothetical tariff. A compliment or unpriced letter of interest is not purchase evidence.
14. Would you assign an engineer and an operations reviewer to a sandbox trial when the required flow is ready? Which scenario, date, time allocation, baseline artifacts, success thresholds and decision maker can you explicitly commit to?

## Evidence note template — leave unknown fields unknown

Interview ID / date / participant role / organization alias / interviewer: [pending]. Consent and allowed sharing: [pending]. Buyer qualification basis: [pending]. Redacted source artifact path/hash: [pending].

Current provider and wallet/control model: [unknown]. Business model and customer job: [unknown]. Actual workflow: [unknown]. Required chain/asset/capabilities: [unknown].

Onboarding baseline: [value, unit, date range, source, measured vs estimate]. Actual activity volume: [operation, count, window, source; withheld if unavailable]. Existing fees: [amount, currency, unit, period, source; do not imply a public tariff].

Last incident: [facts and source]. Capability gaps: [specific missing behavior, frequency and impact]. Switching costs: [hours/cost/constraints and source]. Counterevidence / incumbent strengths: [facts].

Willingness to pay: [exact statement if permitted, amount/currency/unit/conditions or explicit unknown/decline; budget owner and procurement step]. Sandbox participation: [who agreed to what, when, and evidence; interest alone is not agreement].

Customer-reviewed acceptance scenario: [scenario ID, customer edits, thresholds, evidence and review date]. Follow-up owner/date: [pending]. Researcher interpretation: [clearly separated from quotes/facts].

## Counting rules

Count only completed interviews with distinct redacted stakeholder IDs, consent and accessible redacted evidence. Do not count founder assumptions, role-play, synthetic conversations, public web pages, an unanswered invitation or an expert who is not a qualifying buyer stakeholder. Link every accepted scenario and partner commitment to a real organization and evidence. Record missing baseline data explicitly; M01 is still open when critical required facts are unavailable.
