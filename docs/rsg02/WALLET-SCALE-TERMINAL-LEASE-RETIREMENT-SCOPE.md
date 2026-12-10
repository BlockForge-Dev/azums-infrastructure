# Exact terminal wallet pilot lease retirement

The staging attempt for scope `a03d90c8-0776-4a37-8bf7-09e3770790b5` stopped before admission. Its independent closure confirmed zero durable dispatches, disabled and ready staging admission, the provisioner role closed, the worker and private runtime settings absent, and the original Turnkey policy inventory restored. The retained terminal pointer still prevents a fresh lease from arming. This operation retires that exact pointer after verifying those host conditions again.

## Proposed operation

- Use one pinned Hostinger SSH connection of up to 180 seconds. This scope authorizes the two filesystem operations below and read-only staging checks. It carries a zero-provider-call and US$0 provider-charge budget.
- Verify the exact prior closure, audit scope, code pins, terminal lease and cleanup record. Read the current staging role, donor configuration, readiness, owned worker and transient-settings presence. Confirm there are no records dispatched for the exact old approval. Confirm the on-host retained provider closure matches the independently verified receipt, with zero allow policies.
- Under the existing global and exact scope locks, publish an archive of the exact `/run/azums-staging-wallet-scale-pilot/active.json` bytes to `/opt/azums/rsg02/wallet-scale-pilot/ffcc206de81e410a7dec349c0347ac0b0c1ccb16f39ae5f5ec5a80db94c9780e/terminal-lease-archives/a03d90c8-0776-4a37-8bf7-09e3770790b5/active.json`. Verify the archive before removing the matching live pointer. Use an exclusive publication so an existing archive is never overwritten.
- Preserve the original scoped lease, cleanup record, watcher journal, provider receipts and frozen wallet intent. Keep the staging role and API closed. No wallet, API key, provider policy, database authorization or fresh lease will be created by this operation.

If interrupted before archive publication, the live pointer stays in place. If interrupted after publication, the original bytes in the existing archive are checked before the matching pointer can be removed. A lost connection keeps its attempt receipt and requires a separately authorized verification of the same scope. A different live pointer always holds.

## Approved invocation

The founder must explicitly authorize this exact scope. The local launcher defaults to inert. After approval, run the following from the Azums workspace with the verified hashes of this document and launcher.

```powershell
python -B .local/wallet-scale-pilot/retire_terminal_pilot_lease.py --execute --approval-sha256 <approved-scope-sha256> --self-sha256 <verified-launcher-sha256> --approved-response "Approve exact terminal lease pointer retirement"
```
