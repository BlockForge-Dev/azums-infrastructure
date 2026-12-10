# Security and tenant isolation

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**PASS within the executed local scope; no independent security or provider approval is claimed.**

Commands: `python tools/check_staff_auth.py`, `python tools/check_local_funded_workflows.py`, `python tools/check_local_lab_boundary.py`, `python tools/secret_scan.py`, offline Cargo tests/Clippy and cached `cargo audit --no-fetch --no-yanked --json`. The audit uses the existing cached advisory database, so newly published advisories are outside this offline result.

Customer and staff cookies remain distinct audiences. Organization ownership cannot become staff authority. Existing current memberships, API-key scopes, MFA, tenant-bound lookups and compound financial identities remain enforced. The normal-service HTTP drill checked all 74 native methods at the authentication boundary, plus the approved restriction reader and denied read-only mutation/customer access.

## Approved restricted administrative workflow

The exact proposal received founder approval for local implementation. Migration 0065 adds no grants and changes no real organization. A separate current `internal.organizations.restrict` grant, platform-read permission and staff MFA within five minutes are required. Operator grants/revocations retain immutable history and invalidate sessions. Existing sessions are not silently upgraded.

The five-state lifecycle serializes on the organization row, binds the expected revision, reason, case, actor and request identity, stores exact original replay results, and commits audit/status/history atomically. Two reviewers cannot both overwrite one revision. Missing/stale MFA, revoked capability, customer cookies and API keys fail. An audit-storage failure rolls the entire transition back. Restored grant/restriction histories reject mutation.

This scope cannot sign, export keys, broadcast transactions, increase fee budgets, clear unrelated holds or revive closed financial attempts. Under Review/Restricted/Suspended block new admission; read/monitoring evidence survives. The existing Lovable UI requires review and organization confirmation, prevents duplicate clicks and preserves the same original intent after lost connectivity. No real staff identity received this capability.

## Credential and provider boundary

QA-generated secrets remain in ACL-protected ignored directories. Public evidence contains no cookie or signing credential. The legacy aggregate administrative-writes flag remains false for general admin mutations; only the dedicated restriction capability authorizes this bounded action. Normal API/worker feature graphs exclude `local-lab` and the `cfg(test)` identity harness. Test endpoints cannot target remote providers; the default service has no mounted provider configuration during capacity/restart checks. The credential gate scans non-ignored text source for its documented patterns; it does not certify binary artifacts or absence of every possible secret. The SDK webhook runtime was independently compiled from the frozen source into a temporary directory and byte-compared before acceptance; its SHA-256 is d16905938bddcf5a27e564931471daabd0ac725ee0ccb3d6bf7a6b5d6676ddac. The separate SDK typecheck is also recorded in the final gate. The final website quota burst completed inside one measured database-clock window in 1.247 seconds, with five HTTP 200 results and one 429; the limiter remained unchanged. Its raw proof is `.local/hosted-mail-qa/d623b5cb/website-rate-window.json`.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
