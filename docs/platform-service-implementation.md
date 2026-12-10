# Platform services and financial reliability

Current native receiving, checkout, payout, batch, treasury, signing-activity evidence and signed webhook work is documented in [native-financial-integration.md](native-financial-integration.md). The signed delivery infrastructure now has isolated PostgreSQL/HTTPS acceptance; external receiver acceptance remains pending as described in [native-webhook-delivery.md](native-webhook-delivery.md). The catalogue-only implementation and hosted evidence below describe the earlier accepted release; they do not supersede that current implementation/acceptance distinction.

The [wallet scalability milestone](rsg02/WALLET-SCALE.md) documents multi-wallet issuance for businesses, embedded customer wallets, bulk API admission, and automatic balance observations. It is one milestone within this service catalogue.
The founder supplied [“AZUMS — How the Entire Platform Works, Service by Service”](source/platform-services-workflows-2026-11-20.md) on 20 November 2026 (original SHA-256 `a41b21c3711c8033b4c807bddbfe32c20e09b1a61af1db809224afac801348d0`). It is the target service model. Its descriptions of intended workflows are not certificates of current provider or production acceptance. This implementation keeps the existing Rust/Axum backend, PostgreSQL records, customer signing boundaries and Lovable React/TypeScript interface.

## Implemented in this change

- Twelve separately described products, each with its own route, permission, connection state, reliability boundary and customer responsibility. Modular products share identity, tenancy, infrastructure and evidence; they are not twelve new backends. Existing shared permission scopes remain shared where Rust already defines them.
- Separate Checkout, Gas, Treasury, Outcomes and Recovery connection statuses. These pages previously borrowed Collections, Payouts or Compliance status.
- A customer Overview activity table over genuine wallet-enrollment and commercial subscription records. It uses source identifiers and original statuses, with exact server-provided amounts, bounded pagination, refresh, loading, errors and links back to the source product. A subscription payment is never presented as stablecoin settlement or customer-ledger credit.
- A collapsible service guide within existing Lovable components. No replacement design, authentication provider, database, signing engine or financial state machine.
- A reliability read API: authorized operation counts and ten explicitly unmeasured metrics. No invented uptime, success percentage, latency, zero-duplicate claim or production SLA.
- An isolated financial reliability demonstrator using the frozen M30 engineering image. It is deliberately separate from the genuine-record staging UI and from current-source API tests.

No provider capability is enabled by this catalogue. There is no new provision/sign/broadcast/retry/refund/fulfillment endpoint, and no financial database migration.

### Verified staging release

Implementation commit `f0da82f4e400a3a95c61eced3df23cda8cdf95c8` is deployed at `https://staging.getazums.com/app`. The task-owned QA account passed authenticated catalogue/activity/reliability reads, wrong-tenant/cursor/method/anonymous rejection, exact served OpenAPI bytes and browser rendering with the Lovable layout and Geist font. Screenshots and redacted evidence are in [`evidence/platform-services/2026-11-20`](../evidence/platform-services/2026-11-20/README.md).

Current-source validation passed 151 Rust tests, 89 frontend tests, TypeScript/build, Clippy, contract generation and 61 isolated database checks. The separate frozen-model demonstration passed 11 checks. GitHub CI executed zero steps because account billing/spending restrictions prevented its runners from starting; local checks and hosted read acceptance do not replace that missing CI evidence.

Staging retains 41 migration checksums and unchanged original financial records across 19 tables, verified against a pre-update backup restored into a temporary container with no network. This narrow restore comparison is not a disaster-recovery drill. The original creation guard remains closed, with two historical enrollment records and zero native wallet accounts. Production was not updated. Native financial execution and the outstanding integrations below remain unfinished.

## Product boundaries and remaining native acceptance

“Local model” means existing isolated fixture APIs and tests. It never means a genuine provider connection or spendable balance. Native route names below are existing contracts; endpoints in the last column are missing acceptance work, not newly invented privileged APIs.

