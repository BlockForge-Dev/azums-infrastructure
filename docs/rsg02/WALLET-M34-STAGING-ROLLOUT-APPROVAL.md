# M34 Wallets staging deployment approval

This rollout installs the verified M34 Rust API and Lovable dashboard on the existing Hostinger staging schema 79. New wallet creation and financial execution remain closed. The release retains the original Compose files for rollback. [Rollout plan](WALLET-M34-STAGING-ROLLOUT-PLAN.md) · [Live baseline](WALLET-M34-STAGING-PREFLIGHT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `ae55faa06abd07fcb1c22a7e8d4871a5c98debd465bbc4677076504c0507c0ba` |
| Frozen source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Passed staging baseline | `83dc8e8dcb7d2c0f78f1a7b09c63403691cab60f71564f981cd72e2969d5a2e6` |
| Disposable encrypted backup and restore proof | `07b30a04041b38c8581e649d65d6f3828d9bf21cdc78a5bc09145e135e284032` |
| Disposable grant and rollback proof | `a4ac26127b96348d469414dd372948e1e815380a78c0412563761f1c02f23cef` |

The scope permits at most three pinned SSH connections over 45 minutes and a 15-minute staging maintenance window. Expected additional provider spend is US$0.

1. Recheck the exact staging baseline and verify the original and candidate service specs. Record only container identity and state checks for preserved services, including production fingerprints used to verify no changes. Arm the independent maintenance watchdog before pausing the staging API.
2. Stream one actual staging database backup, capped at 256 MiB, through SSH to this Windows account. The archive can contain staging personal and financial records. Encrypt it as it arrives, protect the archive key with Windows DPAPI CurrentUser, and retain the archive and restore receipt in a private local directory. Restore only into a disposable local PostgreSQL cluster, compare all 79 journal entries, durable rows and sequence state, and remove the temporary restore. A failed or unverified backup blocks installation.
3. Apply only the four column-level `SELECT` grants in the plan, through the restricted staging migrator with temporary owner role. Replace only staging `api`, `web` and `presentation`. Verify their exact image and runtime settings, readiness, database preservation, closed wallet admission and paused workers.
4. If installation fails or its window runs short, the controller restores the original same-schema services and reverses only this rollout's added grants. The watchdog reserves the last 150 seconds of the maintenance window for recovery. The optional third connection reads terminal evidence if the result is uncertain. The controller does not retry installation, and recovery does not restore the backup into staging.

There is no migration, image pull, production service change, execution of a provider API, wallet creation, signing, funding or Git push. The 27 local controller tests and the separate native backup and grant proofs passed. The genuine two-wallet customer pilot is separate. [Frozen deployment packet](../../.local/wallet-launch-candidate/staging-rollout/deployment-packet.json)

The affirmative decision is **Approve this exact M34 staging rollout**.
