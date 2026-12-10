# Azums Stablecoin Fintech Infrastructure Kit

Purpose: a reusable integration path for customer-controlled wallets, deposits, payments, treasury, authorization, risk review, reconciliation and operational monitoring. It composes existing products; it does not create a fintech bank ledger, custody account or second compliance system.

## Existing workflow and ownership

| Stage | Existing owner / integration | Customer responsibility |
| --- | --- | --- |
| Wallet setup | Native enrollment and ownership/passkey modules; customer wallet screen | Complete customer-owned authorization and verify accepted signing-provider control. |
| Deposit | Receiving/polling/finality modules and collections screen | Keep customer reference, asset/network and receiving identity bound to the business account. |
| Payment | Existing policy, native transfer admission, signature and dispatch fence | Authorize the exact operation under current signer policy and finite limits; never expose private keys. |
| Treasury/gas | Existing destination, sweep proposal, sponsorship and fee reservations | Approve destinations and budgets; registration is not approval for autonomous movement. |
| Compliance | Existing screening/review holds | Obtain accepted coverage for the actual network/asset; a configured provider or released manual hold is not sanctions clearance. |
| Reconciliation | Canonical native events, records, as-of receipts and usage/invoices | Verify evidence and distinguish network settlement, customer ledger credit and business assertions. |
| Operations | Existing workflow feed, staff read projections, recovery and webhook history | Investigate original source records and preserve independent recovery/monitoring access. |

## TypeScript observation recipe

```ts
import { AzumsClient } from '@azums/sdk';
import { readFintechWorkflow } from '@azums/sdk/solutions';

const reader = new AzumsClient({
  baseUrl: authorizedStagingOrigin,
  organizationId,
  apiKey: stagingReadKeyFromPrivateConfiguration,
  environment: 'staging',
});
const { collections, payouts, treasury, evidence, outcomes, billing } =
  await readFintechWorkflow(reader);
```

Required scopes are `organization:read`, `collections:read`, `payouts:read`, `outcomes:read` and `billing:read`. Reads are response-schema/tenant/environment checked. Backend authorization remains authoritative; an HTTP 403 is not retried as another identity. A missing provider or closed capability remains an error/unavailable state, not a fabricated financial result.

This recipe observes six existing native endpoints and makes no mutation. Wallet provisioning, ownership, policy, review and financial authorization remain in the existing MFA customer workflows. Deposits do not automatically credit an integrating fintech's own customer ledger. Statements and proposed invoices do not authorize collection.

## Webhooks and recovery

Reuse `@azums/sdk/webhooks` to authenticate exact raw bytes before JSON parsing. Signature verification is not idempotency, tenant authorization or proof that a business obligation was fulfilled. In the integrating business's existing transactional storage, atomically record the verified unique event ID with the authorized business effect, commit, then acknowledge. Repeated deliveries must not repeat an effect. No new Azums database or duplicate webhook engine is proposed.

If signing or dispatch is uncertain, inspect/reconcile the original operation. If a receiver is down, the existing delivery retry/dead-letter system applies. External HTTPS delivery remains unconfigured as previously agreed; do not invent an endpoint or claim external delivery acceptance from isolated tests.

## Acceptance checklist

- [x] Typed recipe over existing native GET contracts; exact raw-unit strings remain strings.
- [x] Two-tenant concurrent reads and wrong-tenant/environment rejection tested locally.
- [x] Existing SDK transport and HMAC verifier regressions exercised.
- [x] Existing customer pages linked using their current permission scopes.
- [x] Observation recipe against actual local Rust and restricted database authority, including tenant/scope/MFA rejection.
- [ ] Full provider-connected fintech financial journey; not authorized in this strategy run.
- [ ] Accepted customer wallet, funded payments/sweeps, gas budgets, network screening, official assets and real receiver.
- [ ] Tariff/provider/currency approval, renewal lifecycle and operational/production acceptance.

Additional language SDKs, autonomous treasury and agent-driven live money are deferred. A native business-obligation extension must strengthen the existing model with an explicit reviewed schema/API delta.
