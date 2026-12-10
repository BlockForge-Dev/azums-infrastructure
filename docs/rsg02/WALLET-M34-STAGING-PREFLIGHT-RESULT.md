# M34 Wallets staging preflight result

**PASS** on 27 November 2026. One pinned Hostinger SSH connection verified the installed staging services and the three tested M34 candidate images. The approved operation recorded zero service changes, database writes and provider requests. [Approved preflight](WALLET-M34-STAGING-PREFLIGHT-APPROVAL.md) · [Verification receipt](../../.local/wallet-launch-candidate/staging-preflight/run-2c68ba9c6512898f6fa198bb7b8092590cd8f459a16668ec4efc69e5c2c57200/result.json)

| Check | Verified state |
| --- | --- |
| Database | All 79 successful SQLx checksums match the frozen candidate. The migration journal is clean. |
| Installed staging services | The existing Rust API and Lovable web and presentation images match the retained releases. The API reader mounts are read-only. |
| Candidate images | The tested Rust API, closed recovery API and Lovable renderer are present with their verified identities. |
| Wallet authority | Wallet admission is closed, workers are paused, and provisioner login is disabled. Effective commercial read privileges match the prior restricted grant. |
| Prior pilot | Its retained pointer matches the expired and closed prior scope. There are zero wallet queue records, unresolved dispatches, active allowances, active provider budgets and active scoped pilot keys. |

Receipt SHA-256 `83dc8e8dcb7d2c0f78f1a7b09c63403691cab60f71564f981cd72e2969d5a2e6` binds the observed baseline. The next rollout uses the existing schema 79 and requires a fresh verified backup, final baseline recheck and release-bound authorization. The provider pilot remains a separate operation. [Rollout and rollback plan](WALLET-M34-STAGING-ROLLOUT-PLAN.md) · [Wallet acceptance](../launch/SERVICE-BY-SERVICE-ACCEPTANCE.md#first-staging-acceptance)
