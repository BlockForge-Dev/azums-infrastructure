# M34 Wallets read-only staging preflight

The API and recovery images passed their isolated checks on Hostinger. The Lovable renderer passed its isolated Linux test. Before replacing any staged service, verify the rollback baseline on the existing schema 79 and confirm that wallet creation remains closed. [Build and runtime results](WALLET-M34-STAGING-BUILD-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Frozen M34 source manifest | `7b95d632b10074b05cb23762a5be90b51e3a5af4918c6e88d7fa17790124ccdb` |
| Expected installed schema journal | `9ca1f9da2008744d64a101406e1001f429be6da252f89ab23fda1d47822957ba` |
| Corrected backend runtime receipt | `54ae8b8ad7e915d9f2ffe4013e38cbcdb357178468e8164f9f0d75a409929ece` |
| Renderer runtime receipt | `942e7e02ce5636246d15ea1cbb2618cb25905db8e917554b0e9ae6e88d9e8f92` |
| Read-only remote program | `5348369a9ca00e3d9d72762cb7fc53becb95173f76bea05c787e844cd900268f` |

The check permits one pinned SSH connection to the existing Hostinger VPS, up to 180 seconds. The approval window lasts fifteen minutes. Expected provider spend is US$0.

The program inspects seven named staging containers and three candidate images. It verifies the installed API and renderer identities, closed wallet creation and financial execution flags, paused workers, and read-only API mounts. One bounded read-only PostgreSQL transaction checks all 79 migration checksums, the restricted provisioner role and its current column grants, and aggregate queue, unresolved dispatch, allowance and scoped-key counts. The program checks any retained wallet pilot pointer against the last closed scope. It reports only selected IDs, hashes, booleans and counts. An unexpected baseline stops the check for review.

Six local tests passed. They cover missing authority, unexpected images or worker state, journal and permission drift, open pilot activity, safe terminal-pointer handling and stripping private metadata from the receipt. [Read-only program and local tests](../../.local/wallet-launch-candidate/staging-preflight/)

This approval covers the metadata check. It authorizes no service replacement, backup export, database or configuration changes, image pulls, wallet creation, provider requests or production access.

The affirmative decision is **Approve the M34 read-only staging preflight**.
