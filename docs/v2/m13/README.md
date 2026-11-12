# V2 M13 - Deposit destinations and customer attribution

Status: LOCAL FIXTURE VERIFIED. REAL RECEIVING-ADDRESS/ACCOUNT/RENT AND PROVIDER CERTIFICATION REQUIRED; FULL M13 IS NOT DONE.

The user requested M13 while M12 final validation was running. M12 was completed as a distinct local fixture release first (`v2-m12-fixture-local-v0.1.0`); its source, image, migration and evidence record remains unchanged. Governing scope: [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), requirements 41-43, and [architecture](../../source/v2/04_Technical_Architecture_and_Integration.pdf), section 4. M11 real key control and M12 real provider-backed wallet creation remain open. This is independent local engineering, not certification of those dependencies.

## Try the console

Run `python tools/dev_stack.py up` and, optionally, `python tools/dev_stack.py up --environment sandbox --no-build`. Open http://127.0.0.1:18080/, complete email/MFA and select **Deposit destinations**. First use [M11](../m11/README.md) to connect a strict customer protocol fixture and [M12](../m12/README.md) to provision a simulated wallet.

Choose a provisioned fixture wallet, an asset on that wallet's metadata network and an idempotency key. **Assign fixture destination** stores an immutable customer/wallet/token mapping. It returns an internal mapping UUID and the existing signed M12 provider reference. Neither value is a receiving address. No address, ATA or smart account is derived, generated or deployed.

**Record a synthetic deposit** tests attribution using that mapping. Enter a positive raw-unit string, a fixture event UUID and an explicit fixture account state. The result is `attributed_fixture`, `blocked_fixture_unfunded` or `blocked_fixture_rent_required`. All results have `credited=false`. Solana rent-required fixtures are rejected on Base. Rent quotes remain null and real token accounts remain not created. Changing a blocked fixture result requires a distinct synthetic observation; historical evidence is never overwritten.

| Network metadata | Exact asset scope | This slice |
| --- | --- | --- |
| Solana | `USDC_SOL`, `USDT_SOL` using M10's exact version and mint | Separate wallet/token mappings; no ATA creation or receiving address |
| Base | `USDC_BASE` using M10's exact version and contract | Fixture customer mapping; no EOA/smart-account address allocation |

Solana USDC and USDT may share a fixture wallet reference because token identity is part of the destination key. That is not a claim of arbitrary unique ATAs or independently derived customer addresses. Fintech customer ownership comes from the existing immutable M12 mapping, not caller-supplied customer labels in an assignment or observation.

## API and invariants

The [OpenAPI snapshot](../../contracts/v2-m13.openapi.json) documents capabilities, assignment/list/detail, and synthetic observation record/list/detail under `/v1/organizations/{org}/deposit-destinations`. Assignments require an `Idempotency-Key` of 8-80 safe ASCII characters. Observations use their original fixture event UUID for idempotency. This snapshot is local implementation evidence, not formal M05 acceptance.

Assignments reverify the signed M12 provider receipt and require the matching environment/network, completed fixture wallet and current strict binding. The asset's exact mint/contract and version come from M10. Accepted model: `fixture_wallet_asset` only. `hd`, `solana_ata`, `base_eoa`, `smart_account`, raw addresses and arbitrary address derivation are rejected. API inputs have no customer reassignment, private-key or blockchain-transaction signature fields.

The organization lock serializes current role/scope/membership authorization, idempotent inserts and signer changes. Database uniqueness binds wallet/token identity and the assignment key to one immutable row. Exact retries return the same ID; changed key reuse, duplicate wallet/token assignment or customer reassignment conflict or fail strict input validation. A disabled signer prevents new assignments but does not erase historical customer attribution or grant live use. Suspended organizations preserve reads and deny new mutations.

Synthetic observation lookup uses the exact tenant, physical environment, provider wallet reference, network, asset/version and mint/contract. Wrong identity, unsupported version, nonpositive/floating/exponent amount or unknown mapping cannot be attributed. Raw amounts use M10's checked u64/u256 conversion and remain strings in Rust, JSON, JavaScript and PostgreSQL. The same event UUID and exact typed input return the same observation ID; changed reuse conflicts. No chain finality, actual deposit, balance credit or settlement is inferred from an API response or synthetic account label.

Migration 8 adds two immutable fixture tables. UPDATE and DELETE are rejected for destination mappings and observation evidence. These are local PostgreSQL controls, not independent WORM custody. All seven roles read; owners/admins/developers/operators assign and record fixtures. API keys additionally require `organization:read`, `destinations:read` and, for writes, `destinations:write`. Revocation and current creator membership remain enforced. Actual wallet, destination and observation IDs are tenant-scoped; local and sandbox retain separate databases, credentials and provider journals.

## Validation and acceptance boundaries

