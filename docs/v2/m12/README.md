# V2 M12 - Customer wallet provisioning

Status: LOCAL FIXTURE VERIFIED. REAL SIGNER/PROVIDER CHAIN PATHS REQUIRED; FULL M12 IS NOT DONE.

The user requested the next engineering milestone after M11's local adapter. Governing requirements: [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), M12 requirements 38-40, and [architecture](../../source/v2/04_Technical_Architecture_and_Integration.pdf), section 4. This advances the independent local engineering slice. M11 real signer/key-control certification, contracted partner selection and M12's real provider-backed path on each chain remain open. No external account or VPS is accessed.

## Try it

Start both local stacks using `python tools/dev_stack.py up` and `python tools/dev_stack.py up --environment sandbox --no-build`. Open http://127.0.0.1:18080/ after email/MFA and select **Customer wallets**. First connect a strict customer protocol fixture using the [M11 customer approval workflow](../m11/README.md). A separate binding is required for each metadata network.

Enter an opaque fintech customer reference, select a connected binding and keep the displayed idempotency key. **Queue fixture wallet** durably admits the request. Refresh the history to inspect dispatch and provider result. The two fault options show an ambiguous response after provider persistence and unavailability before creation. **Reconcile** only looks up the original operation; it does not submit another creation request. These are development controls, with no blockchain effects.

The [standard-library sample client](../../../tools/wallet_sdk_example.py) supports create, inspect and reconcile. Generate a sandbox API key with `organization:read`, `wallets:read` and `wallets:write`; save it privately under ignored `.local`. Set `AZUMS_API_KEY_FILE` to that private file. Example:

```text
python tools/wallet_sdk_example.py --organization <org-uuid> create --customer customer_001 --network solana-mainnet --binding <binding-uuid> --idempotency request_customer_001
python tools/wallet_sdk_example.py --organization <org-uuid> inspect --wallet <wallet-uuid>
python tools/wallet_sdk_example.py --organization <org-uuid> reconcile --wallet <wallet-uuid>
```

If API admission times out before a wallet ID is received, repeat the exact request with the **same** idempotency key or inspect the customer mapping. Choosing a new key cannot bypass the unique customer/network mapping. Unknown external outcomes are distinct from admission retries. No SDK command generates, imports or returns a customer asset private key.

## State and concurrency

The API locks the organization, refreshes authorization and admits an immutable request. Unique constraints bind both `(organization, idempotency key hash)` and `(organization, network, customer reference)`. Exact replay returns the same wallet ID; changed key reuse or a second mapping conflicts. Network names are registry metadata; they do not enable mainnet.

The commit-then-timeout fixture persists the provider result, releases its journal lock and delays the response for four seconds, exceeding the adapter's three-second HTTP timeout. Read-only lookup remains available during that delay. This tests an actual transport timeout against the local provider, not acceptance by a real wallet vendor.

```mermaid
stateDiagram-v2
    [*] --> queued: durable admission
    queued --> cancelled_authorization: authority changed before dispatch
    queued --> dispatching: commit original operation and lease
    dispatching --> provisioned_fixture: matching signed fixture receipt
    dispatching --> unknown_outcome: error or expired lease
    unknown_outcome --> unknown_outcome: no verified provider evidence
    unknown_outcome --> provisioned_fixture: signed lookup of original operation
```

Two workers serialize admission checks with the same organization lock used for membership, key and signer changes. They recheck the creator's current role, membership, MFA enrollment, API-key scopes/expiry/revocation, active organization and binding revision before committing dispatch. A dispatch lease expires to `unknown_outcome`, never back to queued. The dispatch count is bounded to one by the database. A stale worker cannot commit a completion after losing its lease. Each provider request has the original UUID and immutable context; the fixture persists its journal before responding, with exact-operation idempotency and a second customer/network collision guard.

Signed fixture evidence binds physical environment, organization, operation, customer, network, signer binding/revision, customer protocol public key and fixture scenario. It uses M11's pinned provider protocol key in a separate domain. No API-supplied receipt can overwrite wallet evidence. UPDATE/DELETE guards retain request context and final results. Unknown/malformed/unsigned/mismatched provider responses cannot become success. Provider absence or unavailable lookup is insufficient to label an ambiguous dispatch definitely failed.

Revocation cannot undo an already dispatched external operation. Disabling a binding cancels queued authority; a previously verified result remains historical with `fixture_binding_current=false`. Production use, deposits, signing and sweeps remain disabled regardless of that flag. Host root controls development processes, key files and fixture journals; this is not independently certified custody separation.

## Ownership, chain and recovery boundaries

