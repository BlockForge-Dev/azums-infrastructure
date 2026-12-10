# Staging native-wallet foundation: exact execution request

Status: PREPARED; NOT APPROVED OR EXECUTED.

The founder approved the evidence policy and encrypted creation method in `NATIVE-CREATE-WINDOW-REVIEW.md`, SHA-256 `3db946481a5edfe4f79917b0c1a9ec6996827e073f5ada857f7c72154ea02a90`. That decision explicitly excluded deployment, provider calls and creation. This request is the next staging-only foundation step. It does not ask to create or arm a wallet.

## Authorized changes if this request is approved

1. Use the existing pinned Hostinger SSH transport to verify the exact staging baseline below. Drift stops the rollout before maintenance or database changes.
2. Pause only the staging API, take one encrypted export of `azums_staging`, and restore it into a private, isolated local PostgreSQL instance. The actual staging personal and financial records will be copied to private Windows storage. The export is bounded to 256 MiB and 300 seconds; the local restore/upgrade proof is bounded to 15 minutes. The export decryption key stays DPAPI-protected in private local storage. No plaintext database archive is written to the repository. Preserve the encrypted backup and its proof.
3. Require successful local schema71-to72 migration of that fresh clone, preservation of every original column value and sequence, and a matching live snapshot before changing staging. A failed, incomplete or uncertain export/restore must not permit migration.
4. Transfer the exact already tested backend archive, verify its hash, actual loaded image/configuration, source label and binary digest, then run the existing separate migrator once. Apply only the reviewed schema72 grant delta. No startup auto-migration or runtime-role migration authority.
5. Start only the staging API with the new immutable image and source label. Preserve its three existing read-only runtime secret mounts, non-root user, read-only filesystem, existing environment and network boundaries. Preserve the Lovable web/presentation services. Native-wallet, transfer and Paystack financial gates remain disabled.
6. Verify readiness, unchanged historical rows/sequences and identity mounts, intact frontend images, and paused financial/indexer/mailer workers. Preserve source-bound execution evidence and exact session consumption.

## Fixed identities and artifact

| Item | Exact value |
| --- | --- |
| Previous operation | `preparation71_dfea7e03fbed4faf83e7e168ab397502` |
| Required current schema | 71 successful migrations, maximum version71, no failed migration |
| Required current API image | `sha256:5e698770d0255398c35b5fc51d6ddd861f345e736c60f34b59d7a6a9ebed0c8d` |
| Required current source | `71184bf49de35d9848dc709ca88c544716ef8335a8188abb034ab59557b07637` |
| New source | `6feb75ca9ac0e45b9154efbc663d952574ac9a7843fa0da0af0a7a6207ce758c` |
| New archive SHA-256 | `1c44e55478ef6454482f266218f3b53da3c3bee91999d0eed3b0e9cb81d6ad46` |
| Archive size | 41,024,512 bytes |
| Linux binary SHA-256 | `f0cd38fd5b81d9f5d39a4a258a3edac036f990d7d66df0916d6d6ed7142dca26` |
| Actual locally loaded portable image | `sha256:f5efd2ded0f8b70618db4340409f8132b7b3562df73ce4ea926091ecd8a28eac` |
| Actual locally built/runtime-tested image | `sha256:36c56cd91411af03d7bfe6e7d245e9d1d7024433846dad156e1fa7a6a6323de7` |
| Frontend images retained | `sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0` |
| Closed original wallet guard retained | `314db30e-3943-47f9-9409-8db7f479451b`, unknown, dispatch count1 |
| Saved customer registration retained | `9742feda-e642-423e-b492-e6fbecb075f3` |

Docker image IDs can depend on the target engine's OCI representation. Only the two actual verified IDs above are admitted; an unexpected loaded ID stops installation. The OCI config descriptor is not treated as a locally runnable image ID. A descriptor mismatch never permits substituting an unreviewed image.

## Execution limits and recovery

- Maximum three new pinned SSH sessions, 30 minutes total from the first reserved session, and at most 30 minutes staging API maintenance. Session reservations are durable before connection attempts; failed connections consume their slot. No automatic connection or export retry.
- Expected additional provider spend: $0. Provider requests: zero. No provider subscriptions, account changes or purchases.
- One backup, one migration dispatch, and at most one inspection or forward-recovery action inside the same session/time allowance. The allowance does not renew after failure.
- Before migration, recovery may restart the unchanged schema71 API only after proving the original snapshot still matches. After schema72 is committed, recovery must use the verified schema72 image and preserve new durable records. Never start schema71 code on schema72 or restore over new financial/authorization history.
- If recovery cannot safely finish within the allowance, stop and report the exact state. A failed/uncertain state never authorizes a new wallet attempt or relaxed admission checks.
- `payment-worker`, `native-observer` and `mailer` finish paused. No provider-enabled worker starts.

## Local evidence already available

The sealed artifact packet is `evidence/reliability/RSG-02/2026-11-23/native-window-artifact-6feb75ca9ac0-f9349db8`, index SHA-256 `475432774b5820fe701cd806c7f33b6abaf4784c6fea081a5e03bb1262f09d6e`. It binds the unchanged source, 309 Rust component tests, 34 storage checks, encrypted handoff tests, actual offline Linux build and 21 actual Linux startup/role checks. It is a local repair/artifact verdict, not complete RSG-02 or production certification.

The prepared controller is `proposals/staging-wallet-rollout/native_window_rollout.py`. Its final local controls result is `native-window-rollout-controls.json`, SHA-256 `cd4c8e2e3975d56c161b2d2b36e5a3c617578c2b00ba3c1ff812c60574de9671`: 14 offline unit tests plus five checks of the exact generated historical projection SQL against isolated PostgreSQL. Runtime source and all 174 controller dependency files are hash-bound. No real staging backup was used in those tests. The fresh actual staging clone remains a prerequisite within this requested execution.

The Windows Rust run exceeded its configured subprocess timeout before returning successfully. These results do not certify a strict process deadline, throughput or production capacity. The actual Linux startup and HTTP checks retained their separate existing deadlines.

## Explicit exclusions

No Turnkey, Alchemy, Paystack, AnChain or other provider calls. No device prompt, wallet creation, native-window/disposition admission, signing, private-key export, recovery authority, broadcast, funding, sponsorship, live billing, production change, DNS change or Git push. The ordinary API receives no operator database URL or provider key. The new staging-only operator family remains disabled and is not invoked.

After this foundation passes, genuine wallet execution still requires fresh provider evidence, its separately bounded execution allowance, native Turnkey approval, independent reconciliation and the customer's saved-passkey possession proof. Existing policy/method approval is retained and will not be requested again.

Approval of this exact request authorizes only the staging foundation actions and bounds above. Its SHA-256 and the actual founder response must be recorded before any SSH connection. No execution authority is inferred from this document's presence.
