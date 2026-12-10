# Corrected M34 staging rollout approval

The first rollout stopped before saving a backup and before installation. A separate recovery restarted the exact original API and verified that the API and dashboard were ready, schema 79 and its grants were unchanged, and wallet creation was closed. The corrected controller starts by testing the full backup projection while the original API is running. [Previous rollout and recovery](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `77e0301008187c6073a487f44923ecb5c67b7a244a8593af8ba6f7b7c0a7a420` |
| Source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| First rollout terminal readback | `c32057aa37d363ce02ff1f738b67dbe3c6afdf734f5e8ef9c7b84eec0ba1a962` |
| Verified original service recovery | `b6bcd5881f4da778875a1e219b840e011a25c7c6e7e2c30dbfb978e24a97c5e9` |
| Corrected host control | `a21f02b162e969faa834564541a9f12be5c4824e3f9acafae785770595904e3a` |

The new scope permits up to three pinned Hostinger SSH connections in 45 minutes and a staging maintenance window of up to 15 minutes. Expected provider spend is US$0.

1. Verify the exact staging services and closed authority. Run the complete read-only backup projection before arming maintenance. If projection, baseline or time checks fail here, leave staging running and report the failing stage. The host limits backup header preparation to 210 seconds with a separate 240-second receiver limit.
2. Arm the maintenance watchdog, pause the staging API, and stream a single actual staging database backup of up to 256 MiB to private Windows storage. The backup may contain staging personal and financial records. Encrypt it as it arrives, protect its key with Windows DPAPI CurrentUser, and verify an isolated PostgreSQL restore against all 79 migration checksums, durable rows and sequence state.
3. Only after that restore passes, apply the four specified read-only column grants. Replace the staging API, web and presentation services with the already verified images on schema 79. Verify readiness, data preservation and closed wallet creation. Use only production container metadata fingerprints to verify the production boundary.
4. On an early capture failure, verify the original grants and restart only the exact original API container if it was stopped. This does not require rerunning the failed full projection. After installation or grant intent, use the full existing rollback checks. A third connection reads the terminal outcome if needed. Installation is attempted at most once.

The 15 corrected controller and transport tests passed locally. This scope covers no migrations, production service changes, image pulls, provider requests, wallet creation, signing, funding or push. [Frozen corrected packet](../../.local/wallet-launch-candidate/staging-rollout/continuation/deployment-packet.json) · [Exact changes and rollback](WALLET-M34-STAGING-ROLLOUT-PLAN.md)

The affirmative decision is **Approve the corrected M34 staging rollout**.