| Boundary | This implementation | Real provider acceptance still required |
| --- | --- | --- |
| Owner | Opaque fintech customer mapping scoped to organization and network | Enforceable fintech/end-user ownership and proof |
| Signer | Customer-approved M11 protocol binding; API/worker have no customer or provider private protocol key | Certified signer policy, actual asset signing authority and unilateral-transfer bypass review |
| Provider result | `fixture_provisioned_...` reference and signed non-transaction journal evidence | Provider-created wallet/account, address, account model, capabilities and authenticated ownership disclosure |
| Custody | No customer asset key is generated; shared host controls fixture data | Contracted non-custodial key control and recovery model, independently reviewed |
| Solana | Metadata network shared by the planned USDC/USDT scope | Actual wallet owner, SPL token accounts, ATA/rent and fees; M13 deposit attribution |
| Base | Metadata network for planned native USDC | EOA versus smart account, deployment/derivation, recovery and gas semantics |
| Recovery | Original-operation lookup; one create dispatch; signed fixture journal survives restart | Real provider idempotency/lookup contract, custody recovery, journal/key backup restoration and hosted recovery drill |

`address` is always null. `live_deposits_enabled`, `token_accounts_created` and `key_control_certified` remain false. A simulated successful result is **not** a provisioned on-chain wallet. Real-wallet provisioning remains pending custody/provider evidence. No fabricated address or ATA is derived from a customer ID. No real funds, wallet keys, chain RPC, external providers, DNS/email changes or production activation are used.

Owners/admins/developers/operators can queue and reconcile; all seven roles can read. API keys additionally require wallet scopes, and cannot bypass creator membership changes. Foreign wallet and binding IDs are tenant-scoped. Local and sandbox retain separate databases, provider keys, transport credentials and journals. API and workers gain the provider's transport credential and public verification key only; the signer fixture has no database credentials. The customer private protocol key remains in the temporary customer helper.

## Validation and open gates

The final candidate passes 26 native Rust tests, formatting and all-target Clippy with warnings denied. Dependency audit: 251 packages, zero vulnerabilities and zero warnings, with no advisory waivers. Workflow lint and the 44-path/52-operation OpenAPI route/reference checks pass. Public Solana/Base receipt samples also satisfy their declared JSON Schema and pass independent Node/OpenSSL verification; this does not establish independent custody review.

The final runtime/browser total is **124 passing groups**: 21 M12 groups and 103 regressions. Regression evidence covers [IAM API](../../../evidence/v2/m12/regression/m07-regression/api-checks.json), [onboarding API](../../../evidence/v2/m12/regression/onboarding-api/api-checks.json), [registry API](../../../evidence/v2/m12/regression/m10-api/api-checks.json), [signer API](../../../evidence/v2/m12/regression/m11-api/api-checks.json), [IAM browser](../../../evidence/v2/m12/regression/browser-regression/browser-checks.json), [onboarding browser](../../../evidence/v2/m12/regression/onboarding-browser/browser-checks.json), [registry browser](../../../evidence/v2/m12/regression/m10-browser/browser-checks.json), [signer browser](../../../evidence/v2/m12/regression/m11-browser/browser-checks.json), [foundation](../../../evidence/v2/m12/regression/foundation-regression/runtime-checks.json) and [worker recovery](../../../evidence/v2/m12/regression/m06-regression/runtime-checks.json). Counts of generated cases and initial candidate passes are not added again. [Engineering checks](../../../evidence/v2/m12/engineering-checks.json) and the [source/image/migration release record](../../../evidence/v2/m12/release.json) retain the scope and provenance. Hosted CI and production deployment were not run.

M12-specific evidence: [13 final API groups](../../../evidence/v2/m12/final-api/api-checks.json), [8 final browser groups](../../../evidence/v2/m12/final-browser/browser-checks.json), [desktop](../../../evidence/v2/m12/final-browser/wallets-desktop.png) and [mobile](../../../evidence/v2/m12/final-browser/wallets-mobile.png). The final commit-then-timeout check exceeds the actual HTTP timeout after provider persistence. Initial candidate API/browser reports are retained separately and are not counted in the final total. The first full regression attempt reached the existing auth-peer rate limit during repeated account setup; the setup helper now waits for the next quota window, with application limits and explicit quota tests unchanged.

Run `python tools/check_v2_m12.py`, then `node tools/check_v2_m12_browser.cjs`. The fixture pack creates 100 customer mappings, split 50/50 between Solana and Base, and checks concurrent idempotency, ambiguous creation, absence, actual worker crash, provider restart, tenant isolation, all roles, scopes, revocation, immutable records and the SDK example. Evidence is saved under [evidence/v2/m12](../../../evidence/v2/m12), with fixture account credentials kept under ignored `.local`. Contract: [M12 OpenAPI snapshot](../../contracts/v2-m12.openapi.json).

Requirement 38 remains partial until an approved **real provider-backed** path runs for each chain. Requirement 39 is tested only against the development provider's durable journal/fault contract. Requirement 40 documents the fixture boundaries above; real signer/owner/custody/token-account/recovery evidence remains absent. A passing simulator, provider protocol signature or local Git tag is not a partner audit or independent key-control certification. Do not call full M12 complete or enable live deposits from these results. M13 has not started.
