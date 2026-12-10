# M34 staging rollout with batched backup verification

The read-only Hostinger diagnostic established the blocker. PostgreSQL canceled the original full row and sequence projection at the 30-second statement limit, SQLSTATE `57014`. The rollout now splits that query into batches of up to 12 tables in one repeatable-read, read-only transaction. The identity, coverage, hashes and sequence verification are preserved. The live check must pass while staging is running before maintenance can start. [Diagnostic and rollout history](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Deployment packet | `e0e8fa61202be86d3ec2c1df5cf92578690a9eae995ab327be1dfcc8b3dce4ad` |
| Frozen source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Live timeout diagnostic | `1b54ae324eb571bf3ed513929cb343437ec2e5b5c9490009f19cf6b6dc6c0f14` |
| Batched backup verifier | `cf063ec3c026b959be1cd27e73c9d27f44f8b74397bce8ec5f83e8da98c9d0a4` |
| Synthetic encrypted backup and restore | `17f555ddbf646b71b366b2214cfe1154d9525015eb2870c3ef1d32b12c977d3b` |

The exact old and batched snapshots matched across 248 tables and 11 sequences on disposable PostgreSQL 17. A separate encrypted backup and restore using the exact batched code passed in 54.321 seconds and verified all 79 migration checksums. These local checks used generated data. [Snapshot equivalence](../../.local/wallet-launch-candidate/staging-rollout/continuation/projection-candidate/native-projection-9d1997d692784860bdf068f86bf55bb2.json) · [Encrypted restore proof](../../.local/wallet-launch-candidate/staging-rollout/continuation/projection-candidate/backup-native79-1d8fef5e729c4edda39a5230be9c38ab.json)

The scope permits up to three pinned Hostinger SSH connections over 45 minutes and 15 minutes of staging maintenance. First verify the live staging baseline and complete the read-only batched check. Only after it passes, arm the watchdog, pause the API, and stream one actual staging database backup of up to 256 MiB to private Windows storage. The archive may contain staging personal and financial records. Encrypt it as it arrives, protect the key with Windows DPAPI CurrentUser, and verify its disposable restore.

Only after that restore passes, apply the specified four read-only column grants and replace the staging API and two Lovable services on schema 79. Preserve closed wallet creation and paused workers. Check the exact running images, data, readiness and production fingerprints. If any stage fails, use the reviewed original-service rollback and remove only this attempt's grants if applied. Installation is attempted once. [Exact changes and rollback](WALLET-M34-STAGING-ROLLOUT-PLAN.md)

This review covers no migrations, production changes, provider calls, wallet creation, signing, funding or push. Provider spend is US$0. [Frozen deployment packet](../../.local/wallet-launch-candidate/staging-rollout/continuation/projection-candidate/deployment-packet.json)

The affirmative decision is **Approve the M34 batched-backup rollout**.
