# V2 M32 — Local operational recovery preparation

Status: LOCAL OPERATIONAL RECOVERY PREPARATION VERIFIED. Hosted SRE, provider redundancy, PITR, real responder coverage, a global application financial-write gate and full M32 remain open.

The V2 roadmap requires measured restore/deploy rollback without lost canonical financial events, alerts for six failure classes with an actual operator response, and an emergency stop that preserves financial evidence and recovery access. This slice adds executable local operations tooling and isolated restore/activation drills against the frozen M30 fixture runtime. No Rust binary, API contract, SQL migration or active volume is replaced. Earlier acceptance gates, including M31 independent assessment, remain open.

## Operational commands

```powershell
python tools/operations_m32.py observe --environment local
python tools/operations_m32.py quarantine --environment local
python tools/operations_m32.py backup --environment local
python tools/operations_m32.py resume --environment local --quarantine-id <exact-returned-id>
python tools/operations_m32.py restore --environment local --backup-directory .local/m32/<backup-directory>
```

Commands support only the existing `local` and `sandbox` environments. No remote host, arbitrary Docker project, paid provider, production credentials or notification destination is accepted. Operations use per-environment exclusive files; an interrupted operation leaves a state/lock requiring inspection, rather than silently stealing ownership. Resume checks the exact quarantine identity and unchanged image before starting the original producers. No command deletes a Docker volume or current database.

Use the [runbook](runbook.md) for interruption recovery, private artifact handling, restore isolation and host preparation. [Operational acceptance](acceptance.json) records open gates and unassigned actual responder coverage.

## Dispatch quarantine

The local quarantine stops both workers, the indexer, fixture chain lab and protocol signer, then acknowledges only after all five are stopped and the API/database remain running. It does not rewrite balances, clear reservations, mark unknown outcomes failed or change original dispatch identities. An already in-flight effect cannot be recalled; retain uncertainty and reconcile its original identity. Readiness may return 503 because worker heartbeats age out, while authenticated financial/recovery reads remain available.

**This is a local fixture dispatch quarantine. API financial metadata writes remain possible.** It is not a server-enforced global financial-write gate, a durable startup fence, native signer halt certification or production kill-switch acceptance. The roadmap's full criterion 102 remains open. New signed fixture admissions can queue, but cannot reach a stopped worker/provider; resuming producers may process them under existing authority, expiry and recovery rules.

## Consistent private backup and isolated restore

The backup exports a PostgreSQL repeatable-read snapshot, computes each public table's complete row-content hash/count in that same snapshot, and runs `pg_dump --snapshot` while the exporter remains open. It captures identity encryption roots, environment bootstrap/transport keys, four protocol private/public key purposes and the stopped signer journal. Database archives alone cannot restore these authorities. Complete required-file and digest validation rejects missing or altered members.

Private payloads stay under ignored `.local/m32`; no dump, signing key, secret or raw journal is committed. These local fixture copies are **unencrypted**, on the same machine and without PITR. They are not production backup custody or offsite disaster recovery. The public evidence includes only counts, digests, snapshot time, task-owned paths and measured drill timings.

Restore always creates a fresh task-named PostgreSQL container and volume, refuses an existing destination, uses `--network none`, and publishes no ports. It restores in one transaction and compares all table counts and full typed row hashes to the exported snapshot; all 25 SQLx checksums must match unchanged migration bytes. Original volumes and archives remain intact. Failed drill resources are stopped and retained for inspection.

The application rehearsal starts the compatible M30 API against that isolated database, stops it, attempts an M29 image that lacks migration25 and must fail, then returns to the compatible M30 image. Complete restored table fingerprints must remain unchanged before authenticated reads. A restored session then reads the original unknown payout and recovery case, retaining its hold and single dispatch identity. Separate isolated signer startup loads the restored journal and all four key purposes without rewrite. No restored worker, lab or indexer starts, so the copy cannot replay financial work or issue external callbacks.

