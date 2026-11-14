# V2 M18 — Payout transaction engine

Status: LOCAL DEVELOPMENT PAYOUT SLICE VERIFIED. NATIVE TRANSACTIONS, LIVE SIGNING/BROADCAST, REAL PAYOUT VERIFICATION AND FULL M18 ACCEPTANCE REMAIN OPEN.

This engineering slice adds immutable same-chain payout instructions for Solana USDC/USDT and Base USDC. It follows requirements 56–58 in the [V2 roadmap](../../source/v2/05_Milestone_Roadmap_and_Definitions_of_Done.pdf), BR-025–BR-027 and BR-035 in the [BRD](../../source/v2/02_BRD_Complete_Stablecoin_Infrastructure.pdf), and section 7 of the [architecture](../../source/v2/04_Technical_Architecture_and_Integration.pdf). Earlier releases, applied migration bytes and evidence remain intact.

These are **development protocol envelopes, not native Solana/EVM transactions**. No real recipient address, customer asset key, blockchain signature, RPC submission, principal balance, live fee quote, real finality or financial settlement is created or verified. M11/M14/M15 live acceptance and independent signing-safety review remain open. The local simulator shares the development host/database trust domain; it is not an independent provider. Business/provider work remains deferred under the existing sequencing decision.

## Try it

Start the existing stack with `python tools/dev_stack.py up`, open http://127.0.0.1:18080/ and sign in with MFA. Choose **Payouts**. An owner/admin enables test payouts using the revisioned control. A current M12 provisioned fixture wallet and M11 strict customer protocol binding are required.

Create an instruction with a unique merchant reference, exact allowlisted token, fixture recipient reference, token amount, native-unit fee cap and test network scenario. Source and recipient references cannot be blockchain addresses. The UI converts decimal input to raw units using string operations; the backend validates exact u64 or uint256 bounds through the pinned registry. No floating point, implicit conversion or fee deduction from the principal is used.

Inspect the instruction, then **Approve test template** with an owner/admin/approver MFA session. Service keys cannot perform this approval. The template binds organization, environment, payout and wallet IDs, binding/control revisions, exact asset/version/token, recipient, principal, fee estimate/cap, source reference, sequence, fixture blockhash, expiry and scenario. Operator approval alone neither signs nor submits anything.

Save the displayed public template as JSON. Run the existing customer helper in its ignored key directory:

```text
python tools/signer_customer_fixture.py approve-payout CUSTOMER TEMPLATE.json
```

The helper mounts only that customer's development protocol key into an ephemeral customer CLI container. Paste its returned customer/provider signed envelope into **Customer-approved signed envelope**, then select **Verify and queue test payout**. The API verifies both Ed25519 signatures and exact template equality before storing the immutable envelope. Keys are never pasted into the dashboard. The signer adapter has no database credentials; API/worker/lab have no customer or provider private protocol keys. The lab receives only the pinned public verifier key.

Refresh to inspect modeled submission, confirmation and finality. **Look up original submission** schedules a read-only lookup; it never resubmits. The immutable event inspector retains payload hashes, approved identity, signed bytes, source reservation and dispatch history.

## Authority, reservations and recovery

Instructions are tenant/environment scoped and idempotent. The same key and normalized economics return the same retained instruction; changed economics or reused merchant references conflict. Lists show the latest 200 instructions/events. `payouts:read` and `payouts:write` are explicit service-key scopes. Human approval is separate `payouts:approve` authority available only to MFA owner/admin/approver sessions. Only owner/admin sessions change the payout control. Permission and control changes never rewrite old signed templates.

One unresolved approved instruction reserves a fixture source wallet. This serializes its sequence across assets. It is a workflow reservation, **not a verified token balance, spend budget or gas reservation**. Solana templates bind a random development blockhash marker; Base templates bind a monotonic database sequence. Neither is a real chain blockhash/nonce allocation or replacement algorithm. M20 financial authorization/budgets and M21/M22 sponsorship are separate future work. Risk/KYT is not represented as cleared.

Before dispatch, the worker locks the tenant and checks current creator membership/key scopes and expiry, human approver membership, connected signer revision and unpaused control revision. The authorization decision linearizes at durable dispatch claim. A revocation after that point cannot establish that an external effect was prevented; the original identity must be reconciled. Reads of historical outcomes remain available after local authority changes.

