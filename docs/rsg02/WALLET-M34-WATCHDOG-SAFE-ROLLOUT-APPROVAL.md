# M34 staging rollout with verified watchdog heartbeats

The last staging release was held before the gate reopened because its full database projection differed from the backup. The original services were restored. The wallet expiry watchdog is the strongest identified source of concurrent appends. The exact failed comparison was not retained. [Prior staging result](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `37868c0528b9d7ed9d64058191c031f934fc8e80cfa13dc1dbb8eee2a786f1d8` |
| Latest verified staging rollback | `f7705a025bcf711ef94837f0c0360027350105bd7c6f305ccdd568000813bf25` |
| Exact PostgreSQL fixture result | `360de49c2481f531e1a2bcb470bdde36479154bc461ec8c56102a4ffbbda841f` |
| Watchdog database comparison | `11a235503d75a423c62192b228dd93a4a19ae2b9f9d53d15253a93f8594638ad` |
| Watchdog source and journal verification | `0d1ca37d1b5f277d4abc0e1c4cb65aa6ca3afddef34eab168b77e842a6b01867` |
| Successor Hostinger controller | `4f2ada596b23ca62b3711d5f95bfdaf5bc5c0407e30adeafd3202554d9d1d675` |

## What was implemented

- The rollout verifies a recent actual database heartbeat against the installed watchdog and its journal before entering maintenance. Missing, incompatible or ambiguous metadata holds the rollout at that point. Actual Hostinger journal compatibility is still unverified.
- The quiesced baseline binds a PostgreSQL timestamp to the complete projection. Export, the private isolated restore and both pre-start comparisons still require exact equality. The after-start comparison requires the original heartbeat rows and every other relation, sequence and schema projection to match exactly.
- A newly appended heartbeat is eligible only with the expected table, timestamp default, primary key and enabled append-only trigger. Each new heartbeat must match a distinct root-owned invocation of the verified staging watchdog that reported zero closures and zero provider requests. Ambiguity, a historical change, an unrelated change or a modified watchdog definition holds the release.
- Candidate acceptance and post-install rollback success each bind a durable preservation record before the HTTP gate reopens. If a real difference persists, recovery restores and verifies the original service configuration and reports a hold. The expiry watchdog remains active throughout.

The exact schema 79 database adapter passed 13 checks on PostgreSQL 17.9 with frozen synthetic migrations. The 29 successor unit tests passed, including origin, pre-maintenance, install, and rollback checks. The 26 existing fence and rollout tests passed. This is local verification. The installed application and Lovable release images are the previously reviewed images. [Database receipt](../../.local/wallet-launch-candidate/staging-rollout/watchdog-safe-cutover/local-postgres-result.json) · [Sealed rollout packet](../../.local/wallet-launch-candidate/staging-rollout/watchdog-safe-cutover/deployment-packet.json)

## Staging execution scope

Up to three pinned Hostinger SSH sessions may run within 45 minutes. The first repeats the synthetic Linux traffic rehearsal, reads the exact staging baseline, and verifies the live watchdog metadata before any maintenance. If these checks pass, the 15-minute maintenance watchdog protects staging while the temporary job-owned IPv4 traffic rules hold ordinary staging API traffic and preserve the private readiness probe.

The controller can export one encrypted backup of up to 256 MiB of actual staging database data to private Windows storage. The backup may contain personal and financial records. The Windows restore must pass before the second session can apply the same four read-only column grants and replace the schema 79 staging API and two Lovable services. The third session is reserved for terminal readback if needed.

The original services and grants are restored on failure. The original deployment has priority if a private data comparison cannot be completed. The scope excludes production changes, automatic replay, migrations, staging database restore, provider requests, wallet creation, signing, funding and Git publication. Expected additional provider spend is US$0. Provider acceptance remains a separate operation.

Approval response `Approve the M34 watchdog-safe staging rollout`.
