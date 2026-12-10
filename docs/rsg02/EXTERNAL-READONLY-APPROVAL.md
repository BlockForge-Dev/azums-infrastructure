# Next external action: read-only existing Hostinger inventory

Execution completed on 22 November 2026 following the user's “next approval then” instruction. One native SSH session ran the unchanged reviewed remote script; the initial missing Python library caused no connection. [Results and evidence](HOSTINGER-INVENTORY-RESULTS.md). The scope below remains the record of what was approved; it does not authorize further sessions or changes.

This was the concrete approval boundary under RSG-02's instruction to use existing infrastructure only after corresponding external-action approval. It was separate from deployment, provider test transactions and wallet-device approval.

## Exact scope

- One SSH session to the previously configured Hostinger destination `2.24.128.187`, using the existing root deployment identity and pinned `known_hosts` entry. Reject changed/unrecognized host keys; never auto-accept.
- Execute only the static `REMOTE` script in [rsg02_host_inventory.py](../../tools/rsg02_host_inventory.py): OS/kernel, CPU count, free RAM, filesystem availability, uptime, container names/images/ports, listening TCP sockets, firewall status and timer names.
- Inspect metadata of running containers labeled `com.docker.compose.project=azums-staging`: exact image identity, user, resource/readonly controls, port bindings, mount destinations, explicitly whitelisted non-secret configuration flags and names of private setting paths. Never emit raw environment variables, secret contents, provider URLs or customer rows.
- For the staging PostgreSQL container only: a read-only transaction reporting migration versions/checksums/success and aggregate public-table count, connection count and database size. No financial/user rows, updates, migrations, restart or backup operation.
- Store output privately beneath `.local/rsg02/`; publish only sanitized aggregate results in the evidence packet.

Permissions: the saved SSH identity is root, but the script performs only the listed metadata reads. Existing OS authentication/audit logs may record the session. Expected incremental charge: zero beyond the prepaid VPS; no provider requests, account spending, purchase or plan change. Resource budget: one session, per-command 12-second timeout, overall 180-second command deadline, at most 500,000 output bytes. No load test.

Prepared command (requires the actual approval reference):

```powershell
python tools/rsg02_host_inventory.py --execute --approval-reference "<explicit founder approval reference>" --output ".local/rsg02/<candidate>/host-inventory.json"
```

Rollback: no application state changes are planned, so no rollback mutation is necessary. If identity, host key, destination, production impact or resource suitability is uncertain, disconnect and report; do not fix the host during inspection. This approval would not authorize Docker builds on the VPS, deploying images, modifying DNS/firewall/TLS/access controls, changing production, using providers, provisioning wallets, signing or funds.

The operation will establish the actual hosted baseline. Only then can the separate staging deployment and bounded provider-test packet specify exact changes, permissions, numeric costs and rollback requirements.
