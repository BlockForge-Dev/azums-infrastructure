# Security and operations review

Latest 22 November update: an approved encrypted staging database export and isolated local restore passed, followed by a local candidate upgrade preserving the original values in all 171 source tables. [Backup/local role/resource results](BACKUP-RESTORE-LOCAL-VALIDATION.md). This closes one off-VPS snapshot/restore proof, not recurring retention, historical decryption/login, old-image rollback, host failure drills or operational acceptance. Restricted-role probes exposed a SQLx startup CREATE dependency; no runtime role was changed on the VPS.

22 November update: the approved [security/configuration review](STAGING-SECURITY-REVIEW-RESULTS.md) is complete. Root/password SSH is permitted by the default effective configuration; Docker filter rules exist but no INPUT chain was returned; the observed staging database connections use a superuser role. The admin shell returned 200 anonymously and the tested admin API denied HEAD with 403. Mounted Paystack keys are test-mode, backups remain unverified and staging containers lack resource ceilings. No host settings were changed. [Proposed remediation](STAGING-REMEDIATION-PROPOSAL.md) requires separate approval; the local release-phase statements below retain their original scope.

Verdict BLOCKED for hosted/production operational acceptance. Source `56d13ddd2f251780…`; checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; artifacts/commands [release manifest](release-manifest.json). Operation `RSG02-SECOPS-REVIEW`; environment local source/release tests only. No provider, host, DNS or account changes; no financial operation IDs. Zero credits/spend/funds.

## Preserved controls and required evidence

| Control | Current evidence | Required external/operational evidence |
| --- | --- | --- |
| Source/credentials | Accepted source hash, byte-exact local checkpoint, credential-pattern scan; no provider secrets in build environment | Image/bundle inspection, secret-manager ACLs, scoped mounted credentials, tested rotation/revocation |
| Customer authority | Local exact-payload, ownership, tenant and uncertainty tests | Genuine device possession, provider quorum/policy readback and denied signing for every Azums-held service/operator credential; unmounted test keys do not prove absence of authority |
| Administrative powers | Rust staff scopes, recent MFA, audited/versioned restriction lifecycle in accepted source | Restricted edge/tunnel before `/internal` ingress; least-privilege real staff grants and alerting |
| Database privileges | Current API performs migrations at startup; deployment mounts a private database URL | Audit actual runtime/migration roles and SUPERUSER/BYPASSRLS/DDL authority. Owner-level local trigger tests do not prove resistance to a compromised database administrator; any role separation/change needs reviewed grants and migration/rollback validation. |
| Financial correctness | Sealed local uniqueness, quotas, budgets, finality, canonical billing and recovery | Genuine chain/provider evidence, hosted failures and stable original identities |
| Backup/restore | Accepted isolated local restore evidence | Encryption/key separation, off-VPS retention, actual staging restore/application compatibility, measured RPO/RTO |
| Monitoring | Existing worker/observer liveness and diagnostic code | Host CPU/RSS/disk/WAL/queues/provider quota alerts, delivery and incident ownership |
| Audit/privacy | Existing financial/audit records and redacted error presentation | Retention/deletion rules, access logs, backup retention, export/privacy handling and incident escalation |
| Release/rollback | Source/artifact binding and local migration checks as separately recorded | Actual hosted migration prefix/checksums, previous image compatibility, rollback without erasing external effects |

Do not expose metrics, diagnostics, local mailboxes, operator commands, database ports or staff APIs merely to demonstrate functionality. Fail closed on missing genuine providers and unsupported screening; a clear empty/not-connected state is preferable to invented financial data. Do not weaken auth/MFA, signing, budgets, admission, quotas or recovery priority to improve a benchmark.

## Outage/incident procedures to demonstrate

Pause new chargeable admissions while preserving monitoring, reconciliation, recovery and export. Identify affected stable operations and original provider activities/signatures. Reconcile uncertain effects before retry; customer communication must distinguish pending, failed-finalized and verified settlement. Restore secrets/DB only under approved runbook; rotate compromised service keys, never export customer keys. Escalate provider quota/screening outages and prolonged dead-letter/backlog; require explicit human authorization for privileged review transitions.

Independent review remains required: security specialist for custody/signing, passkeys, isolation, admin/ingress and backup threat model; compliance specialist for sanctions coverage, reviews/retention and provider policy; jurisdiction-specific legal advisor for business model, licensing, privacy/customer terms and provider eligibility. Local tests cannot substitute for these reviews.

Failed scenarios/limits: no hosted edge/secret rotation/offsite restore/provider policy test or independent review. Remaining prerequisites: approved inventory, specific remediation/configuration packet, hosted acceptance, named incident owners and external specialists. Production remains blocked while critical financial/security requirements are unmet.
