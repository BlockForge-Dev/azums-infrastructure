# M32 local recovery and operational handoff

Scope: local/sandbox fixture environments only. The running product remains M30. A paid Hostinger VPS, Cloudflare account and Zoho account do not establish a deployed or supported production service.

## Before a local operation

Read the exact active [release binding](../../../evidence/v2/m32/release.json). Verify expected image, environment, migration checksums, current running service inventory and intended task-owned paths. Keep existing archives and images. Notify the person using the local console through the current work session before a drill; no external communication is automated.

The restore command accepts only private bundles under `.local/m32`. Use a bundle created by this repository's own snapshot tool with a known manifest/dump commitment. Do not restore arbitrary third-party PostgreSQL archives. Restored SQL runs only inside an isolated task-owned database, but SQL archives are executable database input.

## Halt and interruption recovery

Run `quarantine` and retain its exact ID. If it fails before acknowledgement, inspect `.local/m32/quarantine-<environment>.json` and the five original producer states. `STOPPING` means a partial halt; do not declare the environment safe. The API/database must remain running for reads. A stale `.lock` means an operation may still own the scope: verify the recorded process has ended before removing only that exact task-owned lock. Never automatically break a lock, steal another operation or call `down -v`.

Resume only the same quarantine ID after confirming no image change and understanding queued work. A stale/foreign ID is rejected. The drill's `finally` restores original producers even after a backup failure; this convenience is specific to a test owned by that drill. During a real incident, keep quarantine in place until an authorized operator explicitly resumes it. Quarantine stops future fixture producer effects after acknowledgement; API metadata writes and effects already in flight are outside that guarantee.

Do not retry an uncertain payout, clear a hold, manufacture failure, reuse a deposit allocation or reissue a burn to make recovery appear complete. Use the original payout/recovery identity and preserve unknown outcomes. Administrative incident closure does not settle money.

## Backup inventory

The private bundle contains a PostgreSQL custom dump, per-table snapshot fingerprints, signer journal, identity encryption root, database/environment secrets, provider/customer-transport and company/receipt key purposes. Customer helper private keys are intentionally excluded: they belong to the external customer side, not Azums service recovery. Preserve their independent owner-controlled recovery process separately.

All service-side roots are necessary for restoration. Public keys alone cannot replace private issuer roots, and a restored database without its identity key cannot decrypt existing secrets. Backups in this local slice are unencrypted and on the same machine. Encrypted offsite custody, access logging, retention, key rotation/recovery approval, host compromise drills and WAL/PITR remain open production requirements. Never attach a bundle, dump, secret or private journal to a support request or commit it.

## Restore and compatible activation

Restores use unique `azums-m32-restore-<id>` containers and `azums_m32_restore_<id>` volumes labeled for the drill. No source volume is mounted into the restore. Database host authentication is trusted only inside its `--network none` namespace; no port is published. API test containers share only that isolated namespace and bind loopback. No worker, lab or indexer starts on restored state. Signer recovery uses a separate isolated process and copied journal/keys.

Verify every table count/content digest and all applied SQL checksums before testing application reads. An old binary that lacks migration25 must fail; never edit `_sqlx_migrations`, normalize applied SQL, execute a destructive downgrade or point it at an active database. Return to a known compatible image and compare retained state before restoring access. Migration rollback and application rollback are different operations.

The drill leaves restored resources stopped and their volumes/private artifacts retained. Any later cleanup must identify exact task labels, resolve paths, confirm evidence retention and avoid original projects. No automatic recursive deletion or volume destruction is provided.

## Alert triage and customer support

| Alert | First investigation | Preserve |
| --- | --- | --- |
| Stuck order | Original order, expiry/finality/source stream, pending mismatch and worker heartbeat | Original quote, token identity, deposit/event history; no invented payment |
| Sponsor overrun | Per-chain current-day held/consumed/spent obligations and latest policy; distinguish a lowered cap from new spend | Lamports/wei, company fee identity, signed/unknown liabilities |
| Sweep failure | Original plan, treasury proof, deposit allocation and linked payout/recovery case | Bound destination, hold and dispatch identity; no blind new sweep |
| Webhook DLQ | Endpoint authority, response class and retained event/receiver inbox | Original event/body/ID; replay only through existing deduplication contract |
| Provider outage | Fixture health/process state, last observation and retained source disagreement | Original source/finality evidence; outage cannot prove financial failure |
| Invoice mismatch | Exact document digest, canonical usage/source IDs, credits and balanced journal | Immutable price/tax snapshots, original collection attempt/callback; no customer principal |

Record OPEN, acknowledge with the current incident revision, investigate canonical state, then resolve the operational condition. Use existing M30 support consent for any export: no staff impersonation, attachments, private keys or automatic external email. Provide only attributable facts and the next update time through an approved customer channel once actual responder/channel ownership exists. This slice does not send messages or promise an SLA.

## Hosted preparation gates

For the self-managed VPS, verify restricted ingress, TLS/origin configuration, separate secrets, non-public database/provider services, isolated environments, supervised processes, durable logs, encrypted offsite backups and measured restore. Configure real RPC redundancy with exact chain/asset/provider identities, disagreement/finality handling and failure drills. Provider failover must never transform absence into failure or broadcast a second economic instruction.

Assign and test an actual primary/backup responder, paging/escalation, incident status channel, customer support access/consent and measurable recovery objectives. Add a persistent server-enforced financial-write/dispatch fence that survives process restarts and independent review. M31 signed security assessment, native/provider/finance/legal acceptance and the final release certificate remain prerequisites for live activation. None is approved by this local operational packet.
