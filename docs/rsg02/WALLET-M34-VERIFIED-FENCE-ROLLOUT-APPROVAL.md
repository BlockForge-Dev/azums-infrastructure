# M34 staging rollout after the verified traffic rehearsal

The Hostinger rehearsal passed in private Linux namespaces. It verified both staging traffic paths were blocked, the private readiness probe could still connect, the synthetic production route stayed available, and access returned after cleanup. The first failed rehearsal did not reproduce. This packet requires a fresh identical rehearsal on the target before maintenance. [Rehearsal and prior attempt results](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `48bb28d727c9e9bb1063884adfe5a51aab33c64cc04a8959613e84ac8f89863d` |
| Sealed source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Closed fenced rollout result | `edf190ebfab624c6769233b1dba10bb6dcc48be92a1de5cdaadec85b0882391e` |
| Verified Linux rehearsal result | `578183b248edced8b793eb5179c9341d673222c5c8435e30ecd3a328db57ba32` |
| Exact verified rehearsal | `cb10dea6d02e076722fb49ca24b27739579864f37ebbb6ebff40ab572e825735` |
| Staging firewall control | `17d9215b512962b579e09da94e9143efddb0a76ff6c16ca21d87a78f1a8cb4f3` |
| Fenced rollout controller | `7e94428b21e772122d68c6ad2c9382d42cc8e36b04542389fda22518e02a22bb` |

Up to three pinned Hostinger SSH sessions may run within 45 minutes. The first reruns the exact rehearsal and verifies the current staging baseline. A failed or unverified rehearsal closes the attempt before staging maintenance and captures safe command and cleanup categories where available. After both checks pass, the 15-minute watchdog protects staging while two temporary job-owned nftables tables restrict ordinary access to TCP port 8080 at the three verified staging API addresses. The private readiness probe remains reachable. Production and existing firewall rules stay operational.

The controller streams one staging backup of up to 256 MiB, which may include staging personal and financial records. Windows receives it into private storage under DPAPI-backed encryption. After an isolated restore and verification, the second session can apply the four read-only column grants and replace the staging API and two Lovable services on schema 79. The rollout compares database state and permissions before reopening traffic. Wallet admission stays closed and workers stay paused.

If installation fails, the watchdog restores the original services and four-column grants and verifies them before reopening traffic. A third session may read terminal evidence. The gate can remain closed if recovery or table ownership cannot be verified. The scope has no automatic retry, database restore into staging, migration, production changes, provider requests, wallet creation, signing, funding or Git push. Expected additional provider spend is US$0. The genuine two-wallet pilot remains a separate operation.

The 26 existing tests and six diagnostic tests passed. Additional local checks rejected a changed Hostinger receipt and unsafe diagnostic metadata. [Release and rollback plan](WALLET-M34-STAGING-ROLLOUT-PLAN.md) · [Deployment packet](../../.local/wallet-launch-candidate/staging-rollout/fenced-cutover-verified/deployment-packet.json)

Approval response `Approve the M34 rollout with the verified traffic gate`.
