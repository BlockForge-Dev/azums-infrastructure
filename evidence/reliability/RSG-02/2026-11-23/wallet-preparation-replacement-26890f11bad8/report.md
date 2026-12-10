# Unused wallet preparation: local repair result

**PASS for the executed local repair scope. RSG-02 remains IN PROGRESS.**

The founder approved this local-only repair after enrollment eligibility was saved
but setup failed before any new enrollment, passkey request or wallet-creation
guard. The old 15-minute preparation expired at 02:23:40 Lagos on 23 November.
Its expiry and original records have not been extended or reset.

## Implemented behavior

Migration 69 and a disabled-by-default, private staging operator command permit
one audited replacement for that exact unused preparation. They require an
expired old scope, fresh closure evidence, fresh conclusive provider evidence,
and fresh attributed founder approval. Any old enrollment, intent, creation guard,
wallet, resolution or uncertain dispatch blocks replacement. Tenant locks and
unique constraints admit only one competing request. Abandonment and its exact
replacement approval must commit together; an interrupted transaction rolls back
both. Old scope enrollment, arming and dispatch are denied after abandonment.

No public endpoint, signing authority, export permission, funds authority or real
account grant was added. Runtime cannot write the new operator records.

The offline orchestration correction selects the verified internal Postgres
network. Its tested preflight requires the expected role/schema, frontend handoff,
runtime-only watchdog, paused workers, fresh founder MFA and actual browser focus
before a future scope is issued. A future external executor must collect genuine
observations and be reviewed separately; these offline tests are not live proof.

## Final source and executed evidence

- Candidate source/compile-input fingerprint: `26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702` (887 files).
- Accepted root source remains `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`; it was not merged or changed.
- 295 default Rust tests passed; 5 default-suite specialized cases remain explicitly ignored there. The separate restricted financial harness passed its executed case.
- Clippy with warnings denied, normal API/worker feature boundary, actual native route mapping and device-helper tests passed.
- 24 disposable PostgreSQL migration, concurrency, failure and actual-role checks passed.
- 53 offline orchestration tests passed.
- Actual local Windows API startup and schema-69 role denial passed, using synthetic data and loopback HTTP.
- Simulated wallet/payment/billing workflows passed with the restricted runtime role. This is not genuine provider-funded acceptance.

[Evidence packet](../../evidence/reliability/RSG-02/2026-11-23/wallet-preparation-replacement-26890f11bad8/verdict.json).
[Reviewable source changes](../../evidence/reliability/RSG-02/2026-11-23/wallet-preparation-replacement-26890f11bad8/source.patch).
Source archive: `.local/rsg02/20261121T222247Z-5e023960/preparation-replacement-local/source-26890f11bad8a1f7.zip`; SHA-256 `110a27f138da6c6edfb946cdb4d11cf45963c83a45ab8a63549cd7abb257ce3d`.

## Limitations and next review

The deployed backend remains schema 68 with its reviewed image. This local repair
has no new Linux release image or hosted migration acceptance yet. The approved
Lovable frontend source `c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03`
remains the separately deployed frontend; the backend snapshot is not authority
to replace that UI.

No provider calls, SSH, deployment, push, wallet creation, device prompt or funds
operation occurred during this repair. The earlier UI rollout and eligibility
observation are separate historical approved actions. Wallet ownership, genuine
signing and funded acceptance remain NOT TESTED. Other RSG-02 financial/provider,
hosted reliability and production gates remain open. No capacity or soak result
has been attributed to this source.

Next: review this tested local repair, prepare its exact Linux release and staging
rollout controls, then obtain the separately required external approvals. Do not
reuse the consumed observation budget or retry the old failed enrollment command.
