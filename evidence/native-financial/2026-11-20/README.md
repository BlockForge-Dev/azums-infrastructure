# Native financial implementation evidence

- Local checks: `local-validation.json`; 154 Rust tests, 96 frontend tests and a complete build.
- Disposable PostgreSQL: `postgres-validation.json`; 72 named checks and nine actual Rust responses validated against OpenAPI.
- Staff authorization: executed separately; customer credentials cannot become staff access.
- Provider financial execution: **false**. No creation, signing, broadcasting or funding.
- Full implementation/remaining gates: [native-financial-integration.md](../../../docs/native-financial-integration.md).

Hosted evidence is added after activation and kept distinct from these local results.
