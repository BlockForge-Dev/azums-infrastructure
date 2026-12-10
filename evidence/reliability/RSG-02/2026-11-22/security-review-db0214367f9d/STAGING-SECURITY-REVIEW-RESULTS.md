# Staging security and configuration review - 22 November 2026

Executed scope: one pinned-host, read-only SSH session and exactly two anonymous, TLS-verified HTTPS HEAD requests. The founder approved this scope in response to `call_c465e6935f804023bee852ca065fc908`. No deployment, restart, DNS/firewall change, permission grant, provider API call, purchase, signing or funds movement was performed. Existing background services were left unchanged; their traffic is outside this operation's zero-provider-request statement.

Operation: `RSG02-STAGING-SECURITY-READONLY-20261122`. Private raw metadata SHA-256: `db0214367f9d3bc34777a0c7afc22e635c48b20992fa208996e3f467220ad17e`. Collector: [rsg02_security_inventory.py](../../tools/rsg02_security_inventory.py). Full filter rules, network names, timers and safe configuration metadata remain in the private `.local/rsg02/20261121T222247Z-5e023960/security-inventory.json`. No credential values were returned. This is a separate evidence scope from the preserved local release and first inventory packets.

## Findings

| Area | Observed evidence | Consequence and limit |
| --- | --- | --- |
| SSH | `permitrootlogin yes`, `passwordauthentication yes`, public-key authentication enabled, empty passwords forbidden, authentication methods `any` | Root/password access is permitted by the default effective configuration. No password attempt, source-specific `Match` evaluation or Hostinger firewall inspection was performed. Verify a second key-based session and recovery console before proposing any lockout-sensitive change. |
| Host filtering | UFW inactive. nftables contains Docker forwarding/NAT rules; IPv4 FORWARD policy drop, IPv6 FORWARD accept. No INPUT-hook chain was present in the returned ruleset. | It is incorrect to say there is no firewall anywhere: Docker rules exist and external filtering is unknown. Restriction of direct-origin access is not established. No rule was changed. |
| Administrative ingress | Mounted shared Caddy file has no `/internal` or `/v1/internal` restriction and no recognized edge authentication directive. Its admin API is disabled. Configuration hash `23133b0f2e90dad4360bc0e6a8058f8a9b89e472038147987634135a3c0042d7`. | Caddy also routes production; never replace/reload it casually. Cloudflare Access settings were not inspected. Mounted-file observations do not attest in-memory configuration equivalence. |
| Anonymous admin checks | `HEAD /internal` returned **200**; `HEAD /v1/internal/overview` returned **403**. TLS verified, no cookie/login/body, no redirects followed. | The shell is publicly reachable; the tested API denied this anonymous request. A shell 200 is not evidence of administrative data leakage. One denied HEAD is not full authorization or GET/body/security certification. |
| Container controls | Six application/presentation containers have read-only root filesystems, drop ALL capabilities and set no-new-privileges. All seven staging containers are nonprivileged. PostgreSQL has its standard writable filesystem/default capabilities; its configured user string is empty. | Positive application controls are preserved. The PostgreSQL user field does not establish its daemon's effective OS UID. No escape/privilege test was performed. |
| Resource controls | All seven staging containers have memory=0, CPU limit=0 and no PID limit. Logging driver is json-file with no explicit per-container rotation options. | Resource ceilings and bounded log retention remain deployment prerequisites on the co-resident production/staging server. Daemon-level logging defaults were not inspected. A spare-resource snapshot is not load capacity acceptance. |
| Database roles | All 14 observed staging client-backend connections used `azums_staging`. That role is SUPERUSER, CREATEROLE, CREATEDB, BYPASSRLS, REPLICATION and unlimited role connections. The inspection connection also used it. | Runtime least privilege has not been demonstrated. Connections were not individually mapped to containers; the database URL secret was not read. Dedicated runtime/migration roles require tested grants and startup/migration handling, not a blind credential switch. |
| Schema protections | 171 public tables; 0 with RLS enabled/forced; 302 foreign keys, 404 checks, 222 unique constraints, 171 primary keys, 4 constraint triggers; 157 noninternal triggers, none disabled. | These are metadata counts, not a financial invariant test. Application tenant authorization remains required; lack of RLS does not by itself prove tenant leakage. A superuser can defeat database protections, so threat-model limits must be explicit. |
| Backups | No matching Azums backup unit/cron configuration found in bounded checked locations; no files/directories at the four documented backup paths. No Azums database-backup timer identified. | Backup coverage, encryption, off-host copies and recoverability remain **UNVERIFIED**. This bounded scan does not prove that no manual/provider backup exists. OS `dpkg-db-backup` is not a PostgreSQL application backup. |

## Provider configuration metadata

Read-only binds are present for the following settings. Secrets were parsed only on the host; output was restricted to metadata. Host source files report mode 0444; ancestor directory access was not inspected, so global readability is not established. Read-only mounts prevent writes, not exfiltration by a compromised consumer.

| Provider | Observed staging configuration | Still unverified |
| --- | --- | --- |
| Alchemy | Key present; application matches `Azums Staging`; exactly Solana Devnet and Base Sepolia; consumed by API and native observer | Credential validity, account quotas/credits, RPC/stream connectivity, observations, indexing and costs |
| Turnkey | Platform credential present; role label `platform_staging`; parent binding `60d45888-5f74-48f4-bfcf-104c6ff09050`; consumed by API and native observer | Actual provider principal, policies/quorum, creation/signing authority, customer ownership and negative authorization tests. A local role label is not provider permission evidence. |
| AnChain | Key present; provider `anchain_data`; environment `staging`; API mount | Credit balance/expiry and endpoint entitlement, Base/testnet/sanctions coverage, accepted risk-review workflow |
| Paystack | Both mounted credential sources have test prefixes, not live prefixes. Test settings declare mode `test`. | Current provider authentication/account/currency/lifecycle and webhook acceptance. No Paystack call or payment was made. |
| Billing catalog | Version `founder-proposed-v1-2026-11-17`, approved=false; six NGN plans, monthly/annual, automatic renewal with six provider plan bindings; settlement reference present. Recurring-ready=false on API/payment worker. | Catalog validity, explicit quote/customer consent, tariffs/margins and renewal acceptance. NGN settlement metadata does not authorize silent USD conversion. |

The optional `webhook_signing_secret` field is absent in the test settings. This alone is not a webhook vulnerability: the backend also supports signature verification using the private Paystack API secret. Do not invent a new signing secret or declare authenticated delivery accepted from static settings. The blocked legacy `/v1/billing/provider-callback` is distinct from the genuine `/v1/billing/paystack/webhook` route in Rust, which falls under generic `/v1/*` gateway forwarding. Actual provider webhook configuration, authenticated delivery and replay handling remain untested; do not open the legacy callback as a shortcut.

## Verdicts and next action

- Executed read-only security/configuration review: **COMPLETE**, with the limits above.
- Staging operational/security readiness: **BLOCKED** pending the identified controls and backup proof.
- Provider readiness: configuration metadata observed; functional acceptance **NOT TESTED** in this operation.
- Hosted reliability/capacity, customer ownership/signing and production readiness: **NOT ACCEPTED**.

The application source, existing images and financial records were not modified. The [next-step proposal](STAGING-REMEDIATION-PROPOSAL.md) separates a real staging backup/isolated restore from later hardening and release changes. Those operations exceed the present read-only approval. No additional SSH session is authorized by this report.
