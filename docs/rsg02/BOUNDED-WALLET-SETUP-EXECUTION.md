# One unfunded customer wallet: tested repair and bounded setup

Status: PREPARED FOR ONE COMBINED EXECUTION DECISION. Not approved or activated.

This combines the [reviewed local policy proposal](BOUNDED-WALLET-SETUP-POLICY.md),
one API-only staging repair, fresh original-result reconciliation, one real
device-approved creation, provider ownership/account readback and saved customer
passkey proof. The earlier execution explicitly prohibited a third preparation
and has expired. It cannot authorize this changed preparation policy.

## Tested artifact

* Source: `943ecdab33bea97f62f9cdff167b0a93fda59e61bb40c94d88d6032a101bc646`.
* Policy SHA-256: `028af872183c371c4b075d86a89b34178d5a1bf3944a36237e93a7dab776f1dc`.
* Exact scope: `docs/rsg02/proposals/setup-session/scope.json`; all three possible
  preparation, window and disposition IDs are fixed there. No substitute IDs.
* Immutable packet:
  `evidence/reliability/RSG-02/2026-11-24/bounded-wallet-setup-943ecdab33be-293a7895`.
* Packet index SHA-256:
  `d44619983c17b9ee28f60090f84da7e476f8d0d75ede870fa17dda176b4f6dd0`.
* Actual portable image:
  `sha256:a3813a836b6348eb01deea0616d45ee7317a216180f283507b9d6aaf235c8477`.
* Archive SHA-256:
  `5f82b28b71225c5d48cd72ed360f3cdb74e44498674179e8c2a6fe6ae50cad3c`
  (41,332,224 bytes).
* Linux executable SHA-256:
  `634d2a26d12a4c6737f69de737697e5ef184d2ba2ecb06effc8d8adb046dd5fc`.

Local evidence: 309 Rust tests on identical source, 74 isolated SQL guard and
concurrency checks, 54 helper tests, four actual PostgreSQL rollout-projection
checks, real cleanup/expiry/DPAPI subprocess checks, 24 actual Linux runtime
checks and a successful portable-image load with complete configuration/layer
comparison. The 309-test stage was cached from the first source-identical run;
its completed test log, failed 40-minute build-controller result and later owned
child termination are preserved separately. The final cached build succeeded in
325.966 seconds with minimum measured free storage 4,808,372,224 bytes, above its
3.5 GiB continuous reserve. No production performance claim follows.

## Exact customer and operation

Founder: Obinna Victor, `founder@getazums.com`.
Organization: `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`.
Retained guard: `314db30e-3943-47f9-9409-8db7f479451b`.
Retained customer registration: `9742feda-e642-423e-b492-e6fbecb075f3`.
Turnkey parent: `60d45888-5f74-48f4-bfcf-104c6ff09050`.
Retained customer intent SHA-256:
`98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d`.
New append-only setup session: `f772447f-67d8-402d-bcf9-fe94cb65c45b`.

The sole provider write is ONE exact
`ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8`, approving one unfunded workspace
with the retained customer's sole root/passkey and the reviewed Solana/Base
account derivations. The founder completes the genuine Turnkey native approval
at `https://app.turnkey.com`; any PIN is entered only in the native popup.
The encrypted authorization is bound to that exact frozen request. No reusable
provider creation permission or credential is installed in the application.

## Execution bounds and enforcement

1. At most three pinned SSH sessions and 30 minutes for one encrypted actual
   staging-data backup, private isolated restore/upgrade proof and API-only
   schema73-to74 installation. Export bound: 256 MiB/300 seconds; local restore:
   15 minutes. API maintenance at most30 minutes. Preserve every original
   row/column value and sequence, Lovable UI, three ordinary runtime mounts and
   paused financial/indexer/mailer workers. The operator receives only the
   reviewed SELECT/INSERT grants on the two new append-only tables; runtime
   receives SELECT only. No real account receives a new role.
2. At most three further pinned SSH sessions for wallet preparation, creation
   and verification, each at most30 minutes and all clipped to the original
   execution deadline. Six SSH sessions/60 minutes maximum overall. No automatic
   reconnect after uncertain work. A conclusively unarmed transport may resume
   only within this same global session allowance and with preserved evidence.
3. Verify the genuine founder MFA/tenant session before issuing authority. Test
   the actual local cleanup subprocess first. Measure server/client offset and
   stop before authority if it exceeds30 seconds. Never adjust a system clock
   or extend an issued expiry.
4. At most three preparations in ONE immutable setup session lasting at most
   30 minutes. Each preparation lasts at most15 minutes and cannot exceed that
   session or execution deadline. Every later preparation requires complete
   database evidence that all earlier windows closed with zero reservations,
   dispatches, provider replies, resolutions or connected accounts. Missing or
   uncertain evidence blocks. An incomplete mapping with no window stays held
   until its original expiry. Original unknown history is never reset.
5. Each preparation repeats the existing fresh original-request reconciliation,
   parent identity/quorum/policy, child/credential inventory and clock checks.
   Original unknown outcomes still require the approved request-time evidence;
   absence of an activity alone never clears an uncertain dispatch.
6. The existing global unique financial reservation remains unchanged. Validate
   the encrypted capsule before reserving, then durably claim before ONE POST.
   Any reservation, dispatch or uncertain result blocks further preparations,
   even with unused credits. No automatic creation retry or second wallet.
7. Reconcile the original returned activity once. Require actual customer-only
   root configuration, no delegated signing/recovery override, exactly one child
   added and both accounts. Only then enable the existing restricted metadata
   reader. Bind those genuine accounts through the existing customer endpoint
   and require the saved customer passkey possession challenge. HTTP success or
   local fixtures never establish ownership.

Provider read command budget is40 per isolated operator session; that logical
counter is not an HTTP counter. The source-derived combined HTTP ceiling is
141 reads: up to3×8 preparation reads, up to111 reconciliation reads (including
bounded child pagination) and six customer-binding reads. The expected first
small-inventory path remains26 reads. One reconciliation command is included;
pending, partial or conflicting evidence remains held. No additional diagnostic
provider reads, Alchemy/AnChain/Paystack usage or paid upgrades are included.

Expected incremental provider spend: $0, ceiling $0.01. Stop before any required
purchase, upgrade or incompatible charge. No provider plan or credit purchase.
The overall execution deadline is60 minutes from the recorded execution decision;
the exact UTC and Lagos deadlines must be recorded before external work starts.

## Failure and recovery

Independent cleanup removes the exact temporary envelope key after handoff,
failure or expiry. A database watchdog closes the bounded window. No reusable
provider policy exists to revoke. Preserve every original record and result.
Never redispatch an uncertain effect or infer that a missing response means no
wallet exists. The previous two unused windows must be freshly verified closed
and never reserved before rollout/preparation.

Before migration74, the unchanged schema73 API may be restored only with state
proof. After migration74, recovery uses only the tested schema74 image, with
fresh original-data projection proof; never downgrade the schema or start the
schema73 binary on schema74. Workers remain paused. A fourth metadata-reader
mount is permitted only after the durable, provider-verified wallet resolution.

No production changes, push, mainnet, funding, gas spend, customer transaction
signing, key export, wallet recovery, broadcasting, purchases or money movement.
Local acceptance is complete for this repair; wallet/provider acceptance and
RSG-02 remain incomplete until the genuine checks above succeed.

Execution requires one explicit decision binding this exact request SHA-256,
scope SHA-256 and sealed packet index. This combined decision covers the changed
bounded-preparation policy and execution together; no separate policy-only
approval is requested.
