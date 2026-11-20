# Native financial implementation evidence

- Local checks: `local-validation.json`; 154 Rust tests, 97 frontend tests and build.
- Disposable PostgreSQL: `postgres-validation.json`; 72 named checks, nine actual responses.
- All three default ignored DB suites executed separately, including observer scheduling.
- Provider financial execution: **false**. No creation, signing, broadcasting or funding.
- Screenshots ending `before-wire-fix` retain the failed hosted attempt.
- Full implementation and remaining gates: [native-financial-integration.md](../../../docs/native-financial-integration.md).

Hosted release: `real_20261120T103930Z_090646a0`; backend/frontend source `090646a05bc95bed132d4e9969d503182fd0badf`.

- Hosted reads/rendering: `hosted-read-acceptance.json`.
- Backup, 43 migrations and unchanged financial records: `deployment.json`.
- Public production preservation: `production-read.json`.
- Observer and staff: `observer-validation.json`, `staff-validation.json`.
- CI: `hosted-ci.json`; jobs did not start because of GitHub billing/spending.
- Earlier failed check: `earlier-hosted-attempt.json`; preserved separately.
- Current screenshots: `collections-service-guide.png`, `checkout-staging.png`, `payouts-staging.png`, `treasury-staging.png`, `outcomes-staging.png`, `recovery-staging.png`, `overview-staging.png`.

No provider financial acceptance, signed outcome certification or production pilot is claimed.