Dispatch identity, signed digest and owner are committed before HTTP. Only one durable dispatch is allowed per payout. A ten-second lease fences completion. A worker exit after dispatch or any uncertain transport/response leaves `unknown_outcome`, holds the reservation and cannot queue another submission. Missing lookup evidence is not proof of non-execution. Recovery must inspect the original fixture identity; there is no force-success, force-failure, retry-broadcast or replacement endpoint. An authority-held signed instruction may remain reserved for later operator investigation; these fixtures do not certify a live cancellation workflow.

Unsigned/unsubmitted fixture templates expire without renewal. A signed-envelope replay returns the same stored envelope and cannot extend its deadline. An already dispatched unknown does not become expired merely because its approval elapsed. Completed/failure evidence releases its fixture reservation; no customer credit or merchant invoice acknowledgment is implied.

## Simulated network evidence

The authenticated lab accepts a fully verified envelope only after a matching durable dispatch exists. It stores one immutable envelope per economic identity and fixture wallet sequence. The fixed development scenarios model normal submission, response loss after commit, pre-submit unavailability, indefinite pending, confirmed failure, unfinalized reorg and a worker crash after dispatch. Network reads classify elapsed development time as submitted/confirmed/finalized; this clock model is explicitly labeled and is not live chain finality evidence.

The worker compares every returned template, identity, signed digest, fee and environment to the approved bytes. Unexpected/regressed evidence cannot silently become final success. Reorg observations move to manual review while earlier events remain retained. Terminal lookup does not authorize another transfer. Native chain transaction decoding, signed-byte verification, fee/rent estimation, real balance checks, Solana blockhash expiry and Base nonce/replacement handling remain live-acceptance gates.

Migration 13 adds payout controls, sequences, instructions, immutable state events, durable dispatches and the immutable network fixture store. Do not modify migrations 1–13 once applied. Activation backs up both databases and checks archive catalogs; full restore and measured recovery remain untested. M17 binaries are incompatible with migration 13; use a compatible image or separately restored database, never delete active volumes to downgrade.

## Validation and remaining gates

The final source passes **46 Rust tests and 273 runtime/browser groups**: 18 M18 API groups, eight payout Chromium groups and 247 previous regressions. All 71 copied application/manifest/migration files match the freshly recompiled Linux test image. Formatting, warnings-denied all-target Clippy, pinned workflow lint, 97-path/118-operation contract parity and strict actual-evidence schemas pass. The refreshed audit covers 253 packages and 1,509 advisories at `4ef2df8e806a65e2f1ecc14f56f51249062b23d6`, with no vulnerabilities/warnings or ignored advisories. Independent Node/OpenSSL verifies the customer/provider development-envelope signatures; this is not native transaction or independent custody certification. Known local credentials and private key encodings are absent from non-ignored artifacts. Hosted CI and deployment were not performed. Run `python tools/check_v2_m18.py`, `node tools/check_v2_m18_browser.cjs`, `python tools/check_v2_m18_contract.py` and `python tools/check_v2_m18_schema.py`. The API harness checks real local concurrency, worker exit, actual HTTP timeout, independent Node/OpenSSL signatures, authority revocation, all seven roles and exact integer bounds. Browser recordings begin only after MFA; credentials remain in ignored `.local` fixtures.

Full M18 requires an actual customer-controlled external-signed payout on both networks and every eligible asset, independently reviewed signing safety, native signed transaction verification, independent live lookup/finality and provider acceptance. Hosted HTTPS/SMTP/DNS, Hostinger deployment, independent security/financial assessment and formal commercial acceptance remain open. The source documents' stop condition—no live payout before signing-safety review—is preserved. M19 batch payout orchestration is next in engineering sequence.

Evidence: [API checks](../../../evidence/v2/m18/api-checks.json), [payout snapshots and signed envelopes](../../../evidence/v2/m18/payout-scenarios.json), [browser checks](../../../evidence/v2/m18/browser/browser-checks.json), [engineering checks](../../../evidence/v2/m18/engineering-checks.json) and [local release binding](../../../evidence/v2/m18/release.json).
