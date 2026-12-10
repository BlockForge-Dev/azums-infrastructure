# CCTP and Paystack acceptance

Source `56d13ddd2f251780…`; checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; [artifact identities and commands](release-manifest.json). Operation `RSG02-CCTP-BILLING-REVIEW`. Environment: local implementation review and public official documentation; no provider-account access, token burn/mint, checkout initialization or subscription mutation. CCTP and Paystack test lifecycle verdicts NOT TESTED. Zero fees, credits or real funds consumed.

## CCTP

Existing native modules prepare/verify source approvals, burns, original messages, attestation, destination mints, finality, fees, receipts and uncertain recovery. Both network directions must be accepted individually; no local transport result certifies a real route.

Circle's current documentation lists Base and Solana, their testnet support and domains 6 and 5. Its Solana reference lists Devnet `MessageTransmitterV2` and `TokenMessengerMinterV2`; the EVM reference lists testnet deployments. These are reference inputs, not proof of code deployed at the observed height or a successful Azums route. [Supported domains](https://developers.circle.com/cctp/concepts/supported-chains-and-domains), [Solana programs](https://developers.circle.com/cctp/references/solana-programs), [EVM contracts](https://developers.circle.com/cctp/references/contract-addresses).

Before execution pin exact chain identities, USDC mint/contract and decimals, CCTP version/programs, message domains, destination account semantics, bytecode/program data and allowed fees. Approve exact customer payloads, source/destination and gas/rent/protocol budgets. Retain source burn inclusion/finality, authentic attestation, destination mint and reconciliation under one workflow ID. Delayed attestation/uncertain mint must reconcile original effects; no second burn to hide an uncertain result. No mainnet execution is authorized.

## Paystack

Rust remains authoritative for proposed versioned USD tariffs, explicit settlement quotes, consent, unique reference, invoice/grant journals, verified amount/currency/integration/status, renewal, grace and cancellation. A browser redirect is not payment evidence. Variable usage collection requires separate consent; cancellation preserves the paid term; failed charges follow existing seven-day grace rules.

Reconcile original historical test references before starting another checkout. Fresh acceptance must exercise server initialization → real Paystack TEST checkout → independent server verification/authenticated webhook → invoice reconciliation → one entitlement grant; then replay, lost redirect, mismatch, reversal, renewal failure and cancellation. Use only published test instruments, no real payment method. Do not declare all currencies supported: catalog USD and account-approved collection currency are separate; no silent USD/NGN conversion.

Paystack documents that adding a plan can override the initialization amount; plan/account/currency and verification therefore need exact checks. Recurring authorization must be explicit. [Subscriptions](https://paystack.com/docs/payments/subscriptions/). Test dashboard state does not by itself protect live payment links; the server credential mode and routes must remain test-only. [Test/live modes](https://support.paystack.com/en/articles/2129922).

Paystack's international eligibility guidance identifies cryptocurrency and financial-service categories as restricted. Azums's specific eligibility must be confirmed in writing; test success is not permission for production collections. [International eligibility](https://support.paystack.com/en/articles/2127682).

Failed scenarios/limits: no current genuine cross-chain or full test billing lifecycle; currencies/eligibility/tariffs/margins and recurring acceptance remain open. Commands are retained in source and the manifest; no network operator invoked. Prerequisites: original-reference reconciliation, approved test scope, accepted signing/provider paths and separately approved live commercial terms.
