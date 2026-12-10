# Staging Lovable wallet-handoff UI rollout approval

**Prepared, not executed.** The reviewed staging Rust backend is now schema 68.
The original-case disposition is recorded. No new customer wallet exists.
The current staging presentation still uses image `sha256:dcb9cbd2c6427cd48840670051839d5d1666986a7dd43cdf94f6fd88fb6be1b0`.

The isolated frontend preserves the accepted local Lovable layout, fonts, assets
and API contracts. One component changes: a saved expired registration no longer
prevents starting a backend-approved new setup. It rechecks permission and retains
old retry keys and device fences. A new local regression file covers this handoff.
The already-deployed frontend is an older artifact; the two-file comparison is
against accepted local source, not an assertion of a two-file diff from that image.

## Requested action

One pinned SSH session, at most 10 minutes, expected provider spend $0. Upload
exactly 82,852,352 bytes, verify archive/image/source hashes, then
replace **only staging web and presentation** with the compiled Lovable candidate.
Keep their existing commands, public origin, network aliases and private gateway
IPs. Set each presentation service to 512 MiB RAM / 0.35 CPU / 128 PIDs,
nonroot, read-only, no capabilities and no credential mounts or host ports.
Verify local anonymous HTTP rendering on both. If UI-only readiness fails, the
same session may restore the retained old UI image and verify it; never roll back
the backend or database. A lost result receives no automatic redispatch.

No API/schema/role/service-worker/production/DNS/TLS/firewall change, provider call,
scope opening, signing, wallet creation, customer funds, email or Git push.

Frontend source: `c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03`.
Backend source remains `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`.
Image: `sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0`.
Archive SHA-256: `610b56ed41324c79ee220f0b4c05996fb4872185664d77ace40a7d28c3d7b9e3`.
Inputs SHA-256: `c6a18c64f98f3f4e4efb9af0612684953ef92f612768934becdd3475632672f1`.

[Exact input manifest](wallet-ui-rollout-inputs.json).
[Reviewable component diff](../../evidence/reliability/RSG-02/2026-11-22/wallet-ui-enrollment-prepared-c78eaf2d3100/wallet-ui.diff).
Final sequential gate: lint and TypeScript pass; 149
frontend tests pass, 15 existing optional tests
remain skipped; all four new UI regressions execute. Build, every OCI blob and
nonroot network-isolated actual-image HTTP startup pass. No authenticated hosted
customer acceptance or wallet ownership is claimed by this local packet.

RSG-02 requires separate deployment approval. Existing foundation/provider
allowances are consumed and do not authorize this action.