| Product and customer route | Existing local model / real read scope | Genuine implementation boundary and outstanding acceptance |
| --- | --- | --- |
| Wallets `/app/wallets` | `wallets.rs`, `native_wallets.rs`; `wallets:read` | `/wallet-enrollments`, `/native-wallets` under the organization. Customer passkey, exact one-off creation and provider reconciliation remain required. A catalogue response grants no creation permission. |
| Collections `/app/collections` | `collections.rs`, destination and indexer modules; `collections:read` | Native destination registration, token-account binding, independently finalized deposit attribution, replay/backfill and notifications need genuine workflow acceptance. |
| Checkout `/app/checkout` | `checkout.rs`; `orders:read` | Native backend-issued destination/QR/expiry, partial/late/wrong-token/overpayment handling and public payer status need genuine acceptance. Never publish local sample addresses. |
| Payouts `/app/payouts` | `payouts.rs`, `batches.rs`, `financial.rs`; `payouts:read` | Native customer-authorized durable dispatch, independent finality and per-recipient batch outcomes remain disconnected. The USDC encoder/receipt library alone is not an executable HTTP payment service. |
| Gas `/app/gas` | Solana/Base sponsorship modules; `payouts:read` | Certified fee payer/paymaster, concurrent native-unit budgets and separately authorized fee terms remain outstanding. Sponsorship cannot grant asset authority. |
| Treasury `/app/treasury` | `treasury.rs`; `payouts:read` | Customer-proved treasury destination, native sweep authorization and original-intent reconciliation need genuine acceptance. Deposit success and sweep success remain distinct. |
| Cross-chain `/app/cross-chain` | `crosschain.rs`; `payouts:read` | Native USDC/CCTP source burn, attestation and destination mint need independent route certification. No USDT bridging or reburn on timeout. |
| Compliance `/app/compliance` | `risk.rs`; `payouts:read` | Supported-network external intelligence, policy enforcement, review and unavailable-provider behavior need acceptance. Mainnet intelligence is not testnet/Base clearance. |
| Verified Outcomes `/app/outcomes` | `outcomes.rs`, `evidence.rs`; `outcomes:read` | Connect accepted native facts to obligations and separately attributed business assertions. Finality is not full payment, customer credit or fulfillment. |
| Recovery `/app/recovery` | `recovery.rs`; `outcomes:read` | Native original-identity lookup and evidence-driven resolution need acceptance. Unknown effects retain reservations and cannot be blindly retried. |
| Developer platform `/app/developers` | Keys, tenant scopes, API contracts and local webhook pipeline; `organization:read` | Real financial webhook production/delivery/replay depends on accepted financial workflows. The business must deduplicate its own downstream effects. |
| Infrastructure billing `/app/billing` | Commercial catalogues, quotes, Paystack verification, receipts, access, recurring lifecycle; `billing:read` | Existing records are readable. Purchases/renewal remain governed by existing acceptance and approval gates; catalogue publication does not open them. Customer payment principal remains separate from SaaS fees. |

## Authenticated read contracts

OpenAPI: [`contracts/real-service.openapi.json`](contracts/real-service.openapi.json), additive version 1.9.0. Generated frontend contracts: `apps/web/src/api/provider-generated.ts`. Decoder/client: `apps/web/src/api/workflows.ts`.

All routes are GET-only under `/v1/organizations/{org}`:

| Suffix | Meaning |
| --- | --- |
| `/services` | Twelve product descriptions and per-product read permission checks, with current integration status. |
| `/workflows` | First page of up to 50 authorized source records. |
| `/workflows/page/{cursor}` | Keyset continuation bound to the organization, environment and original source-time boundary. |
| `/workflows/{kind}/{id}` | One original record, subject to the same actor and scope filters. |
| `/reliability` | Visible-record counts and explicit measurement gaps. |

Supported record kinds are wallet enrollment, subscription payment, renewal setup and subscription invoice. Other financial product records are not fabricated or borrowed from fixture tables. Empty means no authorized records from these sources, not that every financial workflow has been reconciled.

Authentication uses the existing environment-specific session/MFA and organization membership, or an existing scoped API key. Every route requires `organization:read`. Billing records additionally require `billing:read`; wallet drafts require `wallets:read` and the original human creator. An API key cannot borrow an accompanying human cookie to enumerate wallet drafts. Reads do not require a new paid plan and do not grant execution authority. All reads use bounded per-organization quotas.

The cursor is canonical Base64URL JSON, size-limited and decoded strictly. It carries a time/key boundary, not credentials or authorization. Re-authorization happens on every page. Records are current states, **not an immutable historical snapshot**; invoices use their original subscription registration time because the existing schema has no immutable invoice-creation timestamp. Actor, environment, organization and permission changes partition frontend caches and reset pagination.

