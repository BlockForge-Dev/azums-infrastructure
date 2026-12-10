# RSG-02 execution report

RSG-02 is in progress. RSG-01 remains accepted for its executed LOCAL scope. Genuine provider acceptance and hosted reliability have not been established by this run. No deployment, remote Git push, VPS session, provider-account request, wallet creation, signing or money movement has occurred.

## Source and evidence

- Accepted application source: `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0`, 829 files; Git base `1e011868d8198afb5e3aa5072ab49f6204822e16`.
- Local checkpoint: `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`, 849 files; archived Git bytes verified. Bundle SHA-256 `93143743cb94d561ea7b7ba36009db6f0417fb59d18db8ae4d89ea7b563cb417`.
- Packaging content fingerprint: `4b687e40936fc75b9a96be8fc4ad6e4331ae9e8076ef2619979bc766e6624596`. Eleven embedded legacy assets supplement the accepted manifest; SDK outputs were already covered. The checkpoint adds packaging controls, without changing the accepted financial source.
- Candidate commands, test results, image identities, archive digests, failures and resource limits: [release manifest](release-manifest.json). An image ID is a local image identity; no published registry digest is claimed.
- Preserved acceptance: [sealed RSG-01 packet](../../evidence/reliability/RSG-01/2026-11-21/56d13ddd2f251780/README.md).

Environment: Windows local workspace, Docker Desktop Linux/amd64 build, PostgreSQL 17 for isolated checks; existing Hostinger hardware is founder-reported and not remeasured. System operation: `RSG02-RC-40eb75a2baa1`; no external financial operation IDs. Provider credits and real funds consumed: zero. Public build dependencies may be downloaded; these are separate from provider-account traffic. Local CPU, disk, build duration and test results are recorded in the release manifest.

## Progress and remaining gates

1. Executed local release preparation: PASS (14 checks). Exact Git archival fixed a Windows line-ending conversion in an earlier discarded candidate. Both Linux/amd64 OCI images are built and independently verified. The financial application source is unchanged. Milestone 1 remains CONDITIONAL for actual hosted baseline/older-image rollback compatibility; a local restart does not certify that external prerequisite.
2. Local adapter/configuration audit: completed to the extent possible without external actions. Actual account permissions, quota, credit expiry and present connectivity remain unverified. See [provider matrix](PROVIDER-ACCEPTANCE-MATRIX.md).
3. Milestones 3–11: genuine network, ownership, testnet financial, screening, hosted, billing, webhook, design-partner and operational acceptance remain NOT TESTED or BLOCKED. Local simulations do not satisfy these gates.

The next reviewable action is [one read-only Hostinger inventory](EXTERNAL-READONLY-APPROVAL.md). RSG-02 explicitly requires corresponding external-action approval. This scope does not authorize deployment, changes to production, paid requests, creation or signing. Subsequent financial tests need separately frozen operation identities, customer authority and numeric budgets.

## Separate acceptance verdicts

| Area | Verdict | Reason |
| --- | --- | --- |
| Alchemy/Solana | NOT TESTED | Local staging credential configuration exists; fresh bounded RPC/subscription/network evidence pending. |
| Alchemy/Base | NOT TESTED | Same; no fresh Base chain/contract/finality evidence. |
| Turnkey real ownership | NOT TESTED | Customer device proof and fresh guarded provider creation not executed. |
| Turnkey real signing policy | NOT TESTED | Negative/positive provider tests and revocation proof pending. |
| Solana testnet financial workflows | NOT TESTED | No genuine testnet deposits, payouts or recovery in this run. |
| Base testnet financial workflows | NOT TESTED | No genuine testnet deposits, payouts or recovery in this run. |
| AnChain screening | BLOCKED | No local credential; account credits/expiry/coverage unknown; current adapter cannot attest Base/testnet or sanctions clearance. |
| CCTP | NOT TESTED | Documentation reviewed; no on-chain deployment checks or burn/attestation/mint acceptance. |
| Paystack test billing | NOT TESTED | Local test credential exists; original references and complete provider lifecycle need reconciliation/acceptance. |
| External HTTPS webhooks | NOT TESTED | Existing local TLS tests are separate; no deployed receiver or external round trip. |
| Hostinger reliability | NOT TESTED | Existing host not accessed; deployment is unapproved. |
| Hosted financial scalability | NOT TESTED | Local throughput is not VPS capacity. |
| Security/operations | BLOCKED | Restricted admin ingress, offsite restore, operational and independent reviews pending. |
| Design-partner sandbox | BLOCKED | Hosted prerequisites and authorized partner identity/feedback absent. |
| Production | BLOCKED | Mandatory financial, provider, security, commercial and legal prerequisites remain. |

## Executed local results

- Rust: 275 tests passed on Linux and 275 on Windows. These are the same suite on two platforms, not 550 distinct cases. Windows reused the original cache only after all 840 accepted application/embedded inputs matched the image checkpoint. Normal API/worker feature checks passed; `local-lab` transport is excluded.
- Frontend: TypeScript, production build, SDK typecheck and lint passed. All 165 unique frontend cases passed across the full suite (164 passes and one missing-fixture failure) plus the successful targeted correction; zero skipped cases. Nineteen retained Fast Refresh warnings, zero lint errors. No application change was needed.
- Runtime: website, customer application and admin sign-in shell returned valid compiled HTML/assets in a network-disabled Linux container; presentation Host/method/API boundaries and CSP were checked. This does not prove public admin ingress restriction.
- Database: representative prefix 40 → 66 and accepted synthetic backup restore/restart passed. Scenario timings in the manifest include fixture preparation and container startups, rather than isolated SQL timing or production RTO. All 214 tables matched the original backup before explicitly initializing the disposable clone's empty environment binding. All 214 then remained identical across API startups/restarts. Historical user-record decryption, customer login and older hosted-image rollback are not verified by this check.
- Fixture startup was rejected; legacy fixture HTTP routes were unavailable in staging. Known provider-secret exposure check passed for 188 compiled/embedded files, including the actual optimized API binary. It is not an independent security audit.
- Backend OCI SHA-256: `26288ef45d570d62d07063e967f40198362f328c5d43f22bea2d5ffba04f85d0`; frontend OCI SHA-256: `125becaff5ce82b392e1e7ce5ba17e126c819431a53426985d402771bfb866b1`. These are local archives, not published registry artifacts.

Known failures/limitations: earlier checkpoint line-ending conversion; missing retained test fixture/wire inputs in initial preflight; wrong Windows linker environment; a 20-minute isolated Windows compile timeout; initial 40-minute Linux build deadline; Docker archive-export timeouts; PostgreSQL bootstrap readiness race in the test harness. Corrected results and original failures are retained. Direct OCI export succeeded. About 1.11 GB of regenerable debug symbols/incomplete compiler cache was removed after compiler processes stopped; source, executables, financial data, backups and evidence were preserved.

Dependency versions match the accepted Bun lock, but installed transitive package integrity was not independently reinstalled. Private local regression vectors are hash-bound and retained locally; reproducing those tests elsewhere requires authorized copies or fresh isolated generation. Legacy non-financial fixture code remains linked, although standalone simulators and the development provider transport are excluded and staging guards reject fixture execution. No claim of complete legacy-code elimination, bit-for-bit cross-host reproducibility, mainnet readiness or full RSG-02 completion is made.
