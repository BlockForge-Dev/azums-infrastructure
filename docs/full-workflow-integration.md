# Full workflow implementation

This work continues the provider-connected staging deployment. Completion means
genuine customer/provider flows, authoritative Rust financial state, exact asset
amounts, visible failure/reconciliation states, and matching customer/admin views.
Passing unit tests or a connected provider credential is not that completion.

Current priority: complete the [wallet-first customer flow](wallet-first-workflow.md)
before activating billing or the other financial products. On 20 November the
founder approved the bounded replacement case and saved its genuine passkey.
Preparation and one reservation succeeded, but incomplete Chrome helper readback
stopped device execution. The scope is closed; complete authenticated provider
inventories found zero new children and no creation activity for either exact
case. No new signing or money authority was granted. See the
[closed wallet checkpoint](staging-wallet-activation.md).

The next native financial slice adds exact USDC encoders, customer-signature
verification and correlated finalized-receipt observations inside the existing
Rust provider crate. It does not enable financial endpoints or post ledger credit.
See [native USDC implementation and remaining acceptance](native-usdc-workflow.md).

## Implemented in this slice

- Customer session, verified email, MFA and exact-owner checks protect the new
  manual wallet passkey handoff. The Lovable wallet dialog prepares the public
  attestation, then clearly waits for a separate wallet approval. No customer
  private key reaches Azums and no provider creation request is sent by that API.
- The scope is the one previously approved unfunded staging workspace and attempt
  in `staging-wallet-activation.md`. A unique durable attempt binding prevents a
  replacement enrollment, changed target, expiry extension or automatic retry.
  Replay returns the original record. Retired automatic creation stays closed.
- The private operator exports the exact frozen public intent and its digest. It
  can arm only while the original customer enrollment is valid, the reviewed
  provider root is unchanged, parent delegated policies are absent, and a recent
  independent watchdog heartbeat exists. Its expiry is the earlier of fifteen
  minutes and the original customer's enrollment expiry. The absolute UTC/Lagos
  deadline must be displayed before device approval and dispatch.
- One committed reservation precedes the single manually authorized provider
  operation. An expired or uncertain allowance cannot retry. The application
  receives no reusable creation credential or new Turnkey policy.
- Read-only resolution checks the original activity type, complete frozen intent,
  exact parent and device owner, activity and approval timestamps, the genuine
  `SIGNATURE_SCHEME_TK_WEBAUTHN` vote, complete before/after child sets and original
  customer-only root/wallet bindings. An API-key vote is insufficient. Additional
  children, changed policy/root, late approval and contradictory evidence block
  acceptance. Unknown history is retained; a later result is appended separately.
- Customer reconciliation binds the verified original accounts without submitting
  any signing request. Manual root-control verification is based on authenticated
  provider configuration and device-approval evidence. It is not described as a
  fresh signing-denial test. Signing and financial execution remain separate.
- The independent staging systemd timer closes expired reservations and removes
  the original one-off intent artifact. It makes no provider request. Closing a
  local allowance does not cancel an already submitted provider activity; unknown
  results must be reconciled. No newly granted provider permission exists to leave
  behind or revoke. The existing founder root passkey is not copied or removed.
- A dedicated native observer reads only already-admitted customer accounts,
  checks current customer-control metadata, and stores genuine Alchemy testnet
  observations. It never provisions, signs, broadcasts, infers spendability or
  credits a ledger. Each poll handles at most two due accounts. Empty accounts do
  not cause provider requests. Unavailable evidence never becomes a zero balance.
- Payment, email and native-observer workers record actual poll heartbeats.
  Infrastructure shows fresh/degraded/stale/not-observed states; successful polls
  are not labelled successful payments. Detailed admin records and customer wallet
  balances refresh periodically. No CPU, backup, indexer or screening metric is
  invented. Cancelled subscription setups are excluded from unresolved queues.

Additive migrations 0039 and 0040 retain existing migration bytes and financial
records. There are no new public privileged admin endpoints or expanded staff
grants. Staff records continue to require the explicit platform-read grant.

## Device boundary

The founder must sign into the customer workspace with their own MFA and create
their own wallet passkey. An agent-controlled virtual authenticator on staging is
not acceptable evidence of customer ownership. The reviewed operation is one
unfunded `CREATE_SUB_ORGANIZATION_V8` under the already approved parent; no signing,
export, broadcasting, funding, recovery or production authority is added.

The existing parent device owner was independently read as
`97c7d707-69c2-4a17-9bca-0e9b5cf67f2e`. Read-only historical provider activity
confirmed the real WebAuthn vote scheme and intent structure; those reads created
no activity or permission. Exact intent, reservation, expiry, activity and cleanup
evidence must still be recorded for the new attempt. Software availability is
not a claim that a customer passkey or new provider workspace already exists.

## Full platform acceptance still to execute

| Workflow | Acceptance required |
| --- | --- |
| Customer wallet | Genuine customer passkey, exact one-off device creation, ownership/control readback, balance observation, dashboard visibility and timeout cleanup |
| Collections and merchant checkout | Real backend-issued destination and QR, exact amount/asset/expiry, partial and duplicate payment handling, genuine finality and webhook delivery |
| Payouts and batches | Customer-bound exact transaction authorization, durable dispatch, verified inclusion/finality, limits, replay and unknown-result reconciliation |
| Treasury and sponsorship | Reuse accepted native transfer path, actual fees and budgets, customer approval and no false success on execution failure |
| Cross-chain | Genuine burn, attestation verification, destination mint/finality, delayed and unknown outcomes; count one completed workflow |
| Compliance | Actual supported-network intelligence/sanctions evidence, authoritative risk decisions and review, no testnet/mainnet or Base inference |
| Billing | Exact subscribed fee and account/customer binding, explicit quote/renewal consent, genuine checkout, cancellation, invoices, replay and grace rules |
| Verified Outcomes and recovery | Evidence from accepted native workflows, actual authorization and reconciliation; no fixture success promoted into real records |
| Operations and support | Genuine worker/event/incident/ticket data, appropriate staff permissions, customer-visible outcomes and tested failure paths |

The pending native money workflows cannot inherit authorization from this
unfunded one-off wallet test. Test-network funding/signing requires a separately
reviewable bounded test scope. Live-money activation and production billing retain
their existing provider, tariff, security and regulatory gates.

## Validation

Local PostgreSQL coverage includes passkey handoff/replay, a changed credential,
retargeting, unique admission, expiry, unknown-result preservation, immutable
device owner and resolution, cross-tenant rejection, no premature activation,
watchdog closure and worker-health recovery. The existing commercial and staff
authorization regressions remain mandatory. Genuine hosted device creation,
staging worker liveness and customer browser acceptance are recorded separately
after execution; local synthetic provider evidence is never called a live result.
