# M34 staging rollout with an isolated traffic gate

The prior rollout passed the encrypted backup and candidate readiness, then returned the original staging services after the database comparison held. This version preserves the comparison through readiness by holding ordinary staging API traffic until verification is complete. [Prior result and data comparison](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `d89a8778ea1d1aa61ce0b4e69806222ac20a4e71da0b29c54f062675880b2441` |
| Sealed source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Batched rollout terminal receipt | `ddacad355ad4772288425c6463f14b44eaf8392d8cfdc1127690b75d9574a04d` |
| Verified restored baseline | `6c4b2a3efc6e2ec1b8bab22b1096571db4ad1da1317c4865ab8c3b26a0568531` |
| Isolated Linux rehearsal | `5683d3fd3cf35ff8bece3d2cc0f4f02172417a98a0a1b73af5c398116b464ed7` |
| Staging firewall control | `17d9215b512962b579e09da94e9143efddb0a76ff6c16ca21d87a78f1a8cb4f3` |
| Fenced rollout controller | `7e94428b21e772122d68c6ad2c9382d42cc8e36b04542389fda22518e02a22bb` |

Up to three pinned Hostinger SSH sessions may run within 45 minutes. The first runs a disposable rehearsal in private Linux network and mount namespaces on the target kernel. It uses synthetic network endpoints to verify same-bridge and routed protection, direct health access, an unaffected synthetic production route and cleanup. A failed or unverified rehearsal closes the attempt before staging maintenance.

If the rehearsal and live baseline pass, the controller arms the independent 15-minute staging watchdog. It creates two job-owned temporary nftables tables matching only TCP port 8080 at the three verified IPv4 staging API endpoints. The private health probe must remain reachable. The shared gateway, existing firewall rules and production services are preserved.

The controller may stream one actual staging database backup of up to 256 MiB to private Windows storage. The backup may contain staging personal and financial records. It is encrypted on arrival with a Windows DPAPI-protected key and verified by a disposable restore. Only after verification may the controller apply the same four read-only column grants and replace the staging API and two Lovable services on existing schema 79. The final exact data comparison runs while the gate is active.

On success, record the verified candidate, remove only the two job-owned tables and confirm normal staging readiness. On failure, verify restoration of the exact original services and grants before removing the gate. If ownership, readiness or rollback cannot be verified, the controller reports a hold. The gate can remain closed pending recovery in that case. A third connection may read the terminal receipt if needed. There is no automatic install replay, database restore into staging, migration, provider request, wallet creation, signing, funding or push. Expected provider spend is US$0.

The 26 local tests covered the traffic controls, the rehearsal launcher and the rollout and rollback branches. The actual Linux packet test is a condition of execution. [Exact release changes](WALLET-M34-STAGING-ROLLOUT-PLAN.md) · [Deployment packet](../../.local/wallet-launch-candidate/staging-rollout/fenced-cutover/deployment-packet.json)

The affirmative decision is **Approve the fenced M34 staging rollout**.
