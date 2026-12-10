# M34 Wallets staging rollout plan

The existing staging schema 79 passed its live preflight. The tested API, recovery image and Lovable renderer are already on the VPS. The rollout uses the same schema and keeps wallet creation closed. [Staging preflight result](WALLET-M34-STAGING-PREFLIGHT-RESULT.md) · [Verified rollout inputs](../../.local/wallet-launch-candidate/staging-rollout/rollout-inputs.json)

| Change | Exact scope |
| --- | --- |
| Rust API | Replace only the staging API image with `sha256:472fd3aa16586f440afb3367560739c488419b2574341be35ac7e5401e91d843`. Preserve the existing restricted runtime role, reader mounts, private addresses and closed activation flags. |
| Lovable dashboard | Use `sha256:1c455498ef09600329e258a6c7772c5488e43aa2b746387781afe88cefb45ea0` for staging `web` and `presentation`. Preserve their separate Node commands and the gateway's existing route to the Rust API. |
| Database | Keep all 79 migration rows and checksums unchanged. Grant `SELECT(plan_sha256)` on `commercial_access_grants` and `SELECT(id,organization_id,environment)` on `commercial_checkouts` to `azums_staging_wallet_provisioner`. Verify exact effective privileges before and after the transaction. The provisioner remains `NOLOGIN`. |
| Pilot | Leave the previous terminal pilot evidence intact, wallet creation closed and the workers paused. The genuine two-wallet test has a separate budget and approval. |

## Install and rollback

1. Recheck the installed staging identities and exact journal. Read the current API and UI Compose donors through their verified paths. Preserve the original bytes for rollback and bind the live UI donor checksum before making a replacement. The local adapter changes only the reviewed image references and release labels. [Compose adapter](../../.local/wallet-launch-candidate/staging-rollout/service_specs.py)
2. Capture a bounded encrypted backup of the actual staging database while it is quiesced under a maintenance watchdog. Verify a private, isolated restore and compare the full schema 79 journal, durable row projections and sequence state. Keep the encrypted backup and verification receipt separate from checkout or provider credentials.
3. Apply the four-column grant and replace only the designated staging services. Verify readiness through Rust, the Lovable rendering paths and the expected closed worker gates. Preserve the live data, paused worker state and the production boundary.
4. If the change fails, restore the original same-schema Compose specs and revoke only the four privileges added by this release. Verify the original API and renderer, database journal and closed admission. Keep the known-good backup available for a separately reviewed recovery if data restore is ever needed.

## Local preparation results

Five tests verified that the Compose adapter changes only the image references and release labels. Five backup tests passed. A disposable native PostgreSQL 17 round trip verified Windows private storage, encryption, all 79 migration checksums, 247 table projections, nine sequence projections and fixture cleanup. The test used generated data. [Compose tests](../../.local/wallet-launch-candidate/staging-rollout/test_service_specs.py) · [Encrypted backup and restore receipt](../../.local/wallet-launch-candidate/staging-rollout/backup-native79-5bf3116d606342319868412c4437f7a6.json)

The release-bound installer passed 27 local tests. The restricted grant and rollback passed 12 checks on disposable PostgreSQL 17. The actual staging backup and rollout are ready for execution approval. [Staging deployment approval](WALLET-M34-STAGING-ROLLOUT-APPROVAL.md) · [Customer wallet acceptance](../launch/SERVICE-BY-SERVICE-ACCEPTANCE.md#first-staging-acceptance)

## Staging ingress during the next cutover

The batched rollout passed the actual staging backup and restore. It held after candidate readiness, while ordinary staging traffic could reach the API. The original services were restored. The later readback observed one ordinary table with a different row count, and its cause remains unverified. The final backup comparison must run while ordinary staging API traffic is fenced and the private readiness probe can still reach the candidate. [Batched rollout and comparison](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

The gated controller keeps ordinary staging API traffic out from before candidate startup through the final database and permission checks. It preserves the existing private probe and exact Compose configuration. The 26 local tests passed. The first Hostinger rehearsal held before maintenance. The separately approved diagnostic passed the isolated rehearsal, and the next rollout must repeat that check on the host before applying staging rules. [Rollout and rehearsal results](WALLET-M34-STAGING-ROLLOUT-RESULT.md) · [Verified rollout scope](WALLET-M34-VERIFIED-FENCE-ROLLOUT-APPROVAL.md)
