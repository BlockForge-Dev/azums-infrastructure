# Service implementation validation

- `local-validation.json`: current-source Rust tests, Clippy, formatting, generated API contracts, TypeScript tests/build and credential-pattern scan. Default Rust execution ignores three external-database suites; the commercial suite was executed separately.
- `postgres-validation.json`: disposable PostgreSQL, current migrations, canonical exact accounting, wallet creation fences, 100 **enrollment drafts** paginated without duplication/disclosure, scope/MFA isolation, exact billing amounts and unmeasured reliability. Drafts are not provisioned wallets.
- `financial-model-demo.json`: 11 passing financial-model checks on the **frozen M30 engineering runtime**, including a different set of 100 provisioned **fixture** wallets and joined three-asset partial checkouts, payout, receipt, treasury and invoice paths, followed by four failure scenarios. This is distinct from current-source tests and from genuine provider acceptance.
- `earlier-attempt.json`: incomplete earlier demonstration, preserved honestly. Its harness account-name collision was repaired before the fresh passing run.

The primary model invoice totals zero due to the local allowance/proration rules; it is not a real collection or approved tariff. Modeled duplicate counts and timings are not live metrics or customer SLAs. No native token transfer, real provider workspace creation, CCTP acceptance, customer-ledger credit or production pilot is certified by these files.

See [the implementation guide](../../../docs/platform-service-implementation.md) for API boundaries, per-product scope and remaining provider gates. Hosted evidence, if present, establishes only its explicitly tested deployment and authenticated read behavior.
