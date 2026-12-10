# Read-only M34 backup projection diagnostic

The corrected rollout verified the staging baseline and stopped at the live row and sequence projection before maintenance. It left the original API running and created no backup. The stage receipt did not include a PostgreSQL error code. [Rollout results](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Corrected rollout packet | `77e0301008187c6073a487f44923ecb5c67b7a244a8593af8ba6f7b7c0a7a420` |
| Corrected rollout result | `abf1610b60ea2c587f670198d66740a589c9554f50223dcc41dc949c2e96a65d` |
| Read-only diagnostic program | `850750d77acdd3362d49e25f7e2f8195f4884867868f1f21a7d2f871e378941f` |

One pinned Hostinger SSH connection may run for up to two minutes. It verifies the exact held attempt and original running staging API, then runs the same schema 79 backup projection once in read-only mode. PostgreSQL keeps the existing 30-second statement and three-second lock limits. The program returns only the stage, elapsed time and an allowlisted PostgreSQL SQLSTATE or failure category. Raw errors, row values, row hashes and keys stay on the host.

The scope uses no maintenance, restart, backup, database write, change to permissions, deployment, provider request or production operation. Expected provider spend is US$0.

The affirmative decision is **Approve the read-only M34 projection diagnostic**.
