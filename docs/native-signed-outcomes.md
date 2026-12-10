# Native signed outcomes

This is the native financial evidence protocol, separate from the retained historical fixture receipt format. It adds company signatures and attributed business assertions to the existing Rust/Axum/PostgreSQL system. It grants no customer signing, ledger, recovery or funding authority. Deployment remains pending local completion and staging review.

## What a receipt establishes

`azums.native-outcome.v1` is an immutable, **as-of** company statement about one tenant's checkout, transfer or deposit. The server reads its canonical records under the same tenant lock as financial writers. The customer cannot supply observed amounts, payment status, provider evidence or a replacement receipt document. An expected source digest prevents issuing against changed evidence.

The company Ed25519 signature covers the exact UTF-8 `document_bytes` prefixed with `AZUMS-NATIVE-OUTCOME-V1\n`. The typed document, source snapshot, assertion history, issuer key ID, environment, source kind/ID and organization are bound. No receipt upgrades single-provider finality to independent finality certification. `customer_ledger_credit_verified`, `business_fulfillment_verified`, `financial_credit_created` and `independent_finality_certified` remain false. A failed finalized transfer has zero observed transferred amount; an uncertain transfer has no asserted observed amount. A deposit alone has no invoice obligation.

Business assertions record who reported an external ledger credit or fulfillment, the reference, statement and recording time. They are assertions, not independently verified business events. Corrections explicitly name the preceding assertion; the complete original history is retained, with no forks. A subsequent assertion or payment observation never rewrites an existing receipt. Consumers must read current state separately when freshness matters.

## API and UI

All routes are scoped to `/v1/organizations/{org}/native` and retain existing authentication, environment isolation and rate limits:

| Route | Purpose | Existing scope |
| --- | --- | --- |
| `GET /outcomes` | Latest 100 receipt metadata and issuer availability | `outcomes:read` |
| `GET /outcomes/{kind}/{id}` | Current safe evidence preview and digest | `outcomes:read` |
| `POST /outcomes/{kind}/{id}/issue` | Issue one original signed snapshot | `outcomes:write`, human MFA |
| `POST /outcomes/{kind}/{id}/assertions` | Append an attributed assertion or correction | `outcomes:write`, human MFA |
| `GET /outcomes/receipts/{id}` | Download an original signed receipt | `outcomes:read` |

`kind` is exactly `checkout`, `transfer` or `deposit`. Both POSTs require the original `Idempotency-Key` and expected source digest. Changed original intent conflicts. Identical concurrent issuance persists one result. A second identity for an already issued snapshot conflicts; it does not create duplicate certificates. Retrying an original reads its saved result even if the issuer key later becomes unavailable. The Lovable Outcomes screen offers review, issue, download, business assertions and explicit corrections with these actual contracts. No sample receipt or provider destination is supplied.

## Issuer provisioning and independent verification

No default signing seed exists. The runtime requires `AZUMS_NATIVE_RECEIPT_ISSUER_FILE`, a private file containing exactly `purpose`, `environment`, `seed_hex` and `public_key`. Purpose must be `AZUMS_NATIVE_RECEIPTS`, environment `staging`, and the public key must match its 32-byte seed. The file is bounded to 4 KiB. The existing operator executable supports `provider-test receipt-keygen <new-private-path>`; create the parent directory with the deployment operator's restrictive ACL first. It refuses an existing file; Unix creation uses mode 0600. Mount it privately and read-only. Never use a wallet private key, Turnkey credential, database encryption key or fixture key.

`tools/verify_native_receipt.cjs <receipt.json> <externally-trusted-public-key> <organization-id> <source-kind> <source-id>` independently checks signature, exact snapshot, context and trust boundaries. **Do not trust the public key solely because it is embedded in the receipt or returned beside it.** Establish the issuer key through a separately authenticated channel. The verifier does not connect to a network or independently certify the underlying chain observations. Its successful result is explicitly `AUTHENTICATED_COMPANY_AS_OF_STATEMENT`.

Migration 0049 retains receipts and assertions with append-only database triggers and tenant-bound originals. Isolated test issuer keys are injected only into private Rust test paths; no HTTP request can choose an issuer. Test records are not genuine provider acceptance.

## Local acceptance

- [x] Database concurrent issuance, original replay and tenant separation pass.
- [x] Signed complete and failed-finalized examples preserve exact raw amounts.
- [x] Concurrent business assertion replay persists once; explicit correction preserves original history.
- [x] Original receipts remain unchanged after later assertions and unavailable issuer configuration.
- [x] Independent Node verification accepts actual Rust output and rejects tampering, wrong issuer, tenant, source or environment.
- [x] Real Rust preview/list/download response bodies validate against OpenAPI and TypeScript.
- [x] UI does not label a signature as independent finality or business verification.
- [x] Receipt and assertion immutability survive local backup/restore.

Genuine provider observations, issuer operational review, independent verification policy and hosted/production acceptance remain separate gates.

Validation: disposable PostgreSQL run `.local/commercial-qa/1029ac05962a`, independent Node verifier of two actual Rust receipts, TypeScript checks, and recovered-data verification in `restore-45e916ba3dc8`. These are scoped local checks; full post-change regression and genuine provider/production acceptance remain separate.
