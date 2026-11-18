# Payment currency support

18 November 2026. USD remains the versioned catalog currency. No production
collection is enabled by this change, and no reference quote authorizes payment.

| Currency | Provider merchant market | Evidence for this Azums integration |
| --- | --- | --- |
| NGN | Nigeria | Six genuine Paystack **test** plans configured and verified: Launch, Growth and Scale, monthly and annual. Customer checkout and renewal remain unverified. |
| USD | Nigeria, Kenya, subject to provider enablement | Earlier genuine Nigerian test request rejected USD. It remains unavailable for checkout. |
| GHS | Ghana | Provider-supported market currency; no corresponding enabled Azums merchant integration verified. |
| ZAR | South Africa | Provider-supported market currency; no corresponding enabled Azums merchant integration verified. |
| KES | Kenya | Provider-supported market currency; no corresponding enabled Azums merchant integration verified. |
| XOF | Côte d’Ivoire | Provider-supported market currency; no corresponding enabled Azums merchant integration verified. |

Paystack's [API currency list](https://paystack.com/docs/api/#supported-currency)
and [country availability](https://support.paystack.com/en/articles/2130690)
distinguish merchant charge currencies from a customer's card currency. Eligible
international cards can be used where the merchant is enabled; the issuer
converts to the displayed charge currency. This Nigerian account does not enable
direct JPY, INR, CNY or every other Asian currency. No alternative currency is
silently substituted and no additional processor has been installed.

The currency list is backend-owned in
`crates/identity/config/payment-currencies-v1.json`. Public metadata lives at
`GET /v1/pricing/currencies`; authorized tenant metadata lives at
`GET /v1/organizations/{org}/billing/currencies`. Merchant enablement and
production approval are deliberately unverified independently of test-plan
configuration. A globally supported currency is never automatically chargeable.

## Reference conversions

`POST /v1/organizations/{org}/billing/quotes` accepts an existing catalog
version, Launch/Growth/Scale, monthly/annually and one of the six currency codes.
It requires a tenant member with billing read/write permission, a verified human
MFA session, exact Origin/CSRF at the existing HTTP boundary and an original
Idempotency-Key. A lookup uses `GET .../billing/quotes/{id}`.

Quotes retain the USD catalog amount, exact rational reference rate, converted
provider amount, source observation, tenant, deployment, original request and
ten-minute expiry. Replaying the key returns the original quote and expiry;
changing the request conflicts. Records are append-only. An expired quote
requires a new explicit request, never a silent repricing.

Conversions use checked integer arithmetic, round up to the provider minor unit
and reject overflow. Paystack uses a 100-times API representation for XOF, but
only whole francs are payable: conversion rounds up to a whole franc before
encoding. The frontend preserves string amounts and uses BigInt formatting.
USDC remains six-decimal token arithmetic independently of subscription currency.

The [open ExchangeRate-API feed](https://www.exchangerate-api.com/docs/free)
provides daily **reference** data. The server serializes refreshes, caches at
least an hour, rejects stale/invalid observations and includes attribution on
converted quotes. It never publicly serves the full rate dataset. Bank execution
and card FX can differ; the source does not supply an executable bank quote.

## Acceptance

- [x] All six documented provider currencies have explicit precision and market metadata.
- [x] Unsupported direct charge currencies are rejected.
- [x] Genuine NGN test plans verified without changing the USD tariff.
- [x] Exact conversion, XOF rounding and overflow tests.
- [x] PostgreSQL tenant, immutable quote, replay/conflict and MFA regression.
- [x] Deployed staging metadata and desktop/mobile pricing verified through a real
  browser, with no API interception; published OpenAPI matches committed bytes.
- [x] Production collections, automatic renewal and variable collections stay disabled.
- [ ] Merchant's production currency and stablecoin-business eligibility approved.
- [ ] Customer accepts a specific executable charge and fixed-renewal terms.
- [ ] Hosted checkout, independent verification, subscription/invoice events,
  cancellation, failure notifications and seven-day grace pass end-to-end.
- [ ] Founder pricing approval and provider-cost/gross-margin gates pass.

Evidence: [genuine NGN test configuration](../evidence/providers/2026-11-18/paystack-ngn-test-plans.json).
The sample reference rate is timestamped evidence, not a permanent NGN tariff.
