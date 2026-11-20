# Native financial implementation evidence

- Local checks: `local-validation.json`; 154 Rust tests, 97 frontend tests and build.
- Disposable PostgreSQL: `postgres-validation.json`; 72 named checks, nine actual responses.
- All three default ignored DB suites executed separately, including observer scheduling.
- Provider financial execution: **false**. No creation, signing, broadcasting or funding.
- Screenshots ending `before-wire-fix` retain the failed hosted attempt.
- Full implementation and remaining gates: [native-financial-integration.md](../../../docs/native-financial-integration.md).

Hosted acceptance is separate and is added after the corrected release.
