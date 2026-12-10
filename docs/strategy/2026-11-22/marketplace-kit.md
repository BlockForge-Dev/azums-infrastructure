# Azums Marketplace Payments Kit

Purpose: integrate buyer/customer wallets, stablecoin checkout, attributed collections, customer-authorized seller payouts, evidence and safe recovery through the existing Azums platform. This is an integration recipe, not escrow, a marketplace ledger, automatic split settlement or a new processor.

## Existing workflow

1. An authorized customer enrolls a wallet through the existing customer UI and proves control. Do not reuse the operator-controlled historical workspace or substitute an API key for the customer's passkey.
2. Create an attributed receiving account and payment order through existing native collection/order forms. Bind the business order reference to the original Azums order, tenant, environment, asset/token identity and amount. Backend-issued receiving instructions, genuine QR, backend expiry and monitored finality remain authoritative.
3. Observe orders and receiving records. Partial, late, excess, wrong-asset and uncertain evidence require the backend's existing review/recovery behavior. A payer redirect or webhook delivery does not prove settlement or fulfillment.
4. Prepare seller payouts in batches of at most 20. Every item retains its original financial identity; customer approval, signer policy, budget and current restrictions still apply. Splitting a 400-seller run is a business scheduling concern, not permission to bypass admission or batch limits.
5. Retain transfer/deposit/order IDs and independently verify signed outcome receipts with a separately trusted issuer key. Record fulfillment in the merchant's existing business system; an attributed business assertion is not independent proof.
6. Reconcile original unknown operations. Never issue a fresh payout just because a timeout, browser reload or duplicate webhook occurred. Existing monitoring, recovery and records access continue through commercial restrictions.

## Existing APIs and permissions

Native collections/orders/payouts/records are under `/v1/organizations/{org}/native/*`. Reads require `organization:read` plus the respective `collections:read`, `orders:read`, `payouts:read` or `outcomes:read`. Native writes require the existing human MFA checks and relevant write/approve scopes. No programmatic native write capability is added by this kit.

The isolated SDK's `nativeRead` supports seven existing GET operations; `readMarketplaceWorkflow` composes four. Wallet creation/ownership and payout approval remain in the existing customer workspace. The initial SDK recipe does not cover general seller ledger allocations or automated refunds.

## TypeScript integration

Server-side sandbox order example, using the **existing historical sandbox contract** and a collection already created by that sandbox:

```ts
import { AzumsClient } from '@azums/sdk';
import { createMarketplaceSandboxOrder } from '@azums/sdk/solutions';

const client = new AzumsClient({
  baseUrl: localSandboxOrigin,
  organizationId,
  apiKey: sandboxKeyFromPrivateConfiguration,
});
const result = await createMarketplaceSandboxOrder(client, {
  idempotencyKey: originalOrderRequestKey,
  body: {
    collection_id: existingSandboxCollectionId,
    merchant_reference: businessOrderReference,
    title: 'Marketplace order',
    amount: '1.000001',
    expires_in_seconds: 3600,
  },
});
// Retain result.order.id. Fixture status is not real settlement.
```

Native observation example, available only when the existing staging backend and scoped key are independently configured/authorized:

```ts
import { readMarketplaceWorkflow } from '@azums/sdk/solutions';
const reader = new AzumsClient({
  baseUrl: authorizedStagingOrigin,
  organizationId,
  apiKey: stagingReadKeyFromPrivateConfiguration,
  environment: 'staging',
});
const snapshot = await readMarketplaceWorkflow(reader);
// Use source IDs/statuses as returned; do not infer paid or fulfilled from HTTP 200.
```

The default sandbox client accepts `azums_test_...`; the explicit staging reader accepts `azums_staging_...` and only its narrow native GET surface. There is no production mode. No automatic retry, customer secret collection or native signing operation is provided.

## Local acceptance checklist

- [x] Actual recipe code compiles against existing SDK operations and generated native schemas.
- [x] Isolated HTTP receiver checks exact amount, merchant reference and original request key for sandbox order creation.
- [x] Native observation recipe uses existing GET routes only and rejects wrong tenant/environment/schema.
- [x] Unauthorized guide links and false payout-settlement projections have adversarial tests.
- [x] Native observation recipe against actual local Rust and restricted database authority.
- [ ] Legacy sandbox order creation against a newly provisioned Rust sandbox in this strategy run; its transport example uses an explicitly isolated contract receiver.
- [ ] Genuine customer wallet, payer deposits, funded seller execution and recovery acceptance under RSG-02.
- [ ] Production commercial/regulatory/provider/operations approval.

Unsupported current claims: escrow, custody of marketplace funds, automatic merchant ledger credit, automatic fulfillment, production readiness, universal signer portability, or a single batch of 400 sellers.
