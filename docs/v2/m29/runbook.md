# M29 fixture billing recovery

| Observation | Inspect | Safe next step |
| --- | --- | --- |
| Missing usage | Canonical product ID, final source state, account start, subscription timeline | Reconcile retained sources; do not create arbitrary billable counts or change a tariff retrospectively |
| Duplicate event | Logical source ID, meter and immutable usage hash | Replay retained usage; its identity and original price remain unchanged |
| Quota exceeded | Canonical UTC-month admissions and selected version | Inspect eligibility or change the test plan prospectively; do not reset counters or replace original in-flight intents |
| Invoice mismatch | Original JSON hash, source-linked lines, included quantities, rounding and earlier closes | Independently recompute; document a dispute and explicit bounded credit instead of editing the invoice |
| Collection timeout or absent/pending provider result | Original attempt, durable dispatch count, request hash, provider events | Keep UNKNOWN. Look up the original collection. No new collection, blind retry or racing credit |
| Authoritative decline | Authenticated original provider event and zero successful effect | A newly authorized attempt may be created while retaining the declined attempt |
| Callback rejected | MAC purpose/key, timestamp, exact bytes, environment, request/invoice hash, amount and currency | Correct trusted fixture transport; never mark an invoice paid from HTTP 200 or an operator assertion |
| Queued authority revoked | Creator membership/MFA and blocked attempt | Retain the blocked attempt; a currently authorized billing human can request a new attempt if no effect was dispatched |
| Overdue invoice | Outstanding receivable, due/grace time, credits and verified local provider records | Pause new intents; continue original recovery, callbacks, statements, disputes and exports |
| Credit after payment | Paid receipt, original tax/net and credit journal | Record an Azums billing credit; no automatic cash refund or token transfer is implied |
| Later source conflict | Original usage/price snapshot and current product evidence | Record review/dispute and approved adjustment; never rewrite history or double-charge the original source |

Fixture provider authentication and modeled native costs do not establish real payment or bank/PSP reconciliation. Production pricing, taxes, collection/refund controls, finance close and provider escalation require the separate approvals. Pre-activation local archives are catalog-checked, not an exercised restore. Applied migration bytes and existing financial evidence must be preserved.
