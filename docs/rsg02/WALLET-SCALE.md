# Wallet-as-a-Service scalability

This milestone extends the Azums wallet product for businesses that issue operational wallets and embed customer wallets in their apps. One enrollment provisions a wallet with one Solana Devnet account and one Base Sepolia account.

| Ownership mode | Who controls the registered P-256 key | Example |
| --- | --- | --- |
| `business_owned` | The business, through its chosen key storage | Separate collection and treasury wallets |
| `customer_owned` | The individual customer, through their device or an approved key store | A wallet provisioned during the fintech's customer onboarding |

The fintech binds the customer reference to its authenticated customer and routes the challenge to that customer's device. Azums verifies possession of the registered key and the corresponding Turnkey configuration. The fintech's customer identity assertion and the cryptographic key proof are distinct records. Key storage and recovery belong to the holder.

## Integration

Use a server-side staging API key scoped to `organization:read`, `wallets:read` and `wallets:write`. All paths are relative to `/v1/organizations/{org}/wallet-provisioning`.

| Step | Request | Expected result |
| --- | --- | --- |
| Admit | `POST /batches` with an `Idempotency-Key` and up to 100 `items` | A durable batch ID and an individual job ID and original challenge per item |
| Prove | `POST /jobs/{job}/credential` with `public_key` and `signature` | The verified holder registration is queued for provisioning |
| Track | `GET /batches/{batch}` or `GET /jobs/{job}` | Per-item state, verified network accounts once connected, and latest observation times |
| Read balances | `GET /v1/organizations/{org}/wallets/{wallet}/balances` with the network-account ID | Latest saved chain observation, when available |

Each item includes an opaque `customer_reference`, an `ownership_kind`, and the 65-byte uncompressed P-256 public key as lowercase hexadecimal starting with `04`. The holder verifies that `original_body` matches the expected organization, job, customer reference, ownership kind, public key and `AZUMS_WALLET_PROVISIONING_V1` purpose. They sign the exact UTF-8 bytes of the returned string with ECDSA P-256 and SHA-256. Encode the raw 64-byte IEEE P1363 signature as unpadded base64url and relay it through the fintech server. The API accepts the public key and this registration proof.

Wallet inventory uses `GET /v1/organizations/{org}/wallets`. Each page returns up to 200 accounts by default. Clients can request 1 to 200 with `limit` and pass the previous page’s `next_cursor` as `cursor`. A null cursor ends the listing. Accounts sort by creation time and then ID. The cursor must belong to the authenticated workspace and environment. Dashboard search, summary counts and CSV export apply to the displayed page.

Retain the original idempotency key and original payload across transport retries. The same intent returns the original batch. A different intent under the same key, or an already reserved reference under another key, conflicts. Each holder challenge closes after at most 15 minutes. A registered job can wait in the queue until the approved provisioning window ends.

| State | Meaning |
| --- | --- |
| `awaiting_credential` | The holder can sign the original registration challenge |
| `queued` | The proof passed and the wallet is awaiting provider dispatch |
| `unknown_outcome` | Dispatch was durably recorded and the provider result is pending or uncertain. Read the original status while the worker reconciles. |
| `connected` | Original provider activity, exclusive holder configuration and both account bindings were verified |
| `quarantined` | A later control check requires review |
| `expired` | The challenge or queue window closed before dispatch |

The complete request and response schemas are in the [real-service OpenAPI contract](../contracts/real-service.openapi.json).

## Staging configuration and acceptance

Schema 78 adds the scale queue and its own immutable dispatch and resolution records. The optional API feature uses `AZUMS_WALLET_SCALE_ENABLED=true` in staging with the existing native and browser-wallet flags enabled. The ordinary API uses the staging runtime role. The [scale grants](../../infra/rsg02/wallet-scale-grants.sql) keep provider result writes with the dedicated provisioner role.

Set an explicit tenant wallet allowance and tenant creation budget in `native_wallet_scale_limits`, plus an active shared creation budget in `native_wallet_scale_provider_budgets`. The API checks current subscription access and workspace restrictions before admitting new work. The explicit wallet allowance is a capacity limit. Monthly active-wallet usage remains a separate billing measurement.

The bulk and legacy wallet APIs check the same workspace capacity under the organization lock before creating new records. One logical wallet occupies one slot across both networks. Live setup reservations, verified wallets and unresolved provider dispatches occupy slots. An expired setup with conclusive evidence of no provider execution can release its slot. An exact request replay returns the original records at capacity. For a workspace with an assigned wallet allowance, fresh legacy enrollment also requires a current allowance.

An approved commercial plan can include an explicit `provisioned_wallet_limit`. The paid term preserves that value in its immutable plan snapshot. Admission checks the lower of the current workspace allocation and eligible paid limit. Holder registration and fresh worker dispatch recheck the applicable limit. Renewal and grace use the verified payment history for the same workspace and environment. Revocation holds new provisioning and preserves original wallet records. Monthly active-wallet allowances continue to measure billable usage. Plan-specific provisioning values require explicit commercial configuration.

When staging advertises the wallet queue, the dashboard can submit an individual wallet through that queue. Azums keeps the browser-generated enrollment ID as the job ID so the same encrypted backup can restore the signing key. The dashboard retains the original provisioning mode when a response is lost, verifies the exact original holder challenge and tracks the job after submission. The business or customer holds their own signing credential. The deployment must apply the provisioner's limited plan-read grants with the matching API and worker build. Hosted acceptance still requires authorized provider execution.

