# Wallet activation: database authority separation

Current source is `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`, with 874 inputs. The historical `699fd20fd9d4` packet is preserved and does not include these changes. All nine final Windows stages passed; Linux image verification and the new immutable packet are tracked in [the current closure report](WALLET-DATABASE-AUTHORITY-LOCAL-CLOSURE.md). No live database grant, migration, deployment, provider call or wallet creation is authorized by this document.

The founder approved only the [exact retained evidence-policy decision](original-wallet-policy-decision.json). The policy snapshot and hash are retained in `approvals/original-wallet-policy-2026-11-22.md`. This decision makes no statement about past device approval and grants no external-action authority.

## Implementation

Normal staging/production service startup now reads the migration journal and environment binding in a READ ONLY transaction. Every expected successful migration and exact SQLx checksum must match. Missing, dirty, changed or future revisions fail closed. Ordinary startup never invokes SQLx's migration-table CREATE operation. Local/sandbox fixture startup retains its existing explicit migration behavior.

The separate `azums-api database-migrate` command uses an exact restricted migrator login, assumes only the fixed schema-owner role on its one-connection pool and runs migrations without starting the application or provider workers. It rejects a mismatched existing environment before migration. It cannot be invoked using the runtime login. Successful migration is not authority to start provider polling or enable purchases/signing.

The ordinary runtime and wallet operator use distinct fixed logins. Startup denies superuser, role/database creation, replication, bypass-RLS, inherited or SET-able role membership, schema/database CREATE, object ownership and executable public security-definer functions. An operator credential cannot start the ordinary API. Private review/arming commands reject the runtime credential. The exact `provider-oneoff watchdog` timeout command uses the ordinary runtime and rejects operator credentials; it needs no provider settings. No public privileged HTTP endpoint is added.

For staging, reviewed SQL separates:

| Role | Authority |
| --- | --- |
| `azums_staging_owner` | NOLOGIN; owns this database's public schema and objects. |
| `azums_staging_migrator` | One connection; no superuser/database/role creation; may explicitly assume the schema owner for reviewed migrations. |
| `azums_staging_runtime` | Ordinary service DML on an exact migration-68 allowlist, plus read-only review/journal metadata. No review insert/update/delete/truncate, migration-journal write, DDL or role membership. |
| `azums_staging_wallet_operator` | Narrow reads and append permissions for the existing private one-off workflow; no review rewrite/truncate, financial-journal or IAM-grant writes. No signing credential/permission is granted. |

The [bootstrap](../../infra/rsg02/staging-database-roles.bootstrap.sql) is transactional, checks the exact database/environment and aborts on pre-existing role names. It transfers only this database's public objects; it does not use cluster-wide REASSIGN OWNED or modify the legacy administrator's global flags. It creates no passwords; private credential provisioning is separate. The [post-migration grants](../../infra/rsg02/staging-database-roles.grants.sql) and [explicit table/view allowlist](../../infra/rsg02/staging-runtime-tables.sql) must run in the same transaction followed by COMMIT. There are no automatic future-object grants.

Existing invoker triggers use organization row locks. PostgreSQL requires a column UPDATE privilege for SELECT FOR UPDATE, so the private operator receives UPDATE(id) on the referenced organization/guard solely for those locks. It cannot update organization status/names or IAM credentials; existing foreign keys protect the bound organization ID. This is a private trusted-operator boundary, not a claim that database grants provide application tenant isolation. Ordinary services retain their existing backend tenant/authentication checks.

## Tests and limits

The final separated-role storage run `continuation-storage-3ce5f82224` passed **71** checks in 184.048 seconds in a disposable network-disabled PostgreSQL container. Runtime and operator are actual separate sessions. The runtime cannot write/truncate the three review tables or migration journal; neither role can assume owner/migrator or bypass guards. The operator can append exact current reviews but cannot rewrite history. The original unknown guard/count/enrollment remain unchanged. No wallet or provider operation was created. The earlier `22f0174cf1` run is historical and is not substituted for this final-source run.

The actual Windows executable passed **20** startup/authority checks: restricted migration 45 to 68, unchanged existing synthetic records, wrong/elevated principals, checksum/dirty/future-journal failures, leaked review-write permission, ordinary watchdog and loopback readiness. The native financial harness passed using an actual `azums_staging_runtime` session; privileged synthetic fixture setup stays separate. The final gate also passed **292** default Rust tests, strict Clippy, route/feature boundaries and **14** helper tests. Five special default harness exclusions are disclosed; the financial harness ran separately. These checks do not certify real-provider workflows.

All new tests are local. Credentials are generated under protected `.local` directories and never printed or committed. The old broad lab grant script is not a deployment input. The separately approved [read-only recheck](STAGING-WALLET-ROLLOUT-READONLY-RESULTS.md) completed at 11:10:57 UTC on 22 November: hosted staging still uses its old superuser login and schema prefix 45. None of the new roles is installed there. That dated observation grants no permission to modify it.

Before any rollout, bind exact tested artifacts, source, backup, grants, staging service command/environment changes, disabled provider/background work, ingress constraints, maintenance window and forward recovery to a new review. Do not grant the new roles broad privileges to work around a failed test. Do not roll schema backward or reset the old wallet guard.
