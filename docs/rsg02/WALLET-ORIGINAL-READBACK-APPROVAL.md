# Next operation: read the original Turnkey result

Executed once on 22 November 2026 under founder approval `call_9deced6506be469e9d815fed876520e8`: six authenticated queries, zero matching original activities, unchanged child inventory and no original customer-credential binding. [Result and remaining closure requirement](WALLET-ORIGINAL-READBACK-RESULTS.md). This one-invocation budget is consumed; the unused seventh conditional read does not authorize another invocation. The original proposal below is retained as its execution scope. No database write, wallet creation, device prompt or VPS access occurred.

## Why this review is required

The founder's [RSG-02 request](<C:/Users/hp/.codex/attachments/67846db5-13c7-4c7f-b6de-a24358c89577/Pasted text.txt>) says:

> Use the actual Hostinger VPS and existing provider accounts once their corresponding external-action approvals are obtained.

It also says:

> Do not interpret approval of this engineering assignment as approval to spend money, modify live infrastructure, deploy publicly or sign transactions.

The next action contacts the existing provider account. This packet asks for its bounded query allowance only. It does not request another enrollment/passkey, reset a guard or authorize creation.

## Exact target and credentials

- Retained attempt: `f1577464-b68b-43c1-abc2-da162d1b7f17`.
- Azums tenant: `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8`; owner `163af4f1-ed18-4aad-ba8f-a791e2464c2e`.
- Turnkey parent: `60d45888-5f74-48f4-bfcf-104c6ff09050`.
- Exact retained intent SHA-256: `72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7`.
- Read the original frozen public-registration plan locally and use only the existing local `platform_staging` API credential. Its public key must match its P256 key, its parent binding must match, and authenticated readback must show it outside the original root quorum. No root/customer signing key is read or copied.
- Expected original parent root is `97c7d707-69c2-4a17-9bca-0e9b5cf67f2e`, quorum one. An unexpected delegated allow policy or changed quorum stops the diagnostic.

## Fixed provider budget

One invocation of [the read-only operator](../../tools/rsg02_wallet_reconcile.py), at most **seven** authenticated requests to `https://api.turnkey.com/public/v1/query/…`:

1. `whoami`.
2. `get_organization_configs` for the original parent.
3. `list_policies` for that parent.
4. `list_activities`, with limit 100 and no status/type filtering.
5. `list_suborgs`, with limit 100.
6. `list_suborgs`, filtered by the original customer credential ID, with limit 100.
7. Only if there is one matching closed-case activity: `get_activity` for its exact returned identifier, to compare authoritative readback.

Fewer than 100 entries are required in each inventory; a full/malformed/duplicate/foreign page stops instead of being described as complete. No automatic pagination or extra call is authorized by this budget. Queries may observe either historical case name, but cannot substitute an earlier or unrelated child for this customer's wallet.

Expected incremental charge: **US$0.00**; proposed maximum additional charge **US$0.01**. No provider wallet signatures, new wallets, plan changes, purchases, top-ups or transaction broadcasts are requested. API authentication stamps are generated locally; they are not provider wallet-signing activities. Private account tariffs and actual usage are not independently verified. Stop rather than knowingly exceeding the allowance; do not claim that this diagnostic reads or enforces a provider invoice cap. [Public pricing](https://www.turnkey.com/pricing).

Each network operation has an eight-second socket allowance; the invocation checks a 90-second total query deadline and a two-megabyte response bound. A suspended/unresponsive workstation can overshoot wall time; this is not a certified hard real-time limit. No retries on authentication failure, rate limit, redirect, timeout, malformed data or lost response. An exclusive local execution receipt is written before dispatch, so the prepared invocation cannot be run twice silently.

## Data, outcome and rollback

Only allowlisted summaries and hashes reach stdout. Provider response bodies/public registration stay in private local storage, and API keys, request stamps and private key material are never logged or included in public evidence. Provider access/audit logs may record these reads.

No SSH/VPS access, database connection or write, deployment, push, permission creation/revocation, wallet creation, funding, transfer, recovery or device prompt. There is no financial rollback mutation. On any failure, close the connection, retain evidence and keep the original guard consumed; do not retry.

If the original activity is found, report its exact identifier, status, intent agreement and independent readback for review. A completed activity is not yet customer ownership proof; a rejected activity is not automatically a new creation authorization. If it is absent, the outcome stays held. This diagnostic cannot fabricate a rejection, resolve the live database, grant a continuation or cancel a provider activity. The guard data consulted is the retained 20 November record, not a fresh staging database read.

Turnkey documents that existing activities do not expire, and changing the submission timestamp creates another activity. Therefore this tool uses query endpoints only. [Activity lifecycle](https://docs.turnkey.com/api-reference/activities/overview), [activity inventory](https://docs.turnkey.com/api-reference/queries/list-activities), [all-policy query](https://docs.turnkey.com/api-reference/queries/list-policies).

## Local validation and source boundary

Ten isolated tests passed, using generated test P256 credentials and mocked HTTPS. They exercise signed query bodies, the seven-request ceiling, rejection of every unreviewed/mutation method, redirects/403/429, response size, total deadline, invalid/duplicate/full inventories, changed parent/root/policy, conflicting direct readback, unknown-result holds, one-time execution and redaction. No real provider request was made. The first sandbox run hit a Windows temporary-directory ACL restriction; the same tests passed under the approved local filesystem escalation, without weakening ACLs.

Operator SHA-256: `0d30a1b295a246e857300689b0d4f99c94711c799c7a6a90e26daba8f0218880`.

Test SHA-256: `61e7131acd1788eb3ab9e09abbb01107f519128cfaa316931f790c1a15ae8631`.

These two operator/test files supplement the previously accepted local source. The 862 inputs in the sealed continuation packet remain unchanged. No Rust/TypeScript/SQL application file is changed by this readback preparation, and the earlier immutable packet is preserved.
