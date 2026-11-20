# Native financial webhooks: infrastructure acceptance

The signed delivery infrastructure is implemented and deployed to staging. External delivery remains unconfigured by founder instruction. Its absence does not block acceptance using isolated receivers. This is not full financial-provider acceptance or production certification.

## Exact release

- Release: `real_20261120T113531Z_09c8897a`.
- Rust backend source: `0b3cf3f158c65d879f945cac605dc59b345fe396`.
- Lovable TypeScript frontend source: `09c8897a2a699423b96f06d295fda4746ae26e6f`.
- Every backend build input in the frontend package matches the deployed backend package. The final presentation correction replaced only staging renderer/presentation containers.
- 45 migrations; old checksums and financial values preserved. Three worker heartbeats healthy. Zero webhook endpoints/deliveries, native wallet accounts, native deposits and native transfers. No creation guard active.
- Production remains `cfa78d1d051a2913829db3483096e748b1b47de7`; native dispatch and recurring billing remain closed.

## Acceptance checklist

- [x] HMAC-SHA256 covers original event ID, timestamp and raw bytes; independent TypeScript verification rejects altered key/body/identity/time.
- [x] Financial-event insertion and outbox enqueue share one PostgreSQL transaction; rollback and duplicate-event tests pass.
- [x] Concurrent claims and expired worker completion are fenced; crash recovery preserves the original event/body.
- [x] Eight-attempt exhaustion, including a crash on the final attempt, enters retained dead letters.
- [x] Explicit idempotent redelivery preserves the event ID/body and original history; it does not repeat financial operations.
- [x] Reserved/completed attempt history, safe HTTP status and administrative audit records are retained. Evidence cannot be deleted or identities reset.
- [x] HTTPS timeouts, DNS/address restrictions, certificate validation and redirect refusal are exercised at their applicable layers.
- [x] Isolated real TLS receiver commits a SQLite business transaction, loses its acknowledgment and accepts redelivery with exactly one effect. Internal financial fingerprints remain unchanged by delivery/replay.
- [x] Existing Lovable developer UI reads real metadata, shows actual endpoint count, preserves secret controls and provides configuration/history/replay controls.
- [x] Hosted authenticated/foreign-tenant/anonymous boundaries and exact served assets pass; desktop/mobile final screenshots are retained.
- [ ] Real external HTTPS receiver configured and end-to-end delivery accepted later.
- [ ] Full platform provider/production gates accepted separately; see the remaining platform work below.

## Evidence

- `local-validation.json`: 157 Rust tests, 97 frontend tests, strict TypeScript, Clippy/format, contract drift and credential-pattern checks. Frontend lint has zero errors and 20 existing warnings.
- `postgres-validation.json`: disposable PostgreSQL financial regression including webhook and exact original-signing activity binding; ten real Rust response bodies validate against OpenAPI.
- `staff-validation.json`, `observer-validation.json`: separate PostgreSQL suites.
- `https-validation.json`: isolated HTTPS exchange and durable receiver deduplication; `tools/check_webhook_sdk.mjs` independently validates the SDK verifier. Together with the DB suites, all four default ignored Rust tests were run explicitly.
- `backend-build-validation.json`, `backend-deployment.json`: original Rust build/deployment, backup archive listing and preservation checks. A full restore drill was not performed by this release.
- `build-validation.json`, `deployment.json`, `post-deployment-state.json`: final renderer build, backend-input equality, unchanged backend/database/production containers and current worker/gate counts.
- `hosted-read-acceptance.json`: authenticated native reads, tenant/anonymous rejection and original Lovable pages at the backend release.
- `frontend-read-acceptance.json`: final webhook summary, approved-host dialog and desktop/mobile rendering.
- `hosted-http.json`: exact final deployed assets and unchanged public production contract.
- `hosted-ci.json`: final frontend commit's GitHub jobs executed zero steps due to account billing/spending restrictions. `backend-hosted-ci.json` preserves the backend commit's separate blocked result. Hosted CI did not pass.
- Final visuals: `developers-final.png`, `developers-mobile-final.png`, `webhook-dialog-final.png`. Earlier captures remain available, including the obsolete summary card before correction.

[Protocol, permissions, limits and receiver requirements](../../../docs/native-webhook-delivery.md). [Remaining platform work and genuine acceptance gates](../../../docs/native-financial-integration.md).

No provider wallet creation, signing, broadcasting, funding or real-money operation was performed by this acceptance run. Original-signing reconciliation retains and queries a known exact activity; genuine customer/provider read acceptance remains pending. Receiver-side persistent deduplication remains necessary for real business effects.
