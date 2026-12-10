# Wallet creation: immediate execution priority

Updated 23 November 2026. Founder direction: focus on wallet creation.

Latest position: [the schema-69 enrollment preflight failed safely](ENROLLMENT69-PREFLIGHT-RESULTS.md).
No replacement approval or customer registration was issued. Cleanup and a
bounded readback passed. The [corrected client-UID continuation](WALLET-ENROLLMENT69-CLIENTFIX-APPROVAL.md)
is prepared after 27 offline checks and awaits its own exact execution approval.
The first failed runner and every old once marker remain closed and preserved.
The earlier prepared request below is historical; do not run it again.

## Current verified position

No accepted customer-controlled wallet has been created. The approved staging
repair is installed at schema 69. The preceding read-only check found no enrollment or creation guard for
candidate `ca25da64-0a28-4d4c-91d6-fcd2b32d3670`, and no native wallet account
for the founder workspace. Its preparation expired; do not retry the old runner,
extend that approval, or delete its records. The older unknown creation guard
also remains preserved.

The schema-69 replacement repair passed its local tests and has a verified Linux
artifact. [Release evidence](preparation-replacement-linux-result.json) records
295 Rust tests, 20 actual Linux startup/role checks, preservation across 171
original tables in a retained-copy migration, and 20 offline rollout tests.
These checks do not establish genuine wallet ownership.

## Critical path

1. **Completed:** the approved [staging repair rollout](preparation-replacement-staging-result.json)
   passed after its fresh encrypted backup and isolated schema-68-to-69 restore.
   All 217 original tables and sequences were verified, Lovable UI and identity
   mounts were preserved, and the API is ready. No provider query or wallet creation occurred.
2. **Prepared, awaiting separate approval:** the [replacement enrollment executor](WALLET-ENROLLMENT69-APPROVAL.md)
   passed 35 offline checks against the installed-image boundary. It must collect real preflight metadata
   before consuming the one permitted replacement: exact tenant/runtime/network,
   frontend handoff, runtime-only watchdog, visible founder session and recent MFA.
   Its provider and device workflow remains unexecuted.
   Fresh provider-read, replacement-record and configuration authority is required;
   previous expired allowances cannot be reused. Do not open the short window
   until the founder and controlled browser are ready.
3. **Customer registration:** under the separately reviewed finite preparation,
   save the customer's genuine passkey and freeze the stored public request.
   Show the full request hash, exact workspace, allowed operation and effective
   expiry before seeking creation consent. No invented request hash or expiry.
4. **One exact unfunded creation:** only after explicit exact-intent consent and
   the founder's native Turnkey device approval, admit the durable one-attempt
   guard and submit the reviewed request once. No reusable creation permission,
   platform signing key, funding, transfer or private-key export. An uncertain
   response must be reconciled instead of resubmitted.
5. **Ownership acceptance:** independently read back the activity, child workspace,
   customer root/quorum, supported account addresses and Azums binding. Record
   the result and cleanup evidence. Demonstrate a fresh customer credential
   assertion through the reviewed flow; a displayed address alone is insufficient.
   Verify no unexpected additional child workspace and no platform signing/export
   authority. Remove temporary scope and verify API health and paused workers.

## Creation acceptance checklist

- [ ] Exact reviewed tenant and customer are bound throughout the operation.
- [ ] Genuine customer passkey registration and subsequent ownership proof pass.
- [ ] One provider activity and one accepted child workspace are reconciled.
- [ ] Customer-only root/quorum and Solana/EVM account derivations are verified.
- [ ] No additional child workspace or reusable Azums creation permission exists.
- [ ] Original unknown guard and expired preparation history remain unchanged.
- [ ] Temporary activation is closed, cleanup is evidenced, and the wallet is unfunded.
- [ ] All final identifiers and sanitized evidence are retained in a new packet.

Wallet creation acceptance does not certify funded transfers, all signing paths,
recovery, other RSG-02 products or production readiness. Those retain their own
acceptance gates. The next action is the existing wallet-repair rollout decision,
not a broader product deployment.