The projection never contains passkey challenges, attestations, private keys, provider credentials, raw exception text, payment authorization secrets or recovery codes. Same-origin requests use existing secure HttpOnly sessions, no-store caching and redirect rejection. Error bodies are not echoed into the UI.

## Amounts, facts and uncertainty

Raw amounts remain canonical integer strings. Commercial payments explicitly use provider minor units with two decimals. Stablecoin amounts retain their own asset identity and six-decimal token precision in the existing asset-aware library; this activity table does not convert stablecoin amounts to fiat or invent a portfolio valuation. Tests include `9007199254740993` minor units and malformed/exponential/overflow inputs.

Paid commercial records require a matching tenant, amount, currency and immutable receipt to appear verified. A connected renewal setup means the setup was recorded, not that a subscription charge succeeded. A wallet enrollment requires retained provider identifiers and both genuine account bindings before it is shown as verified; this historical provisioning status does not prove current spendability. Failed, reversed, expired, cancelled and unknown states stay distinct. Unknown source states default to review.

The integrating business owns its authoritative end-customer ledger. Azums reports infrastructure facts and separately attributed assertions; it does not automatically credit a customer account or fulfill an invoice merely because a transfer is finalized.

## Financial Reliability Demonstration

Run `python tools/platform_reliability_demo.py` with Docker available and the exact previously accepted `azums-local:v2-m30` image. The script refuses a different image ID, creates a unique local Compose project, loopback ports, fresh database and private fixture-only credentials, and retains volumes after stopping its containers. No staging/production URL or provider credential is accepted. Do not point this script at hosted services.

The primary fictional business provisions 100 uniquely mapped fixture wallets (50 Solana, 50 Base). Selected existing wallets then receive partial USDC/Solana, USDT/Solana and USDC/Base orders, which complete only after both modeled finalized deposits. It joins a customer-authorized sponsored payout to an independently verified protocol receipt, authorizes a manual treasury sweep, and verifies exact infrastructure invoice arithmetic and balanced postings. The demonstration does not pretend that all 100 wallets execute every financial scenario.

Four separate adversarial scenarios exercise payout acknowledgement loss and original-identity recovery, interrupted RPC, rejected signer and duplicated webhook acknowledgement. Separate synthetic accounts prevent collisions between harnesses. Reports carry the frozen runtime commit and image, current harness commit/dirty flag, original record IDs, actual assertions and native/pilot false flags. This tests existing financial models; current-source read API tests and frontend builds are separate evidence. A zero-total local invoice is valid arithmetic evidence, not a positive collection or approved tariff.

Raw reports, logs and QA credentials stay under ignored `.local/platform-reliability/{run}`. Only reviewed redacted reports may enter `evidence/platform-services/2026-11-20`. Preserve failed/incomplete runs; do not rewrite them as passes. No test rate or script timing is a customer SLA.

## Acceptance levels and next implementation order

For **each** product, retain four separate gates:

- [ ] Functional: exact authenticated inputs, tenant/environment scope, genuine persisted output and inspectable source IDs.
- [ ] Adversarial: wrong tenant/token/amount/destination/signature, concurrency, replay, expiry and unauthorized role all fail safely.
- [ ] Failure/recovery: lost acknowledgement, outage, restart and delayed evidence preserve the original intent and never duplicate its economic effect.
- [ ] Production pilot: approved provider/network/currency route, real independent final-state evidence, operational monitoring and customer acceptance.

The catalogue and local demonstration do not check off production-pilot gates. Continue native work in dependency order: customer-owned wallet proof; receiving/observations; public checkout; signed payouts/batches; gas/treasury; separately certified CCTP; supported-network compliance, outcomes and recovery; reliable webhooks; accepted billing lifecycle. Reuse the existing Rust admission, financial guards and durable records, rather than adding a parallel backend.

The reliability scorecard requires independent measurements for API availability, attribution/reconciliation accuracy, detection lag, duplicate economic actions, payout outcome accuracy, webhook delivery, recovery resolution, signing-policy violations and billing correctness. Until those measurements exist, their values remain `null` with `not_measured`; production SLA proof remains false.

The earlier closed one-off Turnkey attempt remains consumed. This change does not re-arm it, extend its expiry, create a reusable permission, sign a transfer or move funds. Privileged native creation still needs a separately reviewed exact method and the customer's own device approval. Production financial activation and tariff/provider approvals remain separate gates.
