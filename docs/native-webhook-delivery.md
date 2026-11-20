# Native financial webhook delivery

This extends the existing Rust API, PostgreSQL records, observer worker and Lovable TypeScript developer page. It does not add another financial backend. External delivery is deliberately **unconfigured** until an actual staging receiver is available. Its absence does not block infrastructure acceptance with isolated receivers.

## Contract and permissions

Organization paths start with `/v1/organizations/{org}/native/`:

| Path | Method | Access |
| --- | --- | --- |
| `webhooks` | GET | Existing tenant authorization and `webhooks:read` |
| `webhooks` | POST | Verified human MFA and `webhooks:write`; approved HTTPS destination |
| `webhooks/{endpoint}/disable` | POST | Verified human MFA and `webhooks:write` |
| `webhooks/{delivery}/replay` | POST | Verified human MFA and `webhooks:write`; original Idempotency-Key |

All require `organization:read`; mutations also check read access. Scoped API keys cannot borrow a human session for mutations. The same session, tenant isolation and environment checks apply as other native financial APIs. The actual generated contract is version 1.11.0 in `docs/contracts/real-service.openapi.json`.

Registration returns a random signing secret once. It is encrypted at rest with an endpoint/organization-bound context; list/history endpoints never return it. Store it in the receiver's private server configuration. It must never become a frontend environment variable. Metadata lists at most 50 endpoint records and 100 delivery runs; each tenant can register at most five endpoints in this version. Disable is permanent through this interface; secret rotation/replacement is not implemented.

## Event identity and financial meaning

The PostgreSQL transaction that inserts an immutable native financial event also enqueues a frozen JSON payload for each active endpoint. A rolled-back event cannot enqueue a committed delivery. There is no asynchronous gap between financial evidence and outbox creation. Registration applies to future events only; historic backfill is not automatic.

The payload contains `id`, `type`, `organization_id`, `environment`, `recorded_at` and `data`. Its bytes and SHA-256 are retained. All deliveries/replays of that event preserve its event ID and exact bytes. Amounts remain raw integer strings with explicit asset/decimals where supplied; receivers must not cast them to JavaScript Number. A provider observation does not independently assert business ledger credit, merchant fulfillment or signed finality certification.

Delivery is **at least once**, including when the receiver commits and its response is lost. Webhook delivery cannot sign, broadcast, repeat a transfer, create a receipt, grant a subscription or credit a financial ledger. Customer business effects require receiver-side durable deduplication.

## HMAC verification

Headers are `webhook-id`, `webhook-timestamp` and `webhook-signature`. The signature is `v1,` followed by base64 HMAC-SHA256. Decode the base64 portion after `whsec_` in the secret as the HMAC key. The authenticated message is the UTF-8 event ID, a dot, the canonical integer timestamp, a dot, followed by the **original request body bytes**. Each attempt has a fresh timestamp; its event ID/body are unchanged.

The TypeScript SDK exports `@azums/sdk/webhooks`. `verifyWebhook` uses WebCrypto verification and a five-minute tolerance; it rejects changed raw bytes, timestamps, identity and key. Do not parse/re-serialize JSON before verification. Check the signed body ID equals the header ID and expected organization/environment after verification. Verification alone is not deduplication.

The receiver should verify first, then in its own database transaction insert a unique event ID and apply its associated business effect only if the insert succeeds. Commit before acknowledging with 2xx. A duplicate already committed event should return 2xx without repeating the effect. If the original transaction fails, roll back both the event insert and effect so a retry can recover. Keep the dedupe record for the replay horizon; use organization/environment in the uniqueness boundary if one receiver serves multiple deployments. Do not use an in-memory Set as the financial dedupe store.

## Dispatch, retries and recovery

Workers claim one due delivery with PostgreSQL row locking and `SKIP LOCKED`. A lease and incremented attempt ordinal plus an append-only `started` record commit before the HTTP effect. A crashed/expired lease can be reclaimed; its old owner cannot finalize a newer attempt. Each run has at most eight claims. Backoff after attempts 1–7 is 10, 20, 40, 80, 160, 320 and 640 seconds, plus worker scheduling delay. This is a bounded worker, not a measured throughput/detection-lag guarantee.

2xx acknowledges delivery. Network/DNS/TLS/timeout failures, 408/425/429 and 5xx retry. Redirects, 410 and other 4xx enter the dead letter state immediately. Eight unsuccessful claims, including a final worker crash, enter `needs_review`. Lost acknowledgments are not reported as successful delivery. A missing completed attempt record means the outcome is uncertain, not proof that no request happened.

Dead letters and acknowledged deliveries cannot reopen. An explicitly requested replay creates a new delivery run, retains the old evidence and uses the same original event/body. It has its own bounded attempts and audit record; at most five replay runs are admitted per endpoint/event. Repeating the original Idempotency-Key returns the same replay, even after an uncertain response. Receiver deduplication is still required. Disabling an endpoint closes pending runs; an HTTP request already in flight cannot be recalled.

History exposes reserved/completed attempt phases, safe result categories, HTTP status where observed and timestamps. It does not store response bodies, signed credentials or query-string secrets. The existing restricted staff financial views remain read only; no staff financial execution authority is added.

## Destination and network restrictions

`AZUMS_WEBHOOK_HOSTS` is an exact operator allowlist, empty by default and left unset on staging. Registration and every dispatch validate HTTPS port 443, no userinfo/query/fragment/IP literal, and an exact approved host. DNS is bounded, all answers must be public, and the validated answers are pinned for the request. Private, loopback, link-local, documentation, carrier NAT and transition ranges are denied. TLS hostname/certificate verification remains enabled. Redirects, proxy environment inheritance and HTTP-library automatic retries are disabled. DNS is bounded to three seconds, HTTP to eight and the whole delivery to twelve.

## Acceptance evidence and remaining external gate

Run the following against disposable/local resources:

1. `cargo test --workspace --locked --offline` and Clippy/format checks.
2. `python tools/check_commercial_payments.py`: disposable PostgreSQL, all migrations, transaction rollback, duplicate event enqueue, concurrent claims, lease fencing, replay identity, retained evidence, eight-attempt exhaustion and exact API schemas.
3. Build `sdk/typescript`, then `node tools/check_webhook_sdk.mjs`: independent signature implementation, altered body/key/event/time and exact large amount bytes.
4. `node tools/check_native_webhook_https.cjs`: isolated HTTPS receiver using the real Rust HTTP exchange, certificate verification, acknowledgment lost **after a SQLite transaction commits**, duplicate delivery with exactly one receiver effect, invalid signature rejection and redirect refusal. Loopback is permitted only in this test client, never by the deployed sender.
5. Frontend tests/typecheck/build and hosted authenticated/foreign-tenant/anonymous checks after staging deployment.

The infrastructure acceptance scope ends at these isolated checks and deployed empty configuration. Later configure the real HTTPS receiver, privately provision its signing secret, register it and demonstrate signed delivery, outage recovery, replay and deduplication end to end. Until then external acceptance remains pending, with zero external endpoints and no invented successful deliveries. Production and real-money execution remain disabled.
