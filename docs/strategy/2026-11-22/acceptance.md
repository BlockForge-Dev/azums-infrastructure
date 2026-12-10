# Local strategy acceptance and evidence boundaries

This work is an isolated additive strategy candidate, not an RSG-02 rollout or production certificate. The final machine-readable manifest and hash-indexed packet identify the exact candidate and actual results. The root RSG-02 source fingerprint remains `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`.

## Executed checks

- Whole-input inventory and original RSG-02 approval/87-artifact packet verification.
- Existing SDK build and compile assertions, plus generated types for seven read-only native operations. Existing sandbox callers retain default behavior.
- Eight new actual-SDK checks against an isolated HTTP contract receiver: environment/key separation, all seven response schemas, native write rejection, wrong tenant/environment/malformed response, 20 concurrent reads across two tenants, sanitized errors/no retry, both read recipes and exact sandbox order amount/reference/key.
- Existing seven-case M30 SDK transport regression and existing independent Node HMAC/raw-body verifier checks.
- Both native observation recipes against the actual verified Rust image and a disposable synthetic PostgreSQL database, using `azums_staging_runtime`. Actual Rust denies cross-tenant access, missing scopes and an attempted native write by an otherwise write-scoped API key because human MFA is still required. Financial records created: zero. No providers or real customer accounts are used.
- All standard frontend tests, type checking, lint and local production build. Additional runs supply the retained actual-Rust financial and staff response files so evidence-dependent tests execute. The final frozen run passed 187 tests with no skips. Lint has zero errors and the same 19 development-only Fast Refresh warnings; no Hook dependency warning is introduced.
- Local built homepage and both solution pages at desktop and mobile widths, with actual HTTP/rendering, no horizontal overflow, no script errors and no external requests. API requests are blocked in the presentation-only browser check. Final screenshots must follow the final build; earlier captures are historical.

## Failure preservation

The first isolated frontend run lacked `evidence/v2/m30/developer-scenarios.json`. Copying the exact retained input fixed the packaging omission; no assertion was weakened. Its failed log remains retained. The first browser assertion did not normalize Lovable's existing nonbreaking-space word spans; the corrected assertion normalizes whitespace and still verifies the actual heading. Both failed attempts remain available.

The SDK and final frontend gates record candidate input hashes and reject any change during verification. Original application files, contracts, RSG-02 approval documents and prior evidence are rechecked before packaging. A review patch, exact changed-file ZIP, standalone proposed SDK ZIP and full private source archive preserve reviewability without applying the patch to the accepted candidate.

## Scoped verdicts

All nine final SDK/frontend stages passed on unchanged candidate source `05d1ff4559478850cce064f9c8e7a4698504cd28a2cac2cc823be06ac9c647e3`. The final six built public-page screenshots passed; packet verification controls the final scoped PASS. The actual-Rust test proves empty native reads and authorization; it is not funded execution, real customer ownership, genuine screening or real provider acceptance. Contract receivers and TEST_USDT remain explicitly local fixtures.

RSG-01 financial correctness/concurrency/capacity/soak evidence is preserved for its original source. No Rust financial module, migration, financial wire contract or custody/authorization rule changes in this candidate. Financial throughput, a new 60-minute soak, hosted capacity and full financial recovery certification are not rerun or claimed.

Remaining acceptance: actual customer-controlled wallet creation/ownership, genuine funded deposit/checkout/payout/batch/treasury/gas/CCTP and recovery demonstrations, accepted screening/official token coverage, trusted receipt issuer governance, real external receiver, billing/tariff/provider/currency approvals and hosted security/operations. Those remain RSG-02/production prerequisites under their own approvals.

The separate full strategy document is still missing. The adoption instructions' explicit positioning and priorities are implemented; unspecified decisions from that document are not assumed. General native obligation allocation, typed administrative aggregates and future delegation remain reviewed design work. No deploy, push, SSH/provider call, worker restart, wallet creation, external email or real-money action is authorized or performed here.

The review patch normalizes text line endings for readability; exact changed-file bytes and hashes in the ZIP/source manifest are the primary integration artifacts. Do not assume a patch against Git HEAD applies to this substantial uncommitted baseline; integrate against the exact recorded working-source fingerprint.
