# Next staging step: bounded read-only rollout recheck

Prepared and offline-tested; not executed or authorized. The founder approved the evidence policy only via `call_80448b253be4471d8c4aedeb576ed47d`. That decision does not authorize this SSH session. Earlier host/provider read budgets are consumed. RSG-02 requires separate approval for external actions.

Purpose: bind the proposed database-role/service rollout to the actual current staging deployment. No enrollment or provider window starts here.

One pinned SSH session to the same Hostinger host/account in the retained inventory, strict existing host-key verification, existing key file, no forwarding, agent, password prompt or retry. Limit: 180 seconds overall, 12 seconds per command, 160 KB returned output. Expected additional charge: US$0 beyond existing hosting. At most 20 staging container inspections, one container-list read and one READ ONLY PostgreSQL metadata transaction. Host CPU/memory/free-disk metadata is read for resource planning. No provider API or public website request.

The [remote program](proposals/staging-wallet-rollout/inspect-staging.py), SHA-256 `89828c766bf5249ed32d3f067b57cd81d6b6ee7356c5e8336f75fec98ed1813b`, returns only:

- Containers labelled `azums-staging`: current image identities, service status, compose paths, resource limits, mount destinations/permissions, recognized worker command names and selected boolean activation flags. Raw environment values, connection URLs and mounted credentials are not returned.
- Exact `azums-staging-postgres-1` / `azums_staging` environment binding, migration versions/success/checksums, database-role flags, aggregated active-role connections and public-object ownership counts.
- Only the old guard `f1577464-b68b-43c1-abc2-da162d1b7f17`: status, reservation count, closed flag, intent hash, activity/child presence booleans and expiry. No intent, passkey, user name/email, balance, financial transaction or decrypted record is read.

The [reviewable transport helper](proposals/staging-wallet-rollout/transport-helper.py) consumes an exclusive local receipt before connecting and checks the existing host/account against the prior pinned inventory. Its exact hash and [offline redaction/target-denial results](proposals/staging-wallet-rollout/offline-preflight.json) are retained. Output stays private under `.local/rsg02/`. No automatic retry after failure or uncertainty.

No deployment, file/permission/role change, migration, service restart, Docker create/stop, provider-key read or call, email, wallet creation, device prompt, signing, broadcast, funding, money movement or Git push. No production database/service/request is in scope. If identity, database or project labels differ, stop. This read cannot grant subsequent deployment or creation permission.