The M13-specific suite passes **12 API groups and 8 Chromium groups**. The offline pinned Linux run passes **28 Rust tests**; all 49 copied source/manifest/migration files and the test recipe match the final checkout, recorded in [Rust test provenance](../../../evidence/v2/m13/rust-tests.json). Formatting, all-target Clippy with warnings denied, workflow lint, the 49-path/59-operation OpenAPI route/reference checks and a 251-package audit with zero vulnerabilities/warnings pass. Public fixture destination/input samples satisfy their declared JSON Schemas. These are local engineering checks, not independent custody/security certification.

M13 evidence: [API groups](../../../evidence/v2/m13/api-checks.json), [browser groups](../../../evidence/v2/m13/browser/browser-checks.json), [desktop](../../../evidence/v2/m13/browser/destinations-desktop.png), [mobile](../../../evidence/v2/m13/browser/destinations-mobile.png) and [authenticated fixture flow recording](../../../evidence/v2/m13/browser/fixture-attribution-flow.webm). The recording includes Solana token mappings and Base fixture mapping/attribution, begins after MFA, and contains no credential screens. It is not a real-chain provider certification video.

The first M12 browser regression hit a test-helper timing race: its fixed refresh delay allowed a pending render to erase the error display after the API correctly returned a duplicate conflict. The helper now waits for the previous form to detach and the completed render to appear, including after reconciliation. All eight wallet browser groups subsequently pass; application validation, conflict assertions and authentication limits remain unchanged.

The final total is **144 passing runtime/browser groups**: 20 M13 groups and 124 regressions covering IAM, onboarding, registry, signer, wallet provisioning, browsers, indexer/foundation and worker recovery. Generated properties, 100-customer fixture cases and retried attempts are not added again as extra groups. All final suites use the same M13 image. Evidence: [engineering checks](../../../evidence/v2/m13/engineering-checks.json), [regression records](../../../evidence/v2/m13/regression) and the [source/image/migration release binding](../../../evidence/v2/m13/release.json). Hosted CI and production deployment were not run.

One legacy recovery verification command timed out in Docker Compose after the API had already observed the recovered job. A direct database read confirmed `completed`, two attempts and one completion event; both environments were ready. The complete 12-group recovery suite then passed unchanged on rerun. [Verification note](../../../evidence/v2/m13/recovery-verification-note.json). No application invariant, assertion or command timeout was relaxed.

`python tools/check_v2_m13.py` exercises 100 provisioned customer fixtures and 100 synthetic deposits across Solana USDC, Solana USDT and Base USDC, duplicate events, altered reuse, unsupported derivation, missing/invalid identities, unfunded/rent-required conditions, roles/scopes/revocation, immutable evidence and physical sandbox isolation. `node tools/check_v2_m13_browser.cjs` exercises the console and records only authenticated fixture pages after credential screens are dismissed. Credentials remain under ignored `.local`, never in the evidence pack.

After the API harness, `python tools/export_v2_m13_fixtures.py` exports its 100 canonical synthetic mappings/observations and public signed wallet receipts to [the attribution fixture pack](../../../evidence/v2/m13/attribution-fixture-pack.json). It reads only the known test organization and validates opaque fixture customer IDs; this is a read-only database export, not captured HTTP wire messages. Three sampled wallet receipts, covering all assets, are independently verified by Node/OpenSSL. It is not a custody assessment or real-deposit proof.

The optional local Linux test recipe [Dockerfile.fixture-tests](../../../infra/Dockerfile.fixture-tests) uses the verified same-workspace `azums-m12-builder-cache:local` with pinned Rust 1.94.1 and vendored packages. Run `docker buildx build --network none --file infra/Dockerfile.fixture-tests --tag azums-m13-tests:local .` when that retained build cache exists. The executed recipe is byte-identical to this file. This is not a fresh network rebuild or bit reproducibility claim; hosted CI separately uses the repository's pinned native Rust commands.

| Roadmap requirement | Local evidence target | Open acceptance |
| --- | --- | --- |
| 41: 100 deposits correctly mapped despite duplicate/reuse attempts | 100 **synthetic** deposits and exact immutable customer attribution, not financial credits | Actual customer deposits and chain-backed attribution |
| 42: token-account creation/rent and invalid/unfunded destinations | Explicit fixture blockers; no fabricated address, token account or rent quote | Real Solana ATA/owner/rent/fees and Base allocation/readiness verification |
| 43: reject unsupported address derivation | Unsupported real derivation models and arbitrary address fields rejected | Certified provider destination model with reviewed ownership and recovery |

No real receiving address, funded/unfunded chain account, rent quote or deposit is verified. M14/M15 own actual chain event parsing/finality; synthetic UUIDs are not blockchain transaction identities. M11/M12 provider/custody certification, actual ATA/rent and Base address allocation, hosted deployment, complete backup restoration and independent security review remain required. Do not call full M13 complete or advertise live receiving capability from this fixture pack.
