# Provider integration and acceptance gates

The deployed production/staging databases and Rust financial state machines remain authoritative. Native adapters are a library inside the existing API, not another service or ledger. Provider diagnostics are private operator commands in `azums-api`; no web route accepts customer keys or arbitrary signing payloads.

## Order of work

1. Audit the actual fixture/native boundary and preserve the existing deployment/history. Done in the initial provider audit.
2. Prepare separate private test credentials and verify RPC network identities. Alchemy permits only Solana Devnet/Base Sepolia in its dedicated staging app. No mainnet endpoints are accepted by the connector.
3. Verify Turnkey service identity is outside the parent root quorum; allow only customer suborganization creation. Customer root credentials stay on the customer's device. Independently verify the resulting root quorum before funding, then test platform signing/export/root-escalation denial at the provider.
4. Seed exact proposed USD plans through Paystack's authenticated **test** API. Persist configuration dispatch before POST; reconcile uncertain outcomes rather than creating duplicates. Provider plan creation is not subscription checkout acceptance or currency/production approval. USD is currently rejected. Independently test the documented genuine provider webhook ping through a staging-only transport that cannot initialize or verify purchases, process financial webhooks or grant entitlements.
5. Implement explicit recurring-consent records, immutable original subscription-to-tenant binding, signed webhook intake, provider invoice/transaction verification, cancellation, grace and renewal reconciliation before enabling test checkout in the customer console. The existing manual-term route must not masquerade as auto-renewal. Production remains independently blocked.
6. Connect native observations and customer authorization to the existing wallet/admission/dispatch/settlement transactions. Preserve original-intent signature binding, exact raw units, dispatch persistence, finality rules and unknown outcomes. Operator diagnostics alone do not certify the hosted payout product.
7. Run genuine provider end-to-end scenarios; publish sanitized evidence and the exact production prerequisites. Do not replace missing evidence with local fixture results.

## Acceptance checklist

| Module | Required evidence before enabling the module |
| --- | --- |
| Alchemy read adapter | Correct Solana genesis and Base chain ID; genuine head/finalized reads, transaction/receipt retrieval, six-decimal official USDC observations; timeout/rate limits; WSS acknowledgment, notification and clean close; distinguish single-vendor observation from independent finality. |
| Turnkey provisioning | Restricted non-root platform principal; public-key-only customer enrollment; unique tenant/suborganization binding; customer-exclusive root quorum, no platform recovery override; duplicate/uncertain creation reconciliation. |
| Turnkey signing | Genuine denied platform transfer/export/policy escalation; customer-approved signature verified against exact original native bytes; Solana signer identity and EVM recovered address/chain/nonce match; customer credentials absent from server secrets, logs and frontend. |
| Native transfers | Fund genuine test wallets; verify preflight, original nonce/blockhash expiry, persisted dispatch and transaction identity; retrieve resulting transaction; verify exact balances and finality; no repeat submission after uncertain outcomes without reconciliation. |
| Paystack test plans | Authenticated test key and account binding; exact USD minor units/monthly or annual interval, test-domain provider plan IDs; no silent FX or live key; original creation dispatch retained. |
| Subscription checkout | Human MFA + billing write scope + explicit versioned fixed-fee renewal consent; provider plan independently fetched before init because a plan overrides request amount; original order persisted before external call; verified amount/currency/reference/mode/account/customer/plan before entitlement. |
| Renewals/invoices | Verified original subscription binding, independent provider invoice and transaction reads; unique invoice/transaction receipts, duplicate/out-of-order/reversal handling; no email-only tenant routing and no redirect-based activation; separate authorized variable collections. |
| Cancellation/dunning | Stop future fixed renewal while preserving paid term; notification outbox + seven-day grace; block only new chargeable work after grace; preserve monitoring, recovery, records and exports; failed/unknown cancellation remains unresolved until provider confirmation. |
| Pricing UI | Rust catalog only, exact cents, monthly/yearly comparison, monthly allowances on annual terms, proposed status, transparent overages, explicit settlement/renewal terms, unavailable rather than invented usage, disabled unimplemented plan changes. |
| Usage | Canonical genuine completed financial outcomes only; CCTP workflow one operation plus surcharge, internal legs excluded; exact arithmetic/overflow rejection; approved active-wallet definition; no historical fixture billing. |
| Production | Provider eligibility/currencies, cost validation, founder tariff approval, actual wallet capacity, security/custody assessment, provider/regulatory approvals and operational readiness all recorded. No test result alone approves production. |

## Current unavailable capability

The [founder-authorized temporary proof](turnkey-temporary-control-proof.md) has completed provisioning and control checks for one unfunded customer workspace. Two genuine customer challenge signatures verify; four authenticated platform signing/export/root-quorum write attempts are denied. The one-hour rule was actually deleted and final read-only checks confirm one retained child and zero native balances. These private Rust operator commands do not implement hosted customer enrollment, tenant binding, financial admission/dispatch/settlement or ongoing provisioning. The remaining module gates above still apply.

The hosted financial products still require native state-machine integration. No compliance provider has been supplied. There is no verified USDT Devnet mint in the configured asset scope; do not present a sample token as official USDT. The USD catalog does not imply Paystack has approved USD collection or settlement for this merchant. The new pricing UI must not turn incomplete subscription controls into successful actions.
