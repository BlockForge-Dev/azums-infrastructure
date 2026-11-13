# V2 M17 - Payment orders and locally served checkout

Status: LOCAL CHECKOUT FIXTURE VERIFIED. REAL ADDRESS/QR, PAYER WALLET, VERIFIED PAYMENT/CREDIT, INVOICE SETTLEMENT AND HOSTED ACCEPTANCE REMAIN OPEN; FULL M17 IS NOT DONE.

This slice adds immutable single-asset quotes, merchant branding, expiring read-only checkout links, exact allocation states and signed `checkout.updated_fixture` notifications. It uses M16's retained collection facts and delivery pipeline. Governing scope: [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), requirements 53-55, [BRD](../../source/v2/02_BRD_Complete_Stablecoin_Infrastructure.pdf), BR-021 through BR-024, and the checkout rules in the [architecture](../../source/v2/04_Technical_Architecture_and_Integration.pdf). The [M16 release](../m16/README.md) is preserved.

The checkout is served by the existing Rust API on localhost. A `paid_fixture` status describes consistent finalized test observations. It is not a real verified payment, customer credit or merchant invoice settlement. Actual addresses, payment QR, payer wallets and live source/provider acceptance remain gated on M11-M16. No funds should be sent to this sandbox. Business/provider work remains deferred under the user's sequencing decision.

## Try the merchant and payer pages

Run `python tools/dev_stack.py up`, then open http://127.0.0.1:18080/ and complete the existing email/MFA flow. Open **Checkout**. Set a merchant display name and one of the accessible accent colors. These are unverified sandbox merchant details. Existing orders retain their original merchant snapshot when the profile changes.

Create a fresh M13 destination and M16 registration against an empty fixture watch. Select that collection, enter a unique merchant reference, title, exact token amount and expiry. A collection/account remains dedicated to one order for its lifetime, including after expiry. Any retained incoming history on that account prevents new-order admission, even if M16 matching has been paused. A new checkout cannot relabel older funds.

**Open sandbox checkout** opens a separate payer page at `/checkout/<public-link-token>`. It displays the merchant snapshot, exact token and network, requested amount, expiry, finalized/pending/remaining/late/excess amounts and review status. It needs no account, bearer credential, wallet connection or signature. The public API intentionally omits organization/collection/customer identifiers, merchant private reference, observation account, key material and encrypted link data. The link is an intentional read-only capability; keep real customer information out of public titles and merchant display names.

The page offers no receiving address or payment QR because M13 has not allocated or verified one. Token identifiers are labeled as token metadata, never as a receiving address. The wallet button is disabled and no wallet provider is invoked. This is a local checkout demonstration, not an internet-hosted or payable checkout certificate.

Queue authenticated public fixture observations through the existing indexer API/console, then refresh the payer page. Status updates come from retained collection facts; there is no public mark-paid endpoint. **Inspect order** shows the allocation projection, immutable state events, complete snapshot hashes and signed webhook delivery. **Rescan order** only schedules retained-source matching.

For a repeatable three-asset demonstration:

```text
python tools/check_v2_m17.py
node tools/check_v2_m17_browser.cjs
python tools/check_v2_m17_contract.py
python tools/check_v2_m17_schema.py
```

The API harness saves public fixture checkout paths in [scenario evidence](../../../evidence/v2/m17/checkout-scenarios.json). Account credentials and HMAC secrets stay under ignored `.local`. The browser harness provisions new unused collection claims on each run, records after MFA and opens an independent payer context with no authentication cookies. It exercises partial payment before completion and each eligible asset/network. Both videos and desktop/mobile screenshots are retained under [browser evidence](../../../evidence/v2/m17/browser/browser-checks.json).

## Exact quote and timing policy

Each order fixes one of `USDC_SOL`, `USDT_SOL` or `USDC_BASE`, its version, native token identifier, decimals, amount, collection/account, merchant snapshot and deadline. Decimal input is converted with the pinned asset's exact integer rules. No floats, exponent notation, rounding or implicit USDC/USDT/fiat equivalence is accepted. The complete asset metadata snapshot remains with the order so later registry changes cannot relabel historical quotes.

The timing policy is `first_retained_fixture_movement`: compare the collection movement's database insertion clock with the immutable order deadline. Migration 12 changes the default for future first-retained timestamps to `clock_timestamp()` so a transaction's earlier start time or lock wait cannot backdate a newly recorded movement. Historical timestamps remain untouched. This is a fixture matcher timestamp, not independently proven chain occurrence or payment finality. An indexer observation that matching processes only after expiry can therefore be held as late; live commercial deadline semantics remain a certification gate.

| State | Meaning |
| --- | --- |
| `awaiting_payment_fixture` | No eligible retained transfer yet |
| `pending_finality_fixture` | Correct on-time test transfer still awaits required fixture finality |
| `partially_paid_fixture` | Eligible finalized raw units are below the request |
| `paid_fixture` | Eligible finalized raw units exactly equal the request |
| `overpaid_fixture` | Eligible finalized raw units exceed the request; excess requires review |
| `expired_fixture` | Deadline passed with no eligible completed test payment |
| `late_payment_fixture` | Correct-token observations were first recorded after expiry and remain held |
| `wrong_asset_fixture` | Another observed allowlisted token does not match the quote |
| `review_fixture` | Conflicting evidence, unavailable source authority or projection failure prevents a completion claim |

