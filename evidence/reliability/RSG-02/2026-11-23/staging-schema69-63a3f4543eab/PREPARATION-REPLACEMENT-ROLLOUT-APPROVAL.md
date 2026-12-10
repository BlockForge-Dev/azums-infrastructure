# Review: exact staging schema-69 API rollout

**Prepared only. This document does not authorize execution.**

The [local repair](PREPARATION-REPLACEMENT-LOCAL-RESULTS.md) passed its scoped gate.
The exact Linux image passed 295 Rust tests and all 20 actual Linux
startup/role checks. A retained actual staging copy upgraded 45 to 69 with all
original values across 171 tables and original sequence values retained. The
separately approved fresh read-only recheck found staging at schema 68, with the
expected UI/backend, no customer wallet or candidate enrollment, and workers paused.
Twenty offline rollout/control tests passed. These are not genuine wallet acceptance.

## Exact approved action being requested

Up to **three pinned SSH sessions and 30 minutes overall**, including up to
30 minutes staging API maintenance. Expected additional provider cost: **$0**.

1. Verify the exact existing staging baseline and preserved identity/database
   mount sources. Pause only the staging API. Make one encrypted export of the
   actual staging database: at most 256 MiB and 180 seconds. This copies staging
   personal and financial records to private Windows storage, protected with
   authenticated encryption and a current-user DPAPI key. Restore only into an
   isolated local clone, for at most 15 minutes, and verify schema 68 to 69, every
   original table value, sequence value and restricted API readiness. No restore
   over staging is authorized.
2. Only after that fresh clone proof passes, upload the exact verified OCI archive,
   apply migration 69 with the existing separate migrator, and grant only SELECT
   on the new review table to runtime/operator plus INSERT to the private operator.
   Replace only the staging API with this tested image. Keep current keys, DB URL
   sources, networks, gateway addresses and Lovable UI. Compare every original
   table value and sequence before starting the API; only the migration journal
   receives its new entry. Verify readiness, restricted mounts and closed flags.
3. Reserve one connection for bounded failure reconciliation/recovery. Never rerun
   the migration automatically. If schema remains 68 and its data is unchanged,
   restore the original API configuration. If exact schema 69 is accepted, finish
   only the reviewed narrow grants and start the same reviewed API image. Stop a
   lingering migration container only if its exact image/scope is verified. Never
   restore the database, reset a guard, or retry a financial/provider operation.
   Unknown schema or mismatched evidence keeps the API held. If the allowance is
   exhausted, further recovery requires separate approval.

The schema-68 binary cannot be used as a rollback after schema 69 is committed.
Recovery after that point is forward only. A failed precondition may leave the
staging API paused; production is not part of this action.

## Authority stays closed

Financial, native-observer and mailer workers remain paused. No provider queries,
provider permission, wallet/enrollment activation, passkey/device prompt, signing,
export of private keys, funding, transfers, Paystack collection, email, production
configuration, DNS, or Git push is authorized. No approval/disposition/enrollment
row is inserted by this rollout. The original unknown guard and expired unused
preparation remain unchanged. Any later wallet attempt needs fresh provider and
founder/device approvals under its own bounded scope.

## Immutable artifact and controls

- Source/compile input fingerprint: `26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702`.
- Linux binary SHA-256: `66a183f9b5b781b25206e5dd76407e4a0eec1b0ccb547190c6ea4a83868c2e02`.
- OCI archive SHA-256: `9aa106dd00cd36ca47c7f1752941589bc4f1d3aa475d10baf208987291c1e075`, 40,898,048 bytes.
- OCI manifest: `sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337`.
- OCI configuration: `sha256:77b7699c6b44f60b72f2d1ebdabbd528c50e8f9c048014b710e66e5e0f1d232c`.
- Local load identity: `sha256:ccb7bf83cb6c9b81847b6296426f2904682aeccd8c995a4c72bcb4b436a67ce9`. The verified OCI load may expose
  its manifest/config identity; only those three pinned identities are admitted.
- Preserved UI image: `sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0`.
- [Frozen inputs](preparation-replacement-rollout-inputs.json), SHA-256
  `ea5fd0251ed9929fa6487e0933bc224d453690fc5d6ec33b289b4c56be402919`. Any control or artifact mismatch blocks execution.

RSG-02 requires this separate approval because the previous local repair and
read-only recheck did not authorize image upload, maintenance, data export or
schema/service changes. Their allowances cannot authorize this action.