This measures local snapshot restoration and isolated activation/read recovery. It does not prove production deploy rollback, clean reproducible image build, offsite restore, WAL/PITR, actual chain/provider continuity or production RPO/RTO. Zero lost rows means all rows visible in the exported snapshot match; it does not cover writes committed after the snapshot or a whole-host failure.

## Alerts and support operations

The read-only monitor uses six explicit classes: expired/stalled orders, current-day modeled company fee liabilities above the latest budget, failed/unknown sweep payouts, dead-letter/blocked webhook deliveries, fixture provider health outage, and immutable invoice/credit/journal inconsistency. SOL lamports and ETH wei are checked separately before summing the number of overrun tenants. These checks do not certify real balances, native fees, RPC quorum or PSP correctness.

The incident CLI appends OPEN → ACKNOWLEDGE → RESOLVE events under a lock, with revision fencing and hash-linked records. Actor labels are local declarations. Hash chaining detects edits relative to retained records; it is unsigned and cannot prevent a privileged host from recomputing or truncating history. Synthetic acknowledgements exercise the workflow and never establish an actual responder or SLA. No message is sent, external ticket opened, staff session created or support consent bypassed.

```powershell
python tools/operations_m32.py incident --code webhook_dlq --transition OPEN --expected-revision 0 --actor fixture_operator
python tools/operations_m32.py incident --code webhook_dlq --transition ACKNOWLEDGE --expected-revision 1 --actor fixture_operator
```

Acknowledgement records attention only; it cannot resolve financial uncertainty. Resolve an operational incident only after checking current canonical state and recording the underlying investigation. A production rota, pager, escalation owner, customer incident channel and actual operator response remain unverified.

## Validation

```powershell
python tools/check_v2_m32_operations.py
python tools/check_v2_m32.py
python tools/check_v2_m32_signer_ready.py
```

The offline suite checks six synthetic alert classes, scripted incident acknowledgement/revision boundaries, path confinement, required-key loss, byte tampering exclusive locks and read-only configuration reuse. A separate probe confirms restored signer HTTP readiness without sending any signing request. The integration drill uses a new synthetic tenant, briefly quarantines local fixture producers, captures a consistent private backup, restores all original producers in `finally`, and performs the isolated recovery/activation checks. Actual restore evidence and final source/tag binding are retained under `evidence/v2/m32`; earlier evidence remains unchanged.

## Observed local validation

All **7 integration drill groups**, **19 offline operation tests** and the separate restored-signer HTTP readiness probe pass. The isolated database restored **119 tables / 354,078 rows**, with zero rows missing from the exported snapshot and matching full row-content hashes. Database restoration plus verification took **93.374 seconds** locally. The incompatible-image rejection / compatible API return / authenticated read rehearsal took **28.000 seconds** separately. These timings are local measurements of the stated phases, not production recovery objectives.

The copied identity root restored an existing authenticated session; its unknown payout retained its source hold and single dispatch identity. Four service-side protocol key purposes and the retained signer journal loaded; the isolated signer served HTTP 200 readiness without a signing request or journal rewrite. Original local producers resumed; both original environments retain fourteen running services, 25 exact applied migrations each and unchanged runtime inputs. The 84 Rust tests remain inherited M30 evidence; no Rust rerun or application deployment is claimed.

Evidence: [drill checks](../../../evidence/v2/m32/drill-checks.json), [offline tests](../../../evidence/v2/m32/tool-checks.json), [signer readiness](../../../evidence/v2/m32/signer-readiness.json), [environment checks](../../../evidence/v2/m32/environment-checks.json), [credential checks](../../../evidence/v2/m32/credential-checks.json) and [separate source binding](../../../evidence/v2/m32/release.json). Local annotated tag: `v2-m32-operations-preparation-local-v0.1.0`. No remote publication, actual operator response or full M32 acceptance is implied.

Next engineering milestone: **M33 — pilot/customer benchmark preparation**. Actual companies, customer acceptance and pricing feedback cannot be substituted with synthetic users.
