# V2 M31 — Security assessment preparation

Status: LOCAL SECURITY REVIEW PREPARATION VERIFIED. Independent assessment, remediation acceptance and full M31 remain open.

The governing V2 roadmap requires an independent assessment of signing, key custody boundaries, wallet provisioning, deposit attribution, company fee keys, Base paymaster, treasury delegation, checkout and financial state. Its criteria 97–99 require critical findings resolved, high risks formally treated/accepted, six classes of end-to-end attack to fail safely, and a signed report naming exactly the tested chain/asset/provider combinations. Internal fixture tests cannot satisfy these independent or native acceptance requirements.

This milestone adds an executable adversarial harness, an exact review scope and an offline assessor packet with a standalone integrity verifier. It assesses the retained M30 runtime; no Rust application, API contract, SDK, container deployment, financial state machine or applied migration is changed. The running application continues to identify itself as V2 M30. Migrations 1–25 and both persistent environments are preserved.

## Reproduce the internal attacks

```powershell
python tools/check_v2_m31.py
python tools/check_v2_m31_review.py
```

The attack runner requires the exact recorded M30 image on both loopback fixture stacks, Node, the existing Python/jsonschema tooling and Docker access. It fails before admitting tests against a different runtime. It creates fresh synthetic owner/foreign/sandbox tenants and protocol customer helpers under ignored `.local`; no actual chain, provider or production keys are used. It does not stop workers, install triggers, mutate financial tables, delete data or broadcast transactions. Reads of retained PostgreSQL records establish actual local dispatch counts. Normal fixture/API writes and unfinished unsigned fee reservations remain auditable and may expire under existing rules.

Fourteen check groups cover:

| Attack class | Local invariant and scope |
| --- | --- |
| Attacker sweep | Both treasury proof networks and all three asset proposals reject forged ownership, cross-tenant access and destination substitution; original plans remain unchanged and no attacker payout exists. |
| Wrong token | Solana USDC, Solana USDT and Base USDC reject wrong asset/network, token identifier and version at API and protocol signer; zero dispatch before valid approval. |
| Signer bypass | Each asset rejects forged customer/provider signatures, beneficiary/amount/environment edits and foreign-tenant/environment replay before dispatch. |
| Double payout | Twelve simultaneous signed HTTP deliveries per asset retain exactly one dispatch and one modeled chain record. This is fixture evidence, not on-chain settlement. |
| Gas draining | Eight competing approvals per chain admit two liabilities and deny six under an exact shared fee cap. SOL lamports and ETH wei remain separate; replacing a policy cannot refund retained liabilities. No customer signature means no dispatch. |
| Invoice overcharge | Ten thousand canonical event replays create no extra usage, amount/production overrides fail, excessive credit fails, immutable invoice bytes remain unchanged and independently calculated minor units/journals balance. |

An additional key-boundary group inspects ten non-signer service mounts across the environments and checks signer database separation. Mount inspection cannot prove certified provider key custody, host isolation or HSM policy enforcement. The Node protocol verifier is a second implementation of a development envelope; it is not an independent assessor.

## Prepare the offline review

After committing the preparation source and its attack/tool evidence, build from its full commit SHA:

```powershell
python tools/security_review.py build --source <full-source-commit> --output evidence/v2/m31/review-packet.zip
python tools/security_review.py verify evidence/v2/m31/review-packet.zip --expected-sha256 <sha256-from-separate-release-record>
```

The builder requires a new output path and reads selected files from Git, never `.local`, customer secrets, database archives or a working-tree directory walk. The packet contains committed Rust/app/SDK/migration/infra/CI/tool/contract sources, this review plan and threat model, the M30 source/test/release records and M31 test evidence. It verifies all 153 tested runtime inputs and the two additional Docker recipes against the M30 committed Git manifest before packaging. Source text follows committed Git LF bytes; the baseline JSON capture may have CRLF checkout bytes, explicitly accepted as a text-only equivalent. SQL, signatures, ZIP and original downloads retain their existing exact-byte contracts.