The [optional staging override](../../infra/real/wallet-scale.staging.override.yaml) selects `azums-api browser-wallet-provisioner scale-serve` in the existing isolated service. Its staging reader, restricted writer and bounded approval are configured separately. The current operator approval accommodates up to 20 creations during its short validity window. Dispatch is recorded before the provider call. A crash or lost response moves the job into the original-result reconciliation path. Provider creation is independent of signing and funding.

When the original response provides an activity ID, the worker checks that activity directly. Otherwise it checks up to 1,000 paginated creation activities for the exact original and confirmed child. A result outside the search bound stays unresolved and requires separate evidence. [Turnkey activity query](https://docs.turnkey.com/api-reference/queries/list-activities)

The automatic native observer can use `AZUMS_NATIVE_OBSERVER_CONCURRENCY` (1–8), `AZUMS_NATIVE_OBSERVER_MAX_ATTEMPTS_PER_TICK` (1–128), and `AZUMS_NATIVE_OBSERVER_TIME_BUDGET_SECONDS` (1–50). Set all three for an opt-in profile. These caps apply per process and per account attempt, with multiple provider reads possible per account. Two networks yield 2,000 balance targets at 1,000 wallets. Hosted latency, provider capacity, and observation freshness require separate measured acceptance.

## Local storage acceptance

On 26 November 2026, native PostgreSQL 17 passed 179 checks, including existing schema 77 history preservation, holder and tenant binding, concurrent budget admission, original-dispatch uniqueness, and exact connection of both network accounts. Each scale cohort mixed business and customer ownership. [Source-bound PostgreSQL receipt](../../.local/rsg02/wallet-scale-storage-a133f29fae/result.json)

| Wallets | Resolved | Network accounts scheduled | Elapsed storage phases |
| ---: | ---: | ---: | ---: |
| 100 | 100 | 200 | 2.62 s |
| 500 | 500 | 1,000 | 13.71 s |
| 1,000 | 1,000 | 2,000 | 37.19 s |

These measurements cover local SQL admission, registration records, dispatch journal, resolution, and account persistence using synthetic provider evidence. They include SQL client overhead.

## Final application acceptance

The final Rust executable passed the 100-item authenticated batch and holder-proof test, concurrent idempotent replay, tenant rejection, balance lease safety, and the provider-emulator workflow. The emulator created one business-owned and one customer-owned wallet in the same tenant. The worker recovered a committed creation after a lost response, retained one dispatch per wallet, and verified four network accounts and the absence of platform signing authority.

The balance observer drained 200, 1,000, and 2,000 account records for the 100, 500, and 1,000-wallet cohorts, respectively. It recorded zero duplicates and zero due backlog at each tier. The 2,000-account run took 23.67 seconds across 16 batches with eight concurrent lanes and synthetic provider responses. Actual provider latency and hosted freshness remain unmeasured. [Final Rust application receipts](../../.local/wallet-scale-rust/20261126T053833Z-fcf80e10f4/result.json)

The API compile, 280 Rust unit tests, frontend TypeScript, generated OpenAPI and Axum routing parity, and the staging Compose model passed. This is local application acceptance. The hosted scale rollout and genuine Turnkey load acceptance remain open.

The 27 November workspace-capacity run passed all four PostgreSQL scenarios on the final Rust source. Under a 101-wallet capacity and independent 200-creation budgets, a 100-wallet batch left one slot. A live legacy enrollment reserved that slot, cancellation released it, and only one of two concurrent requests could claim it. The original batch remained replayable at capacity, with 101 total jobs and zero provider dispatches in the admission test. The restricted worker scenario separately connected two wallets using an isolated provider emulator. The observer scenario drained 200, 1,000 and 2,000 synthetic network accounts with zero due backlog or duplicate observations. [Final local result](../../.local/wallet-plan-capacity-rust/20261127T081505Z-70fc447ab8/result.json)

The follow-up run passed all five scenarios with the subscription limit and dashboard queue on the same source. A 101-wallet paid limit bound an otherwise 200-wallet workspace, admitted only one last-slot request, preserved the original replay and held fresh admission after reversal. A separate dashboard workspace created two distinct setup records with their original browser enrollment IDs. An MFA-verified admin could neither read nor complete the owner's setup. The owner recovered the original submission and the quota denied a third setup. The commercial fixture covered paid terms, renewal, grace, reversal and isolation. The restricted worker connected two wallets against the local provider emulator. The compiled identity suite passed 131 tests, and the frontend build, typecheck and contract generation checks passed. The frontend suite passed 188 tests, with 16 skipped. The evidence records zero real provider requests and successful fixture cleanup. [Source-bound PostgreSQL run](../../.local/wallet-plan-queue-rust/20261127T112251Z-fdddcf0911/result.json)

M34 Wallets pagination passed all five PostgreSQL stages, with a Rust HTTP regression covering 201 accounts on two pages, same-timestamp ordering, malformed parameters and foreign-workspace cursor rejection. The final Rust suite passed 132 tests. The 30 focused wallet frontend tests, TypeScript, API contract generation checks and isolated frontend build passed. The PostgreSQL run verified fixture cleanup and recorded zero real provider requests. [M34 wallet acceptance](../launch/SERVICE-BY-SERVICE-ACCEPTANCE.md#service-01-azums-wallets) · [Source-bound PostgreSQL run](../../.local/wallet-launch-postgres/20261127T125021Z-073454079e/result.json)

Windows local reproduction uses the installed PostgreSQL 17 tools and the project's offline Rust dependencies.

```powershell
python -B tools/check_wallet_scale_storage.py --execute
cargo test -p azums-identity -p azums-providers --lib --locked --offline -j 1 --no-run
python -B tools/check_wallet_scale_rust.py --execute --test-binary <identity-test-executable>
```

Use the identity test executable path printed by Cargo. The runners create disposable loopback databases and retain the test logs and receipts under `.local`.
