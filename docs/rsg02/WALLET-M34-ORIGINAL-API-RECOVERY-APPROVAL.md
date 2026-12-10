# Restore the original staging API after the held M34 rollout

The rollout stopped before Windows accepted a backup header. Its terminal receipt is `ONE_USE_RECOVERY_REQUIRES_READBACK`, so it did not establish that the original API had been restored. This recovery is limited to the original staging API. [Approved rollout](WALLET-M34-STAGING-ROLLOUT-APPROVAL.md)

| Bound input | SHA-256 or Docker ID |
| --- | --- |
| Held deployment packet | `ae55faa06abd07fcb1c22a7e8d4871a5c98debd465bbc4677076504c0507c0ba` |
| On-host terminal receipt | `f4fd028a8c249121f6290c665f686f376d1a38653a7822f01a3be6e86b4ae456` |
| Original staging API container | `7af4aa1567272bc5b6e2f0bcd847226ae16f05315a562a4e8a3b4b9c44bb95a7` |
| Original staging API image | `sha256:0f32213208b57343fdc311e5b6620ecc4cf87548d84dea78865726d0e3bf9fd7` |
| Original API recovery program | `87e5b801c753e7107b4b8dd58b9eaa605f279b4e53690ccaf0e783f78a846e2e` |

One pinned Hostinger SSH connection may run for up to three minutes. It reads the exact held rollout's marker files, verifies that installation and ACL and dashboard changes did not begin, and checks the original staging services, schema 79, database grants and closed wallet admission. If and only if the verified original API container is stopped, the program may start that same container once. It verifies readiness, or leaves a held receipt if any evidence or check fails. If the original API is running, it verifies readiness directly.

No database backup, live data export or write, grant change, service replacement, wallet creation, provider request, production change or spending is authorized. The original failed attempt and its receipts stay intact. The sole service command permitted is the conditional start of the original staging API. Expected provider spend is US$0.

Five local tests passed for exact authorization, already-running and stopped original API cases, and denial on changed identity or database grants.

The affirmative decision is **Approve the original staging API recovery**.
