# Hosted Paystack acceptance: initial payment passed, renewals blocked

The actual staging customer flow completed through the existing Rust APIs: ordinary support-account signup, Zoho email verification, QR/TOTP enrollment, organization creation, Launch monthly plan selection, exact fixed NGN quote, separate currency and renewal consents, provider-issued checkout, published test-card payment, provider success, return to Azums and independent backend verification. No frontend financial response was intercepted or substituted.

The original purchase is `7e8342b5-f518-4933-a15a-0c9266b6896a` in the task-created acceptance organization `1b8a71b3-9762-4aca-9e13-2946df0a3666`. There is one app checkout, one verified receipt and one active paid grant, all for **13,392,111 NGN minor units (NGN 133,921.11)**. The first verified term ends on 19 December 2026. The displayed USD catalog reference and exact NGN charge were explicitly reviewed; no silent FX substitution was made. No real funds were charged.

The initial browser lost its response body during provider navigation. The original record was recovered through the authorized customer API, and its original checkout was resumed. No second initialization or payment was submitted. An automated test browser later encountered a provider security-verification loop. The already-connected ordinary Chrome session loaded the provider normally. No CAPTCHA, passkey or security challenge was bypassed. Only the task-created customer's own new MFA credential was used; founder MFA was untouched.

## Renewal mismatch and cleanup

The authenticated provider response for the original future subscription returned `amount=13392100`, while its own nested plan and the accepted quote both specify `13392111`. It also omitted the embedded customer/plan account metadata required by the current adapter. The backend rejected the response; no connected subscription or verified renewal invoice was created. The exact-price check was retained. A regression now explicitly rejects that observed amount truncation even when the remaining account fields match.

The mismatched external **test** artifact was disabled once through the provider's documented cancellation operation after checking the original test account, subscription, customer, authorization hash, plan and future start. An independent provider read confirmed **non-renewing**. This was external test cleanup, not a fabricated backend subscription or entitlement write. The canonical backend dispatch remains unaccepted; its terminal reconciliation still needs implementation. The verified initial receipt and paid term were preserved.

New test purchases were then closed by expiring the single-workspace acceptance gate. Existing financial records, monitoring and read access remain available. Production containers, the staging database container and previously applied migration checksums were preserved. General staging recurring readiness and all production collections remain false.

## Outstanding acceptance

- Resolve Paystack's fixed renewal amount precision before another purchase. Do not round accepted fees or change existing consents to fit the response.
- Reconcile the cancelled, unaccepted dispatch into a durable terminal record through an approved backend path; do not mark it connected or create another subscription.
- Validate current authenticated embedded-resource contracts without weakening tenant, account, customer, authorization or exact-price binding.
- Validate genuine renewal invoices, failed renewals, grace transitions, cancellation and replay after the price issue is resolved. Local database regressions are separate evidence.
- Keep founder tariff approval, cost validation, provider eligibility and production approval outstanding.

The screenshot package contains genuine plan, consent, provider test-card, provider-success, Azums-return, verified-receipt and unaccepted-renewal screens. It excludes passwords, setup QR/keys, recovery codes, API keys, cookies and checkout URL bars. The initial return capture was replaced by a later clean capture of the same return page because Chrome briefly displayed a browser-account card-save prompt.

Reference: [Paystack subscription API](https://paystack.com/docs/api/subscription/). Hosted observations, rather than the documentation's sample shape, determined the failed acceptance result. GitHub Actions did not start because of the account's billing/spending limit; local tests and VPS deployment checks are recorded separately.
