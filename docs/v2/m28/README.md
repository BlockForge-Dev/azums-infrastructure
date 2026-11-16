# V2 M28 - Recovery engine and Financial Failure Lab

Status: LOCAL RECOVERY/FIXTURE ENGINEERING VERIFIED. NATIVE CHAIN, REAL PROVIDER/ERP, INDEPENDENT REVIEW, HOSTED/PRODUCTION AND FULL M28 ACCEPTANCE REMAIN OPEN.

M28 builds assigned, evidence-backed operator cases over the existing M18 payout, M23 sweep, M25 CCTP, M26 obligation, M27 receipt, M16 webhook and M14/M15 indexer state machines. A case is an administrative investigation record. It cannot declare a payment failed, release principal or gas liabilities, create another asset attempt, authorize a signer, refund funds or establish native/ERP settlement.

The V2 roadmap requires uncertainty preservation and an operator workflow for supporting evidence and safe resolution/escalation (criteria 88-89). Its supplied text shows item 87 without a definition; this remains a source-document ambiguity rather than an invented requirement. BR-047/048 require assigned recoverable exceptions and durable processing; BR-050 supplies the explicit target of at least fifteen repeatable fault scripts. M28 implements eighteen local experiments. They exercise actual local HTTP/SQL/process behavior over synthetic financial fixtures, not live blockchain/provider incidents or independent acceptance.

## Use the recovery workspace

Open **Recovery workspace** at `http://127.0.0.1:18080/` (separate sandbox: port 18090).

1. Open a case with a supported subject type and exact subject ID, a reason and a safe idempotency key. The opening actor becomes its assigned owner. Original source evidence and SHA-256 are frozen; exact request replay returns the original case and changed input conflicts.
2. Inspect the current source state, original snapshot, latest recorded snapshot, their hashes and links to supporting source APIs. Lists are bounded metadata views and explicitly require a current observation. A delivery acknowledgement, customer ledger assertion and local issuer statement remain different facts.
3. Assign an active, eligible MFA member; append investigation notes; record a refreshed observation; or escalate. Every successful action requires the current case revision and appends an attributed, immutable event with its own raw payload digest. Stale case revisions fail atomically.
4. When available and separately authorized, request lookup of the original payout, sweep payout, CCTP transfer or receipt identity. For a dead-letter webhook with an enabled endpoint, replay the original logical delivery and immutable event body through the existing outbox/inbox path. These commands use the original state machines and their existing authority, lease, dispatch and reservation guards.
5. Resolve only when the current retained source provides a qualifying local result. Pending, unknown, in-transit, disputed and unproven states cannot be resolved by an operator assertion. A valid receipt proves an as-of issuer statement; an acknowledged fixture delivery proves receipt by that local receiver; neither becomes actual customer credit, ERP delivery or native settlement.

Resolved cases remain historical. If supporting evidence later changes, the detail view reports `SOURCE_CHANGED_NEW_CASE_REQUIRED`; open another case for the new incident. Earlier resolutions and original snapshots cannot be rewritten to disguise the change. M28 does not silently reopen a financial instruction or resurrect an old customer approval.

## Access and limits

All seven roles and appropriately scoped keys can read with `organization:read` and `outcomes:read`. This recovery read scope includes the retained supporting source evidence described by the case. Changes require `outcomes:write` and an MFA human in owner/admin/developer/operator/finance. Keys, approvers and auditors cannot create, assign, annotate or resolve cases. A payment lookup additionally requires `payouts:write`; webhook replay requires `webhooks:write`. Finance access to investigation notes does not confer payment or webhook execution authority. Existing organization suspension restrictions remain enforced.

No service-key scope is added; the allowed set remains 25. Source snapshots are bounded to 128 KiB. Complete case-event exports reject above 1,000 events or 1 MiB instead of silently truncating an audit history. Lists expose up to 200 metadata records. Existing request sizes, actor/key quotas and pool bounds remain unchanged. Recovery admission queues before acquiring the organization transaction lock, and authorization is refreshed under that lock.

