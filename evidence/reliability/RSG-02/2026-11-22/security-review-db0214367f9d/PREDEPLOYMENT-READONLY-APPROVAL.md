# Proposed next approval: staging configuration and security review

Executed on 22 November 2026 after the founder selected "Approve read-only security/configuration review." One pinned SSH session and both approved anonymous HEAD requests completed. No changes/provider API calls were made. [Results and limits](STAGING-SECURITY-REVIEW-RESULTS.md); [separate proposed remediation scope](STAGING-REMEDIATION-PROPOSAL.md). The original scope below is retained for evidence and does not grant a further session.

The hardware/schema inventory is complete. This next scope reads configuration and access controls that were outside that inventory. RSG-02 requires corresponding external-action approval; this is not deployment or financial authorization.

## Exact proposed actions

One further SSH session to the same pinned Hostinger host, using the existing identity and strict host-key checks. No agent forwarding or password prompts.

1. Read effective SSH settings using `sshd -T`; retain only root-login/password/public-key authentication and access-policy fields, without host keys or credentials.
2. Read host filtering configuration using `ufw status verbose` and `nft -j list ruleset` (or read-only `iptables-save` if nft is unavailable). Retain policies, ports and source restrictions privately; do not change rules.
3. Inspect staging container limits, capabilities, security options, networks, mount permissions and exact image identities using `docker inspect`. Never output raw environment variables.
4. Read the active shared Caddy configuration, retaining its hash and relevant staging routing/authentication settings. Mask credentials; inspect without reload, certificate issuance or production HTTP requests. A matching directive alone will not be treated as proof of enforcement.
5. Read ONLY the staging-mounted Alchemy, Turnkey platform, AnChain and Paystack settings/catalog to validate safe metadata: provider/environment/network binding, declared role, parent organization binding, test/live key-prefix booleans, catalog version/approval and key presence. Credential values remain on the VPS and are never returned, copied or logged. Do not inspect customer-private signing/passkey material or use these credentials against providers.
6. Run a staging PostgreSQL READ ONLY metadata transaction for active connection-role privilege flags, connection limits and schema constraints. No customer/financial rows, mutations or migrations. Role names alone do not prove which principal the application uses.
7. Inspect Azums backup-related timer/unit/cron configuration and named backup-file metadata. Redact command credentials. No dump, backup download, key export, restore or backup deletion.

Additionally, perform at most two anonymous, TLS-verified HEAD requests to `https://staging.getazums.com/internal` and the existing protected route `https://staging.getazums.com/v1/internal/overview`. Send no login, cookie, API key, form or request body. Do not follow redirects or retain cookie values. Record status and sanitized redirect destination only. No requests to production or provider accounts.

## Budget and boundaries

- Expected additional charge: $0 beyond existing hosting; no provider API/credit use or purchase.
- One SSH session, 12-second command limits, 180-second SSH deadline, bounded/redacted output; two HTTPS requests with 10-second deadlines each.
- Store private metadata under `.local/rsg02/`; publish sanitized findings and hashes separately from the immutable local release packet.
- No deployment/push, restart, firewall/DNS/TLS change, account/permission grant, plan activation, wallet creation, signing, fund movement or new background provider traffic.
- Stop if a command requires broader access or the identity/host key differs. No rollback mutation is needed because all proposed operations are reads; ordinary access logs may record them.

The result will be a concrete staging hardening/backup/deployment proposal with exact changes, costs and rollback requirements. Those changes still require separate approval. No provider workflow will be declared accepted from configuration inspection alone.
