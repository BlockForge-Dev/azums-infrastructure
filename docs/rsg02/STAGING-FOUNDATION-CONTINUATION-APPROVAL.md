# Staging foundation continuation approval

The approved rollout stopped after its backup SSH connection failed. Its final
read-only session verified schema 45, all seven original staging services running,
and no operation directory on the VPS. The three-session allowance is consumed.
No backup, migration, role change, image upload or provider call succeeded.
The precise cause of the earlier broken pipe was not retained; it is not diagnosed.

This request authorizes one **new bounded foundation attempt**, not a retry of an
uncertain wallet creation. The old attempt receipts and original wallet hold remain.

Inputs SHA-256: `07e231e6a0d05c4d2e0ae091a318246158524975e486bc8a5a953fdf51fb3d70`

Application source: `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`.
Image manifest: `sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b`.
Archive SHA-256: `3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02`.
The exact SQL, service specification and base backup adapter remain unchanged.
The linked [control manifest](foundation-continuation-inputs.json) binds the
continuation controller, installation/quiescence scripts and 22 local tests.

## Requested actions and limits

At most **three new pinned SSH sessions / 45 minutes overall / 30 minutes API
maintenance**, expected additional provider cost **$0**. No connection retry.

1. Recheck exact staging images, targets, mounts, original wallet hold, schema,
   absent new roles, available resources and absence of in-flight financial
   dispatch. Drift blocks changes. Pause only staging API, payment worker,
   native observer and mailer; retain Lovable presentation/web and PostgreSQL.
   Verify sessions drain without killing unknown sessions. Capture table,
   sequence and original guard fingerprints in private storage on the VPS.
2. In that same SSH session export one logical backup directly into AES-GCM
   encryption in private Windows storage, at most 256 MiB / 180 seconds, with
   a separate current-user DPAPI-protected key. This copies staging personal
   and financial records locally. Authenticate the entire archive before
   restoring it. Use one isolated local restore/clone acceptance, at most 15
   minutes, 1 CPU / 1 GiB PostgreSQL RAM / 2 GiB tmpfs, no external network.
   Verify schema 45→68 and restricted API readiness with every original column
   value retained. The finite API probe also uses a separately bounded 384 MiB.
3. Only after that proof, upload the exact 40,828,928-byte archive in the next
   SSH session. Verify archive, manifest/config, image source label and API
   executable hashes. Install database owner, migrator, runtime and private
   wallet-operator separation; privately provision passwords with maintained
   psql SCRAM support; run the explicit migrator, grant the reviewed allowlist,
   verify original record projections and replace only the staging API.
   Preserve its identity key, gateway IPs and existing Lovable presentation.
   Runtime receives no migrator, operator or provider credential mount.
4. One final read-only reconciliation session is permitted only on failure or
   uncertainty. It does not retry the failed mutation. Financial/indexer/mailer
   workers remain paused after a successful installation. API opens only with
   the restricted role and all financial execution switches closed.

Use the [continuation controller](proposals/staging-wallet-rollout/foundation_continue.py),
which requires a new exact authorization record, a durable exclusive receipt and
the bound inputs. It cannot consume the previous authorization again.

## Stop and recovery boundaries

Stop before mutation on drift, in-flight dispatch or missing backup acceptance.
After any uncertain transport response, retain the record and do not redispatch.
After schema changes, no old schema-45 image, superuser application fallback,
downmigration or automatic live database restore is authorized. Keep financial
work closed and report the stage for a bounded forward-recovery decision.
Any additional session or time extension requires another explicit decision.

No production, Git push, DNS/gateway/firewall changes, provider calls, support
email, Turnkey disposition, permission change, enrollment opening, wallet creation,
device prompt, signing, export/recovery authority, sponsorship or funds movement.
These remain separate RSG-02 steps. Genuine customer ownership and financial
acceptance are not established by this foundation operation.