ZIP entry names, timestamps and order are fixed. SHA-256 and sizes bind every file. Verification requires a separately obtained expected packet digest, reads entries without extracting, and rejects traversal, duplicates/case aliases, links, private paths, excessive sizes, missing/extra files, altered source, incomplete attack coverage and changed certification claims. A changed packet with its digest supplied by the same attacker is not authenticated. The release binding is unsigned local evidence; obtain its expected digest over a trusted channel before external use.

Retained local Docker images and database archives are not distributed in the packet. Build recipes and prior cache/source evidence do not guarantee a byte-identical clean rebuild. An assessor must obtain the expected image through a trusted channel or record and assess a distinct rebuilt image.

The tool always returns `live_authorization=false`, `signed_report_verified=false` and `full_m31_done=false`. It does not verify a reviewer's identity or signature, accept risk, or ingest external approval. An assessor can independently audit the source and perform the [review protocol](assessment-protocol.md); actual signed reports and risk acceptance require separately verified authority and remain open.

The local source and packet binding are recorded separately under annotated tag `v2-m31-review-preparation-local-v0.1.0`; no remote publication is implied. See the [release binding](../../../evidence/v2/m31/release.json) for the source commit and the expected packet digest. CI is configured to run the offline packet tests; the frozen-image attack suite is reproduced locally, and no hosted CI run is claimed.

## Observed validation

All **14 internal attack groups** and **24 offline packet tests** pass. The latter include traversal, duplicates/case aliases, symlinks, bounded decompression, rehashed source tampering, stale evidence, incomplete asset/attack coverage and false independent/live/risk claims. The final runner digest is bound to its observations; tool digests bind the packet tests.

All 153 previously tested runtime inputs plus two Docker recipes remain byte-identical to the M30 record. Fourteen services are running and both databases retain 25 exact Git/working-tree/database migration checksums. The 84 Rust tests are inherited M30 evidence; no Rust change or rerun is claimed. Pattern and captured text/raw-binary credential scans cover the preparation artifacts, including new synthetic test credentials and protocol keys. Hosted CI execution, a clean external image rebuild and independent review remain unverified.

Evidence: [attack results](../../../evidence/v2/m31/attack-checks.json), [packet tests](../../../evidence/v2/m31/tool-checks.json), [environment checks](../../../evidence/v2/m31/environment-checks.json), [credential scans](../../../evidence/v2/m31/credential-checks.json), [packet verification](../../../evidence/v2/m31/packet-verification.json) and [release binding](../../../evidence/v2/m31/release.json).

## Scope and findings

[Exact review target](review-target.json) names the source/image, official registry token identifiers, asset versions and `fixture_strict` profile for three development lanes. Network names containing `mainnet` are registry identities, not evidence of mainnet connectivity. Native signing, RPC transport, Base smart-account/paymaster and restricted sweep delegation are uncertified. Both USDC CCTP directions require separate external coverage; USDT is excluded from CCTP.

[Threat model](threat-model.md) maps assets, principals, trust boundaries and failure invariants to implementation and test evidence. [Findings register](findings.json) records `NOT_INDEPENDENTLY_ASSESSED`, with critical/high counts **unknown**, zero imported findings and zero risk acceptances. An empty register does not mean zero vulnerabilities. Eight explicit certification blockers remain open; these are known missing acceptance evidence, not invented vulnerability findings. No application remediation is claimed by this preparation slice.

The independent report must bind exact source/image/scope, testing dates, methodology, exclusions, severity rationales, reproduction material, remediation commits and assessor retest. The founder cannot silently replace external review with the local PASS records. Critical findings block the proposed live path; high risks require treatment and explicit authorized acceptance. No live path is enabled by this tool or packet.

Next engineering milestone: **M32 — SRE, provider redundancy, backup/restore and customer support preparation**. Production tenants, actual responder coverage, hosted drills and real RPO/RTO remain gated separately.
