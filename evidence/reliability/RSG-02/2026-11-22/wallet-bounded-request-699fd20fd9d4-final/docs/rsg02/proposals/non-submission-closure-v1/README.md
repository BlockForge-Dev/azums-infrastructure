# Direct resolution of the reserved-but-not-submitted case

**Withdrawn for the actual case.** The founder answered “Yes, or I’m unsure” when asked about approving the original Turnkey prompt. Requirement 2 below therefore cannot be satisfied. Do not create an owner non-approval witness or use this prototype to close the real attempt. Its eight synthetic model tests remain evidence of the withdrawn proposal only. The replacement [bounded-request/provider-state design](../bounded-original-request-v2/README.md) makes no claim about past human approval; it is a distinct policy requiring review before activation. No additional email is authorized or scheduled.

Status: **proposed and model-tested; not integrated or activated**. This is an amendment to the previous two-case continuation policy, not a provider rejection or a permission to retry an unknown payment. The founder's latest direction is to fix our own workflow, rather than make a support email a prerequisite. No further email attempt is authorized or scheduled.

## Actual defect

The old control consumed a reservation before the operator could execute the separate device helper. Its conservative closed state is `unknown` with `dispatch_attempts=1`. The retained closure script populated the misleading `provider_creation_attempts` field by summing this same **reservation** counter; it did not count actual submitted HTTP requests. The final pinned operator audit explicitly records zero helper submissions and no execution marker.

The accepted continuation logic handles an unreserved expiry or a matching provider REJECTED activity. It omits a reviewed reservation that never reached submission. Asking Turnkey support was one possible evidence route, not a Turnkey integration prerequisite. We should add the missing classification explicitly rather than leave this state permanently consumed or pretend a rejection exists.

## Exact permitted case and evidence

This first amendment is limited to old attempt `f1577464-b68b-43c1-abc2-da162d1b7f17`, founder tenant `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`, owner `163af4f1-ed18-4aad-ba8f-a791e2464c2e` and parent `60d45888-5f74-48f4-bfcf-104c6ff09050`. It is not a general bypass for unknown dispatches.

All of the following are required together:

1. The exact frozen operator record (SHA-256 `783d5abbbc90fd08db5e369ef0a6af54fd6f40fcefe258be0cc32e9ff893062b`) says the helper never submitted, has no execution marker, retains one consumed reservation, no active scope and zero native wallets. It binds original intent `72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7`. Changing or substituting that historical document blocks the case.
2. The owner explicitly reviews that account and confirms **no Turnkey create-suborganization approval for this exact attempt**. Saving the Azums customer passkey was a separate step and is not this creation approval. If the owner is unsure, the review does not pass.
3. The original request-submission window is closed, including Turnkey's one-hour past / five-minute future timestamp bounds. This alone is insufficient: already accepted activities do not expire. [Official activity lifecycle](https://docs.turnkey.com/api-reference/activities/overview).
4. A newly obtained authenticated provider snapshot, at most 60 seconds old, has complete activity/child/credential results, zero matching activities for either old case name, no original credential binding, unchanged original child inventory, the original root quorum and the platform reader outside it with no delegated allow policy. A full page, any matching/pending/failed/completed activity, unexplained child, changed authority or incomplete read blocks this case.
5. A fresh, exact owner decision binds the target IDs, original intent, pinned operator-record hash and `REVIEWED_NOT_SUBMITTED` classification, with at most 15 minutes validity. Its attributed approval reference/digest is not reused as wallet creation consent.
6. At live persistence, independently recheck the original guarded row, absence of an accepted resolution/customer wallet and no intervening attempt under a serialized organization lock. Ordinary services must not have write privileges to the operator-review records.

The six real reads already executed corroborate item 4 **as of 22 November 09:12 UTC**; they are stale for live activation now. They inform this review but are not silently reused as a fresh dispatch allowance. A later live check needs its own reviewed budget and occurs only when the owner/operation are ready. No time window is opened by approving this local amendment.

## Authority and persistence

Record `REVIEWED_NOT_SUBMITTED` as a new append-only disposition referencing the retained guard and evidence. Keep the old guard's `unknown` state, count one, timestamps and events unchanged. This records the historical distinction between reservation and submission; it does not rewrite the original uncertainty or assert a provider REJECTED activity.

The disposition permits consideration of **one separately approved continuation**, not automatic dispatch. Retain the one-workspace/one-active-candidate limits and durable one-shot reservation. A new candidate, customer registration/intent, explicit creation approval, customer/device possession and independent ownership proof remain mandatory. No reused old passkey scope, funding, transfer, signing, export, recovery or reusable CREATE policy is added. Future ambiguous or possibly dispatched requests remain held and must reconcile their originals.

## Trust decision that must be reviewed

This route relies on a **reviewed historical operator witness plus the owner's confirmation**, corroborated by current authenticated provider records and the closed submission window. Software can bind those records and enforce the decision; it cannot cryptographically prove a human's past non-action. It must not be labelled provider-confirmed non-submission or used for a case with no positive execution audit. Provider support confirmation is an alternative if that trust basis is not accepted, not a mandatory step imposed without explanation.

The [local executable model](decision.py) passes [eight tests](test_decision.py), including missing owner review, changed historical evidence, stale/incomplete snapshots, changed targets, open request windows and contradictory provider effects. Every result has `dispatch_allowed=false`; the model is not imported by Azums, writes no database and calls no provider. Its synthetic owner reviews are labelled test fixtures and are not actual approvals.

Reproduce: `python docs/rsg02/proposals/non-submission-closure-v1/test_decision.py`.

If this exact trust/policy amendment is approved, integrate it into the existing Rust/private operator and immutable SQL controls, test real database concurrency and existing financial regressions, then present the exact staging change for review. No privileged public endpoint is proposed. No live deployment, database mutation, provider query, new creation or signing is approved by this local model.
