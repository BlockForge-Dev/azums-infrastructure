# M34 rollout with the isolated rehearsal cleanup fix

Packet `37868c05…f1d8` stopped in the isolated network rehearsal. The exact failure was `IP_LINK_CLEANUP` with `ENODEV` after a temporary veth disappeared between inventory and deletion. The first pinned session closed before staging maintenance, backup, or service changes. Provider requests were zero. [Closed attempt receipt](../../.local/wallet-launch-candidate/staging-rollout/watchdog-safe-cutover/rollout-run-37868c0528b9d7ed9d64058191c031f934fc8e80cfa13dc1dbb8eee2a786f1d8/result.json)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `8c8fde4a9c86bf0061aa114e5528feab4833785ca204b63a33f5cc8454770a4d` |
| Closed rehearsal hold | `3cd67d917ec840af666045bf20140094786432effc6bda30555bd8ebee9ae965` |
| Corrected rehearsal | `4c9c87ac84dc66eefc79b49d33137ff61351dbf6462b84e1f8ea1dca9f2ef45a` |
| Local native cleanup proof | `edd5ff6ddfc602610c415bf4a1a351460b6c992757d5bce53d169ae7e04a0872` |
| Unchanged watchdog-aware staging controller | `4f2ada596b23ca62b3711d5f95bfdaf5bc5c0407e30adeafd3202554d9d1d675` |
| Exact PostgreSQL fixture result | `360de49c2481f531e1a2bcb470bdde36479154bc461ec8c56102a4ffbbda841f` |

The corrected rehearsal allows the known veth race only after verifying the private namespace and confirming that the interface is absent in a fresh inventory. It still verifies that every child process stopped and that only loopback and no default route remain. Eight focused tests passed. A disposable local WSL kernel test forced the real `ENODEV` condition and verified cleanup. That test covered the cleanup path. The full nftables rehearsal remains a gate on Hostinger. [Local native receipt](../../.local/wallet-launch-candidate/staging-rollout/watchdog-rehearsal-retry/local-native-cleanup-result.json)

The staging actions use the same reviewed watchdog-aware controller, API and Lovable images, same schema 79, the same four read-only grants and the existing data preservation checks. Limits are up to three pinned Hostinger SSH sessions in 45 minutes and at most 15 minutes of staging maintenance. The first session must pass the corrected isolated rehearsal and the live watchdog preflight before starting maintenance. It may export one actual staging database backup of up to 256 MiB to encrypted private Windows storage. The backup may contain staging personal and financial records. Installation is gated on a successful private restore.

On failure, the staging controller verifies the original services and grants before restoring traffic. No provider calls, wallet creations, funds, migrations, production changes or source push are included. Expected additional provider spend is US$0. The ordinary two-wallet pilot is a separate staging acceptance step. [Existing safeguards](WALLET-M34-WATCHDOG-SAFE-ROLLOUT-APPROVAL.md) · [Sealed retry packet](../../.local/wallet-launch-candidate/staging-rollout/watchdog-rehearsal-retry/deployment-packet.json)

Approval response `Approve the M34 rollout with the rehearsal cleanup fix`.
