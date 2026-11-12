# V2 M11 - External signer adapter and approval boundary

Status: LOCAL ADAPTER VERIFIED. REAL SIGNER/KEY-CONTROL CERTIFICATION REQUIRED; FULL M11 IS NOT DONE.

The user reported completing the Hostinger VPS payment on 12 November 2026 and requested continued building. Existing Zoho and Cloudflare accounts and the paid VPS are hosting foundations, not evidence that SMTP, DNS, deployment, signing partners or blockchain providers are configured. No external account or server was accessed by this milestone. Exact purchased plan/term and provisioning are not independently verified.

Source: V2 roadmap p. 5, requirements 35-37 and its explicit stop condition: key-control model not certified. This engineering slice implements the adapter contract, signed capability negotiation, customer protocol control challenges, exact approval packages, TTL, result verification, local disable, externally approved revocation and observe-only behavior. It does not claim to close real signer partner integration, independent custody/security review or key-control certification. Business/provider discovery remains deferred.

## Use the console

```text
python tools/dev_stack.py up
python tools/dev_stack.py up --environment sandbox --no-build
python tools/signer_customer_fixture.py init demo
```

Open http://127.0.0.1:18080/ and select **Signer connections** after MFA. The initialization command returns a **protocol public key**; enter that public value, a `fixture_wallet_...` reference, metadata network and fixture profile. No real wallet address, private key, seed phrase or transaction payload is accepted.

Prepare a control challenge, save its approval JSON under ignored `.local`, then run:

```text
python tools/signer_customer_fixture.py approve demo .local/approval.json
```

Paste the returned protocol receipt into the console and verify it. Once connected, prepare a request using Solana USDC/USDT or Base USDC metadata, a positive raw-unit string and fixture recipient. Approve the new package outside the API using the same customer fixture, then verify the receipt. The package expires within five minutes; expired packages cannot become fresh API authorization. For the physical sandbox put `--environment sandbox` before each command action and use a customer fixture initialized there.

Owners/admins manage connections, local disable and external revocation. Owners/admins/developers/operators can prepare signing packages and verify sign-result receipts. All seven roles can inspect metadata/history. Scoped keys need `organization:read` and `signers:read`; preparation/result submission additionally requires `signers:write`. Service keys cannot manage control bindings. Current role, membership, key expiry/revocation and MFA gates remain enforced.

## What the cryptography proves

A dedicated signer fixture holds a generated Ed25519 **provider protocol key** in its own secret mount. A customer helper separately holds a generated **customer protocol key**, mounted only in a temporary customer CLI container. API, worker and lab containers have neither private key. The signer service has no database/operator/identity credentials and never mounts the customer key. Local and sandbox use separate keys, transport credentials, journals and networks.

The provider transport token permits contact with the fixture; it is insufficient to approve an operation. The provider independently requires a customer signature over the full approval package and checks the binding, environment, TTL, profile and fixture-only payload. The API independently checks both customer and pinned provider signatures against its immutable prepared package before recording a result.

