# Platform reliability requirements

Apply these controls to each service’s own operations and evidence model. An issued wallet, a detected deposit, a chain transfer, an evidence receipt and a subscription payment have different completion conditions. [Service acceptance](SERVICE-BY-SERVICE-ACCEPTANCE.md)

| Required control | Acceptance evidence |
| --- | --- |
| Tenant and actor identity | Verify organization, environment, user or scoped credential, applicable role, MFA and recency. Exercise foreign tenants, revoked credentials, unauthorized staff action and cross-environment requests. |
| Customer authorization and custody | Bind approvals to original wallet, actor, action, network, asset, amount, destination and expiration where applicable. Verify customer-only transfer authority and sponsor/provider privileges independently. Test revoked authorization and repeated approvals. |
| Exact asset and amount | Pin network identity, issuer token and decimals. Preserve integer amounts and the separation of principal, gas, provider fees and company revenue. Deny mismatches, insufficient funds and unapproved routes. |
| Durable states and idempotency | Keep original request, external effect, state revision and outcome traceable. Exact retries reuse the original idempotency identity. Concurrent work and webhooks leave one original effect and one canonical charge or credit. |
| Finality and outcomes | Validate chain-specific finality and all required facts before settling or closing an obligation. Preserve pending, failed, finalized and unresolved states and evidence as appropriate to the service. |
| Budgets and safe concurrency | Test races at the last wallet slot, quota and payer budget. Test worker claims, stale leases, bounded load and recovery prioritization. Report completed effects, safe holds, failures and time to restore backlog. |
| Provider outage and reconciliation | Exercise timeout, rate limiting, restart, uncertain original effect and missing screening where applicable. Pause new work when required controls are unavailable while retaining original reads, recovery and evidence. |
| Monitoring and staff response | Record provider availability, queue lag, balance freshness, webhook delivery, unresolved cases, spend and reconciliation alerts. Assign response ownership and exercise escalation. Staff and operators use limited, audited access. |
| Evidence and recovery | Preserve exact release, configuration and relevant provider/chain records. Rehearse encrypted offsite restore, compatible rollback or forward recovery and original-effect reconciliation. Complete independently reviewed recovery objectives per approved mode. |
| Cost visibility | Capture RPC, signer, screening, fees, support and infrastructure usage per route and workspace where measurable. Alert and halt at the approved thresholds while retaining analytics and export. |

## Evidence inherited and what it covers

RSG-01 passed local acceptance, including up to 32 concurrent complete financial workflows and an hour of read and history-growth testing. RSG-02 records scoped hosted staging activity, a verified encrypted backup restore and the schema 79 rollout. This evidence supports the recorded checks and hardware, workloads and releases. Hosted financial load, provider throughput, recurring restore and measured operating objectives require separate accepted results. [RSG-01](../reliability/RSG-01-EXECUTIVE-REPORT.md) · [RSG-02](../rsg02/RSG-02-EXECUTIVE-REPORT.md) · [Hosted results](../rsg02/HOSTED-RELIABILITY-RESULTS.md)

For Wallets record two original provider jobs and displayed accounts, unchanged backup ownership, scoped actor rejections, replay, quota refusal, page-to-page continuity and authoritative balance freshness under the tested routes. Report the exact operation totals and failure/recovery outcome. Synthetic observer counts and historical hosted backups are supporting evidence for those components. [Wallet acceptance](SERVICE-BY-SERVICE-ACCEPTANCE.md#service-01-azums-wallets) · [Local capacity and monitoring](../rsg02/WALLET-SCALE.md)
