# Native webhook infrastructure and original-signing recovery

The scope is isolated infrastructure acceptance and staging integration, not full financial provider acceptance or production certification.

- `local-validation.json`: 157 Rust tests; 97 frontend tests; type checking, Clippy, lint, contract drift and credential-pattern checks.
- `postgres-validation.json`: durable outbox, rollback, concurrent claims, fencing, retry exhaustion, explicit replay, immutable evidence and actual Rust response schemas.
- `https-validation.json`: actual Rust TLS exchange to an isolated receiver, lost acknowledgment after SQLite commit, exactly one receiver effect, invalid signature rejection and redirect refusal.
- `staff-validation.json`, `observer-validation.json`: separate ignored PostgreSQL suites. Together with commercial and HTTPS checks, all four default ignored tests ran explicitly.
- [Protocol, limits and acceptance boundary](../../../docs/native-webhook-delivery.md).
- [Remaining platform gates](../../../docs/native-financial-integration.md).

External endpoints remain unconfigured. No provider wallet creation, signing, broadcasting, funding or real-money action was performed by these tests. The original closed wallet guard is not reopened.

Hosted release evidence is recorded after staging activation. Hosted CI remains a separate check.
