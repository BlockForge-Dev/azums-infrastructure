# V2 M08 local fixture protocol — v1

Implemented development protocol; formal M05 freeze and real-provider contracts are separate. Default local origin `http://127.0.0.1:18081`; sandbox `http://127.0.0.1:18091`. No fixture endpoint accepts a real wallet address, arbitrary signing payload or customer private key.

`GET /health/ready` is public and checks fixture database access. Other routes require `Authorization: Bearer <lab-token-from-that-environment>`. The lab token is generated in an ignored file; never paste it into chat or commit it. Diagnostic operator credentials and tenant API keys are not lab credentials. Responses include server-owned `X-Request-ID`, no-store and nosniff headers. Rejections generate bounded telemetry without raw bodies/headers. The request-body limit is 4096 bytes.

## Strict intent

```json
{
  "intent_id": "00000000-0000-4000-8000-000000000001",
  "environment": "local",
  "network": "solana",
  "asset": "USDT",
  "sender": "fixture_wallet_alice",
  "recipient": "fixture_wallet_treasury",
  "amount_base_units": "1000000",
  "behavior": "success"
}
```

Unknown fields are rejected. Environment must match the service. Network/asset pairs: solana USDC/USDT or base USDC. Intent IDs must be non-nil UUIDs. Wallet IDs require `fixture_wallet_` plus 1–40 ASCII letters/digits/underscores and sender must differ from recipient. Amount is a canonical positive decimal string in u64 range, with no leading zero, floating point, exponent or sign. Behavior is `success`, `provider_timeout`, `chain_failed` or `reorg`.

## Routes

| Method / path | Request | Response |
| --- | --- | --- |
| POST `/v1/fixture/authorize` | Strict intent above | 200: `intent_digest`, `fixture_proof`, `evidence_mode: simulated`, `real_signature: false` |
| POST `/v1/fixture/broadcast` | Object with `intent` and `fixture_proof` only | 202: `fixture_tx_id`, `replayed`, `evidence_mode: simulated`, `mainnet_enabled: false` |
| GET `/v1/fixture/events?after=0` | Optional nonnegative i64 cursor; unknown query keys rejected | 200: `environment`, `evidence_mode: simulated`, `events` ordered by increasing sequence; maximum 100 |

Each event has `sequence`, `fixture_tx_id`, the strict `intent` and `phase`. A proof is a fixture-only HMAC over the digest of the typed struct's JSON serialization, with a fixture-domain prefix. This is not a general canonical JSON signing scheme or a chain-compatible signature. Every immutable intent field is included. The lab credential defines the trusted fixture domain, so possession of it is not independent signer certification.

Broadcast is durable and idempotent per environment + intent UUID. A replay must match the original digest. A newly authorized different intent under an existing ID returns 409; it does not replace the first record. Invalid fixture proof returns 403. Invalid/unsupported values return 422, malformed or unknown-field JSON/cursor returns 400, missing/wrong credential returns 401, and persistence failures return bounded 503 messages. No response claims a real payment or production capability.

## Synthetic phases

| Behavior | Event sequence |
| --- | --- |
| success | observed → confirmed → finalized |
| provider_timeout | observed → unknown |
| chain_failed | observed → failed |
| reorg | observed → confirmed → invalidated |

These deterministic phases are a test corpus. They do not reproduce actual Solana/Base consensus, fees, finality or asset movements. The indexer validates the complete source page before committing observations and cursor together. Source URL, environment, schema, order, size and event digest are checked. Unknown does not become failed/finalized through retry; replay returns the same fixture identity and history.
