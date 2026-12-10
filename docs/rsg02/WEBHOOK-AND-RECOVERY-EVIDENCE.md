# Webhook and recovery evidence

External HTTPS delivery verdict NOT TESTED. Source `56d13ddd2f251780…`; checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; artifacts/commands [release manifest](release-manifest.json). Operation `RSG02-WEBHOOK-RECOVERY-REVIEW`; environment local source and sealed simulation evidence. External delivery IDs/URLs: unconfigured. Zero external requests, credits, financial effects or VPS changes.

Existing Rust delivery is in `crates/identity/src/native_financial/webhooks/`, signing/transport in `crates/providers/src/webhook.rs`, TypeScript verification in `sdk/typescript/src/webhooks.ts`. The RSG-01 packet retains local TLS receiver, signature, replay/duplicate, timeout/retry, dead-letter, rotation/lost-ack and financial uniqueness evidence. That proves the executed isolated system, not public DNS/certificates, provider ingress or actual external delivery.

## Restricted receiver deployment and acceptance

Prepare a dedicated staging receiver behind real TLS on an approved hostname. Use a distinct process/network, durable deduplication storage and a receiver-only verification key. It must have no wallet/provider credentials, financial mutation route or admin authority. Accept bounded payloads, authenticate the exact original bytes with the actual SDK verifier and persist identity before acknowledgment. Redact bodies/PII; expose history only to authorized operators. Bad signature, stale timestamp, replay, changed payload under an existing event ID and unrecognized rotation key must fail safely.

Test one actual HTTPS delivery from the candidate outbox, then controlled 5xx, timeout, duplicate, lost acknowledgment, restart, rotation and exhausted retries. Compare event identity/payload digest and delivery-attempt history with receiver state and unchanged canonical financial records. A lost acknowledgment may generate another delivery; it must not generate another financial effect. Record retries/backoff, worker lease/fencing, delivery latency, eventual drain and dead-letter remediation.

If sender and receiver share one VPS, the HTTPS round trip proves deployed transport but does not prove independent regional/fault-domain availability. Record this limitation. Receiver deployment, DNS/certificates, key distribution and new public ingress require separate approval. No real external endpoint has been assumed available.

## Recovery requirements

After a dispatch fence, uncertain signing/broadcast retains the original activity/signature. Reconcile against authoritative provider and final chain evidence before any retry. Failed finalized execution is distinct from failed transport. Restarting workers, restoring backups or replaying webhooks cannot erase reservations, invent completion or issue a second payment. Preserve accepted operation identity through crash, timeout, account restriction and explicit review.

Local reproducibility command: `node tools/check_native_webhook_https.cjs` (isolated TLS transport, not an external provider). Genuine hosted recovery commands remain unexecuted pending deployment and operation-specific authority. Failed scenarios/limits: no external receiver, real TLS round trip, real provider timeout recovery or hosted restore this run. Prerequisites: approved host/access/receiver configuration, test recipient, secret rotation plan and bounded failure schedule.