These are real cryptographic signatures over explicitly domain-separated **non-transaction fixture messages**. They are not Solana/EVM transaction signatures, wallet ownership proofs, payment evidence or signed live-spend authorizations. Protocol keys are never funded or registered as customer asset keys. References: [pinned ring Ed25519 API](https://docs.rs/ring/0.17.14/ring/signature/struct.Ed25519KeyPair.html). [Node/OpenSSL verifier](../../../tools/verify_signer_fixture.cjs) independently checks the Rust/ring codec and signatures; this cross-implementation check is not independent custody certification.

The v1 codec serializes typed Rust fields in a fixed order, with a domain prefix and string-only amounts. It is not claimed to implement RFC 8785. The approval binds protocol, physical environment, organization, binding/signer, operation UUID, nonce, expiry, profile, network, fixture sender, customer public key, kind, exact asset/version/mint or contract, recipient, raw amount and fixture policy reference. A changed package needs a new customer approval; an unchanged signature cannot authorize changed fields. Provider idempotency binds operation UUID to the complete approval; changed reuse conflicts.

## Capability and state boundaries

`fixture_strict` supports only customer-approved protocol result generation. `fixture_observe_only` supports metadata/control connection but rejects signing requests at both API and provider. All profiles report `policy_enforced=false`, `automated_sweep=false`, `live_signing=false` and `key_control_certified=false`. Unknown providers are rejected. Observe-only does not imply that a real wallet is being indexed.

The API records a pending approval **before any external customer action**. It does not initiate external signing effects or hold the customer approval key. The customer helper uses the bounded read/execute/lookup adapter and never automatically retries an ambiguous response. A timeout means possible unknown external outcome; the API keeps a pending/expired-unconfirmed record rather than fabricating success. Provider lookup returns historical signed protocol evidence and does not renew its authorization TTL. There is no transaction broadcaster or automatic sweep path.

Local disable immediately blocks new API packages and voids pending ones, using the organization lock and binding revision. It is not provider revocation. Preparing external revocation also disables locally, then requires a fresh customer-signed revocation and verified provider receipt. The provider journal persists revocation and operation identity before returning results. Once revoked it rejects new signing requests; historical lookup remains available. Completed results remain historical facts, not current signing permission.

Migration 6 stores only public binding metadata, immutable approvals and protocol receipts. Foreign binding/operation IDs are tenant-scoped; UPDATE/DELETE guards retain approval context and completed evidence. This is local database enforcement, not independent WORM storage. Applied migration bytes must never change. M10 binaries cannot run against migration 6. PostgreSQL activation archives are catalog-checked; fixture-journal/key backups, restoration and hosted disaster recovery are not certified.

## Threat model and stop gate

| Actor / event | Local enforcement | Limit |
| --- | --- | --- |
| Azums API/operator token only | No customer key mount; forged customer approval rejected; provider transport is separate | No real customer asset control exists in this fixture to certify. |
| Modified amount/recipient/asset/network/signer/expiry | Customer proof, exact prepared-package equality and provider receipt verification fail | A customer who deliberately signs a new package is issuing new authority; external transfers outside Azums remain outside Azums policy. |
| Revoked binding / stale result | Local revision fences and external revocation journal; old results cannot reactivate a binding | Lost external responses require reconciliation; no blind success or automatic financial retry. |
| Unsupported signer | Observe-only or rejected; no policy/sweep/live capability labels | Real capability attestation and provider-enforced policy remain unimplemented. |
| Shared development host administrator | Explicitly outside the container-credential proof | Host root can access fixture key files or alter containers/journals. This is not independent non-custodial key separation. |
| Real provider / live chain | Default disabled; fixture origins only; no asset key import or transaction signing | Contracted signer selection, real ownership proof, chain template verification and independent bypass tests remain required. |

**Hard stop remains:** do not call full M11 complete, enable live signing or certify M12 wallet provisioning until the real key-control model and independent provider suite pass. No paid signer service, hosting deployment or additional purchase is inferred from the local adapter tests.

## Local validation evidence - 12 November 2026

| Check | Evidence |
| --- | --- |
| Native Rust | 24 tests; formatting; workspace/all-target Clippy with warnings denied. Serial compilation avoids the host's observed Windows paging limit. |
| Final M11 API / boundary suite | [12 groups](../../../evidence/v2/m11/final-api/api-checks.json), including 15 mutation attempts, roles/scopes, custody-credential mount checks, customer authorization, independent Node/OpenSSL verification, expiry, revocation and restart persistence |
| M11 console | [8 Chromium groups](../../../evidence/v2/m11/browser/browser-checks.json), complete external approval/receipt flow and desktop/mobile QA |
| Registry regression | [10 API](../../../evidence/v2/m11/regression/m10-api/api-checks.json) and [8 browser](../../../evidence/v2/m11/regression/m10-browser/browser-checks.json) groups |
| Onboarding regression | [11 API](../../../evidence/v2/m11/regression/onboarding-api/api-checks.json) and [9 browser](../../../evidence/v2/m11/regression/onboarding-browser/browser-checks.json) groups |
| IAM regression | [12 API](../../../evidence/v2/m11/regression/m07-regression/api-checks.json) and [6 browser](../../../evidence/v2/m11/regression/browser-regression/browser-checks.json) groups |
| Fixture / recovery regression | [15 foundation](../../../evidence/v2/m11/regression/foundation-regression/runtime-checks.json) and [12 worker](../../../evidence/v2/m11/regression/m06-regression/runtime-checks.json) groups |
| Engineering gates | [40-path/47-operation contract, signature codec, dependency audit, lint, syntax, actual private-key/credential scanning and source hashes](../../../evidence/v2/m11/engineering-checks.json) |
| Local adapter release | [Source/image/migration/evidence binding](../../../evidence/v2/m11/release.json) |

The runtime/browser total is 103 passing groups, including M11's 20 groups. Mutation cases and generated integer properties are not added again as separate groups. The initial candidate's 12-group API report is retained separately; the final API report and all final regressions use the final image. The final candidate additionally guards historical-lookup expiry arithmetic against malformed integer extrema. No prior milestone evidence is overwritten.

The [OpenAPI snapshot](../../contracts/v2-m11.openapi.json) documents the implemented fixture contract, not formal M05 or real-provider approval. [Desktop](../../../evidence/v2/m11/browser/signers-desktop.png) and [mobile](../../../evidence/v2/m11/browser/signers-mobile.png) screenshots contain only test/public metadata, with no credential screens. A local Git tag/source digest and protocol receipt are not custody certification, an independently approved asset manifest or a live signed transaction.