Expiry remains a separate `link_expired` fact. A transfer first recorded before expiry may finalize afterward under this fixed policy. Partial funds are not erased when a link expires. Late units never enter the on-time total; wrong-token amounts are counted separately and never converted into the requested asset. The wrong-token fixture covers allowlisted Solana USDT sent to a USDC observation account. Unsupported tokens/networks and real mistaken-payment recovery are not certified by that example.

Every monetary field is an exact decimal string of raw token units. Cumulative totals can exceed an individual Base uint256 transfer without overflow or JavaScript number conversion. Exact native asset/network/version/token, registered canonical source, M16 attribution and finality must agree before a transfer enters the finalized on-time sum. Source conflicts hold the current checkout while prior signed events remain unchanged. All states retain `financial_credit_created=false`, `actual_deposit_verified=false` and `merchant_invoice_settled=false`. Refunds or invoice acknowledgment are separate future authorized workflows.

## Persistence and signed notifications

Migration 12 adds five tables: merchant settings, orders, allocation projections, immutable order events and a shared immutable fixture webhook envelope store. Existing M16 collection event IDs, exact payload bytes and digests are copied unchanged; delivery references switch to that envelope store in one migration transaction. M16 emits `deposit.finalized_fixture`; M17 emits `checkout.updated_fixture`. Neither is a real billable `deposit.verified` or `checkout.paid` event.

Order economics, collection reservation, public link identity and merchant/asset snapshots cannot be edited or deleted. Each changed allocation/state summary appends an immutable event and full allocation snapshot atomically. The signed body binds the snapshot SHA-256 and allocation count. Current allocations are a projection; earlier complete snapshots remain retained. A movement can be allocated to only one order in a tenant. Order reads/rescans and repeated notifications cannot create another allocation or financial credit.

The existing HMAC delivery protocol, durable claims, fenced completion, bounded retries, dead-letter/replay and deduplicating fixture inbox are reused. A public link is encrypted at rest and hash-indexed for lookup; authorized merchant reads and exact admission retries can recover the same link without extending its deadline. Payer responses use `no-store`, `no-referrer`, a strict same-origin CSP and a separate 120-read/minute development peer quota. Credentials are omitted from payer API fetches. Sender, receiver, database and encryption root still share one development host trust domain.

Owned lists return latest 200 orders/events/allocations. Financial classification scans up to M16's 1,000 retained movement boundary; list limits never truncate the sum. An event-detail read returns its complete immutable snapshot and digest. Cursor pagination, high-volume throughput, independent secret management and external receiver/provider behavior remain later acceptance work.

## Validation and release boundaries

The final image passes **44 Rust tests and 247 runtime/browser groups**: 22 M17 API groups, eight merchant/payer Chromium groups and 217 earlier regressions. All 68 copied runtime/manifest/migration files match the freshly recompiled Linux test image. Formatting, warnings-denied all-target Clippy, pinned workflow lint and 89-path/108-operation contract parity pass. Actual owned/public order, state-event, signed-payload and snapshot evidence passes strict schema checks. The refreshed 253-package audit uses 1,490 advisories at `af7b3ec33460b8e2de8d422e16d628518891a519` and reports no vulnerabilities/warnings or ignored advisories. Known fixture credentials and private protocol key encodings are absent from non-ignored artifacts; this is not an independent security review. Hosted CI/deployment have not been run. Required evidence includes three-asset pending/finalized success, split payments, uint256-scale cumulative excess, real elapsed short expiry, late/wrong-token review, immutable historical branding/asset metadata, 100 concurrent order retries, 100 actual duplicate signed webhook deliveries, worker disconnect/backlog recovery, signature/snapshot verification, all seven roles, key revocation, tenant/environment isolation, public privacy and database retention guards. A short development outage is not a one-hour live-provider certification.

Evidence: [API scenarios](../../../evidence/v2/m17/api-checks.json), [checkout snapshots](../../../evidence/v2/m17/checkout-scenarios.json), [signed order sample](../../../evidence/v2/m17/signed-order-sample.json), [browser checks](../../../evidence/v2/m17/browser/browser-checks.json), [cumulative contract](../../contracts/v2-m17.openapi.json) and [local release binding](../../../evidence/v2/m17/release.json).

Preserve all exact applied migration bytes. M16 binaries are incompatible with migration 12. Activation retains local/sandbox pre-activation database archives and validates their catalogs; restoration and measured recovery remain untested. Use a compatible image or a separately restored database for rollback. Never delete active volumes or edit SQLx checksums to downgrade. Database archives require the separate encryption key and applicable signer keys/journal for complete recovery.

Full M17 still requires real verified receiving-address ownership, live independent source/finality and signer/provider acceptance; an actual payer wallet/payment path with verified address/QR and independent wallet-safety/accessibility review; external merchant receivers, hosted HTTPS/DNS/SMTP and deployment acceptance; and formal financial/business release gates. Hostinger payment and Zoho/Cloudflare accounts remain user-reported, not deployed service evidence. M18 payout execution is next in engineering sequence; no live payout is enabled here.
