# Wallet registration reopening

The founder requested reopening the expired native passkey prompt. The previous
registration has no accepted credential, attestation, dispatch or provider wallet.
Its immutable challenge and expiry are retained. Reopening requires a separately
recorded unsigned registration, rather than extending the expired record.

The local repair is complete for its executed scope. Source and compile-input
fingerprint: `73d76a5a0ffb1470521328148f0517baa9bb532e5a6c2e12f289c2deade597e8`.

- 298 default Rust tests, strict Clippy, normal-service feature isolation,
  native API contract checks and device-helper tests passed.
- 29 disposable PostgreSQL checks passed, including competing restart requests,
  immutable history, rollback and runtime/operator permission separation.
- The actual Windows API passed startup, schema-70 and database-authority checks.
- The isolated financial regression passed under the restricted runtime role.
  Its provider state and funds are simulated; this is not funded acceptance.
- 14 offline controller checks passed, including real local pipes and finite
  cleanup with a simulated remote. These are not hosted/device acceptance.

[Immutable local evidence](../../evidence/reliability/RSG-02/2026-11-23/wallet-registration-reopen-73d76a5a0ffb/verdict.json).
[Controller results](registration-reopen-controls-982d91c20ad1.json).

The exact exported Linux artifact also passed all executed startup and role
checks. Its manifest digest is
`sha256:2d66c59acf234235c68565c63ad980903fa9cefd3b1da7d4406e9862932b9cf8`;
executable SHA-256 is
`e5aa8e34bb5fb65f941eb19c84e47febea043b2ff34ce139808dfb416b366f21`.
The OCI export and local build have identical runtime configuration and root
filesystem. Original build, export and corrected Docker-identity lookup evidence
are retained separately.

Staging migration, fresh authenticated provider observation, new founder
registration, Turnkey device confirmation and accepted wallet remain separate
steps. No genuine wallet or passkey acceptance is claimed here. No
provider creation, signing, fund movement, production change or push is part of
the executed local repair. The Lovable frontend and public API contracts remain
unchanged.

The new 15-minute enrollment scope must not begin during compilation. Once the
staged checks and genuine founder-session checks pass, leave **Create wallet
passkey** visible for the founder to click. The Windows prompt then starts from
that click; any device PIN belongs only in the native Windows prompt.
