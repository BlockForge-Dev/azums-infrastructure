# Original wallet outcome: genuine readback completed, closure unresolved

On 22 November 2026, founder approval `call_9deced6506be469e9d815fed876520e8` authorized the [bounded readback](WALLET-ORIGINAL-READBACK-APPROVAL.md). The invocation began at **09:12:00 UTC / 10:12:00 Lagos** and completed six read-only Turnkey requests without retries. Its optional seventh query was not applicable because no original activity was found. The single-invocation allowance is consumed.

## Observed facts

| Check | Genuine provider observation |
| --- | --- |
| Authenticated parent | Original parent `60d45888-5f74-48f4-bfcf-104c6ff09050` |
| Platform reader | Authenticated outside the original one-person root quorum |
| Delegated allow policies | None observed |
| Parent activity inventory | Five activities, below the full-page bound; no status/type filter |
| Activities matching either closed-case child name | Zero |
| Current child inventory | One historical control child; unchanged from the retained original inventory |
| Original customer credential bound to any child | Zero |
| Customer-controlled wallet ownership | Not proven; no matching child was found |
| Current live database state | Not queried or changed |

The five parent activity types include the historical completed control-child creation, account/user/policy setup and policy deletion. That historical child is not the founder's customer-passkey wallet and must not be substituted for it. No additional wallet was created by this check.

Private results: `.local/rsg02/20261121T222247Z-5e023960/wallet-original-readback-c177d5d493/validation.json`. The raw provider bodies remain in that directory, not in public evidence. Query bodies, response hashes and the original frozen plan digest are retained privately; credentials and authentication stamps were not logged. Actual invoice/credit usage was not independently metered. No provider signing, submit endpoint, permission mutation, purchase, subscription, VPS access, database connection, deployment or push was performed.

## Why this did not automatically unlock creation

The retained operator record states that the helper was never executed, no device prompt opened and no creation submitted. The database had nevertheless consumed its dispatch reservation and conservatively closed the guard as `unknown`. A reserved allowance is not evidence of a provider submission.

The locally accepted continuation protocol currently admits only an expired **unreserved** predecessor, or an exact authenticated terminal **REJECTED** activity with complete matching no-effect evidence. This case is neither: its reservation is consumed and there is no matching activity ID to read or reject. The six genuine queries corroborate the retained non-submission history, but the protocol intentionally does not infer conclusive no effect from absence alone. No rejection/activity ID may be fabricated, and the old count/status cannot be reset to make it fit.

This is now a specific closure-evidence gap, not a reason to repeat provider readiness tests or ask for another customer passkey. The old attempt remains held and there is no authorization for a new creation.

## Concrete next step

Seek an authoritative provider clarification for this exact parent, child name, intent hash and original time window: whether any creation was accepted or remains capable of completing, and what evidence reliably establishes non-submission/no effect when no activity ID exists. The [prepared support draft](TURNKEY-ORIGINAL-CASE-INQUIRY.eml) includes those identifiers and observations. It contains no API keys, authentication stamps, customer credential IDs or raw provider records. **It has not been sent.** Turnkey publishes `support@turnkey.com` for support requests on its [pricing/support page](https://www.turnkey.com/pricing).

Provider confirmation would be evidence for a separately reviewed append-only disposition of the old case; it would not itself reset the guard or authorize creation. If a different operator-attested non-submission closure is proposed instead, it must be presented as a change to the current two-case policy with its trust assumptions and require explicit founder review. It cannot be slipped in as a test fix or described as provider-confirmed evidence.

After an accepted disposition, the remaining real-wallet steps are still separate: a compatible restricted staging release and database authority separation, a frozen new candidate/intent and budget, fresh customer authorization, native device approval, one unfunded creation, original-result reconciliation and customer ownership proof. No reusable provider creation or signing permission is granted by the readback approval.

## Verdicts

- Authenticated bounded provider readback: **PASS** for the six executed queries.
- Matching original provider activity / customer-bound child: **NOT FOUND** in the returned complete bounded inventories.
- Conclusive closure under the existing policy: **UNRESOLVED**.
- Live database reconciliation, new creation and customer ownership: **NOT EXECUTED**.
- Full wallet acceptance and production readiness: **NOT ACCEPTED**.

Turnkey documents that accepted activities do not expire and that changing a submission timestamp creates a new activity. This diagnostic therefore never resubmits the old request or treats local expiry as provider cancellation. [Activity lifecycle and signed-request validity](https://docs.turnkey.com/api-reference/activities/overview).