Migration 23 adds `recovery_cases` and append-only `recovery_case_events`. It preserves original subject/reason/capture/creator/idempotency fields, requires monotonic case revisions, retains resolution and prevents deletion or event edits. Applied migrations 1-22 must remain byte-identical. Database archives precede local activation; catalog validation is not an exercised restore. No down-migration, volume reset or unverified older binary rollback is provided.

## Repeatable Failure Lab

Run the full local case/API suite:

```powershell
python tools/check_v2_m28.py
python tools/check_v2_m28_contract.py
python tools/check_v2_m28_schema.py
```

Run one isolated scenario against an already running local fixture environment:

```powershell
python tools/failure_lab/payout_ack_loss.py
python tools/failure_lab/outbox_replay.py
python tools/check_v2_m28.py --scenario indexer_gap
```

Each invocation creates fresh fixture resources. Individual scripts save results beneath a unique `failure-lab/<scenario>/<run-id>/` directory; they do not overwrite a previous result. Authentication material and protocol-only private keys stay in ignored `.local` storage. No scripts should be pointed at live environments or supplied real asset keys. See [scenario runbooks](runbooks.md) for expected evidence and allowed next actions.

The eighteen experiments cover payout acknowledgement loss, absent outcome, worker exit, pending result, confirmed failure and reorg; signer rejection; sponsor denial; delayed CCTP attestation; unknown sweep; webhook acknowledgement loss and outbox replay; indexer gap and modeled RPC outage; receipt acknowledgement loss and absence; manual invoice exception; and changed evidence after administrative resolution. Reports link original subject/attempt identities, observed source states, financial holds, immutable case events and explicit verification scope. A missing response or absent record alone never becomes a confirmed economic failure.

## Recorded local validation

The final Linux workspace passed **77 Rust tests** with every copied source input compared by raw hash. **136 selected API/browser groups** passed, including 21 M28 API groups, all eighteen fault scenarios, eight recovery browser groups and the selected identity, webhook, payout, treasury, CCTP and signed-receipt regressions. Actual response/request schemas, original snapshot/event digests, 180 paths/222 operations, unchanged 25 key scopes, formatting, warning-denied Clippy, refreshed dependency audit and artifact credential scans pass. The M27 regression retains thirty auditor reconstructions and exact signed CSV bytes.

Evidence: [Rust tests](../../../evidence/v2/m28/rust-tests.json), [API checks](../../../evidence/v2/m28/api-checks.json), [schema checks](../../../evidence/v2/m28/schema-checks.json), [Failure Lab invariants](../../../evidence/v2/m28/invariant-report.json), [retained case/source traces](../../../evidence/v2/m28/recovery-scenarios.json), [browser checks](../../../evidence/v2/m28/browser/browser-checks.json), [engineering checks](../../../evidence/v2/m28/engineering-checks.json), and [local source/release binding](../../../evidence/v2/m28/release.json).

The local annotated release is `v2-m28-fixture-local-v0.1.0`. The binding is a separate commit after the tested source commit; it records both runtime/test image identities, fourteen ready services and all twenty-three exact Git/database migration checksums per environment. The archives precede activation and remain ignored; their catalogs were checked, while restore was not exercised. The receipt regression rerun used a bounded ninety-second Docker customer-helper allowance after an initial thirty-second setup timeout; [harness note](../../../evidence/v2/m28/regression/m27-api/harness-note.json). Hosted CI and remote publication have not been performed.

## Acceptance boundary

All native/provider, actual ERP/vendor, customer/finance/legal and independent review gates remain separate. Local invariant reports are evidence from this repository's synthetic suite, not external auditor acceptance, a live RPC failover drill, a restored production backup, a production incident response or a financial guarantee. M28 adds no billing, customer financial credit, automatic asset signing, automatic treasury delegation or native transaction broadcast.

Next engineering milestone: **M29 - Subscriptions, metering and full billing ledger**, with the existing commercial/finance approval gates retained.
