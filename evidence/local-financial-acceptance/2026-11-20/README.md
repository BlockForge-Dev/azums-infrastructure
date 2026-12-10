# Local wallet, recovery and dashboard validation

The selected current-source local regression gates passed. **Full platform acceptance remains incomplete.** Nothing was pushed, deployed, funded or submitted to a financial provider. The first accepted customer-controlled provider wallet remains pending. Read [the implementation and remaining-work review](../../../docs/local-financial-acceptance.md) before planning staging acceptance.

This packet covers strict registered customer passkey verification, append-only wallet possession proofs, failed-finality reconciliation, native customer activity projections and the SMTP security patch. The Rust backend, PostgreSQL state and existing Lovable React/TypeScript components remain authoritative.

| Check | Result |
| --- | --- |
| Rust workspace tests | 165 passed; four infrastructure-dependent tests exercised separately below |
| Isolated financial PostgreSQL | Passed, including migrations 0046/0047, exact-money/commercial lifecycle, proof concurrency/expiry, API-key/cookie separation, terminal failed originals and native workflow scopes |
| Isolated staff PostgreSQL | Passed; MFA, audience separation, explicit grants and all restricted read sections |
| Isolated observer PostgreSQL | Passed; concurrent leases, timeout recovery and changed-control quarantine |
| Isolated real TLS webhook receiver | Passed; lost acknowledgement, duplicate delivery with one SQLite effect, signature validation and redirect denial |
| Isolated website TLS SMTP | Passed; encrypted admission, support/applicant delivery, original references and no resend after uncertain acknowledgement |
| Isolated MFA TLS SMTP | Passed; real verification/enrollment flow and one-use recovery codes under concurrent use |
| Frontend tests | 105 passed across 22 files, including two actual Rust-response decoder checks |
| TypeScript and production build | Passed |
| Rust formatting and Clippy | Passed with warnings denied |
| Frontend lint | Zero errors; 20 existing warnings retained |
| Generated OpenAPI/browser contracts | Drift checks passed |
| Rust dependency security audit | Zero vulnerabilities and no ignored advisories after pinning lettre 0.11.24; the fresh pre-update audit found six lettre advisories |
| Local database restore | All 173 public tables and sequences matched; ownership proofs, terminal outcomes and one-off guards rejected mutation with the expected financial guard errors |
| Retained public registration compatibility | Passed without provider requests or a new device prompt; not a possession or wallet-creation proof |

The restore target had no network and no published ports. The dump remains private. This does not certify hosted disaster recovery, actual transaction recovery, independent finality, RTO/RPO or a production SLA.

The checkpoint manifest and redacted results are in [validation.json](validation.json). Private logs and database dumps remain under ignored `.local/final-native-regressions`, `.local/commercial-qa`, `.local/staff-qa`, `.local/native-observer-qa`, `.local/webhook-https` and `.local/hosted-mail-qa`. No private credential or raw registration export is included in this packet.

## Reproducing the relevant checks

Use the locked toolchain/dependencies, Docker and the existing local SDK build. Run Cargo commands sequentially. These commands target disposable local services; no hosted provider credentials are needed.

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
python tools/generate_commercial_contract.py --check
python tools/generate_provider_frontend.py --check
python tools/check_commercial_payments.py
python tools/check_staff_auth.py
python tools/check_native_observer.py
node tools/check_native_webhook_https.cjs
python tools/check_website_beta.py
python tools/check_mfa_enrollment.py
cargo audit
python tools/secret_scan.py
```

Run `tools/check_local_native_restore.py` with the 12-character ID of a successful disposable commercial run. It rejects arbitrary database URLs. In `apps/web`, run `npm run typecheck`, `npm test`, `npm run lint` and `npm run build`. To include the two Rust wire checks, set `AZUMS_WALLET_OWNERSHIP_WIRE_FILE` and `AZUMS_NATIVE_WORKFLOW_WIRE_FILE` to that run's private `wallet-ownership-responses.json` and `native-workflow-responses.json` before running the frontend suite.

These checks authorize no new wallet creation, policy grant, re-signing, broadcasting, real-money execution, tariff activation or deployment. Remaining native gas/CCTP, USDT, outcome receipts, usage invoicing and provider acceptance work is explicit in the review document.
