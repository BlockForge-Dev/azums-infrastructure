# Workflow reliability run begun 19 November 2026

Status: engineering reliability checks passed after test-harness corrections.
Native financial integration acceptance remains open. Page rendering, provider
connectivity, local state-machine tests and genuine financial execution are
separate claims.

## Scope and environment

Routine hosted checks use the independent QA customer account and its own MFA.
The founder's login, passkey and staff permissions were not used. Hosted staging
still runs application source `0ec3492835cb030abba9cb33857433d1ce36f127`; this test
run starts from repository source `116f9bf3a138799858cfdee68bc960da617c4acc` with
test-runner changes recorded separately. Production remains unchanged.

The product state-machine checks run in two newly named local Docker projects,
with new databases, environment-specific test secrets and protocol-only signer
fixtures. They never use the hosted database or provider credentials. Synthetic
addresses, approvals and chain events stay in these isolated tests. They do not
appear as genuine customer balances or payments on staging.

The exact local runtime image and executed test-file hashes are recorded in
`local-products.json`. Test containers are stopped after the run; local database
volumes and ignored private logs are retained. No volumes are deleted.

## Hosted observations

- Alchemy: both configured networks identify correctly; finalized/head reads,
  transaction retrieval, six-decimal USDC observations and WebSocket notifications
  passed. Subscriptions were closed. Public network activity was not attributed
  to a customer payment, and one provider's finality report is not independent
  finality certification.
- Turnkey: authenticated non-root service identity passed. No creation permission,
  customer passkey, provider workspace, signature or transfer was created.
- Paystack: TEST API access passed. The original verified paid receipt and paid
  term remain. Recurring acceptance and new purchases remain closed; the earlier
  exact renewal-price mismatch has not been repaired or rounded away.
- AnChain: configuration is present. No new credit-consuming screening request
  was made. Previously collected reference-address intelligence does not establish
  customer sanctions clearance or Base/testnet coverage.
- The three actual worker heartbeats and independent one-off watchdog were fresh.
  The native observer correctly reported that no customer wallet exists.
- Short-lived QA API-key creation, scope rejection, rotation, old-key rejection,
  metadata secrecy and revocation passed. Both temporary keys were revoked.
- Direct reads of eleven unconnected financial endpoints returned HTTP 503.
  This confirms fixture fallback is blocked; it does not constitute a working
  financial workflow.

## Product acceptance matrix

| Product | Reliability checks | Genuine workflow still required |
| --- | --- | --- |
| Account, tenancy and team | Password/MFA, tenant isolation, membership/seat limits and original invitation replay | Hosted invitation-email delivery is not re-exercised by this run |
| Wallet provisioning and balances | Creator-only resume, lost acknowledgements, durable one-attempt admission, expiry, unknown results and customer-control boundaries | First genuine customer passkey, approved one-off creation, control readback and account-specific balance observation; USDT remains unconnected |
| Collections | Destination/asset binding, retained attribution, duplicate events and signed webhook delivery | Native receiving destination, actual customer deposit and verified settlement |
| Merchant checkout | Immutable order, exact amount, partial/late/duplicate payments and expiry | Native backend-issued destination and QR, actual payment and finality |
| Payouts | Exact customer approval, durable dispatch, inclusion evidence, replay and uncertain results | Customer-authorized native transfer and observed finality |
| Batch transfers | Independent child intents, partial completion, conserved totals and duplicate prevention | Native child transfers and genuine mixed-result reconciliation |
| Treasury | Possession proof, reviewed manual sweep, immutable approval and reconciliation | Accepted native transfer path and customer-authorized execution |
| Solana gas sponsorship | Separate customer/company signatures, lamport budgets and concurrent limits | Actual sponsored transaction and fee observation |
| Base gas sponsorship | Account/domain eligibility, separate authorization and wei budgets | Accepted smart-account/paymaster integration and actual fees |
| Cross-chain | Two-leg orchestration, delayed/invalid attestations, replay, recovery and one completed workflow | Genuine CCTP burn, verified attestation, mint and destination finality |
| Compliance | Risk admission, reviewer permissions, blocked decisions and dispatch checks | Supported customer-network screening and authoritative sanctions/review decisions |
| Verified Outcomes and receipts | Conserved allocations, fulfillment acknowledgements, receipt verification and independent reconstruction | Evidence from accepted native customer workflows |
| Recovery | Original-attempt inspection, unknown-state preservation, incident scenarios and safe closure | Native-operation reconciliation and separately approved customer-controlled key recovery |
| Billing and subscriptions | Exact integer amounts, concurrent grants, callbacks/reversals, invoices, grace, cancellation and quota enforcement | Accepted exact-price subscription creation, renewal, provider failure/grace and invoice lifecycle |
| API keys, webhooks and SDK | Genuine key lifecycle; scoped transport, no redirect credential forwarding, no automatic write retry; isolated webhook authenticity/replay | Genuine financial event generation and external merchant webhook acceptance |
| Public website and email | Form validation, privacy/CSRF, idempotent submission, independent receipt/support delivery and unknown SMTP acknowledgement handling | This local TLS test does not certify Zoho deliverability or long-term uptime |
| Admin and operational monitoring | Staff/customer audience separation, bounded record projections, permissions, worker stale/degraded recovery and measured heartbeats | A customer test account cannot establish an authenticated hosted staff session or perform privileged administration |

The local suite results for each row are listed in the executed-results section.
The native integration requirements above remain open even when their local
fault scenarios pass. Test-network funding/signing and production activation are
outside the existing unfunded wallet approval.

## Defects and corrections

The initial unrestricted frontend run failed four asynchronous DOM assertions.
The same assertions passed with two Vitest workers and passed again with the
worker cap in the normal configuration. Assertions and their timeouts were
preserved. The test configuration now limits concurrent jsdom workers to two.

Three older fixture runners inspected hardcoded Docker project names. They now
derive those names from the selected local/sandbox configuration, so custody
boundary checks inspect the actual isolated stacks rather than another run.
The product financial processing code was not changed.

The initial Base sponsorship suite failed its short-expiry setup: it created a
12-second authorization, produced a signed packet, and only then waited for Docker
workers to stop. The retained payout expired unsigned with zero dispatches. Its
deadline was 23:14:19 UTC and its recorded expiry was 23:14:25 UTC on 19 November.
The test now stops workers before issuing that authorization and explicitly
checks accepted-but-undispatched state before waiting for expiry. The deadline,
signature rules and retained-liability assertions were not weakened. A full
Solana rerun passed all 20 groups and the Base rerun passed all 22 groups, with
both schema validations passing. This confirmed the setup-clock diagnosis. The
original failure remains recorded.

The corrected suites use a second pair of new local stacks on different loopback
ports, so stopping their workers cannot interfere with treasury or later tests.

The published M30 SDK is not compatible with current staging credentials:
`sdk/typescript/src/index.ts:23` only accepts `azums_test_` credentials. A local
constructor check confirmed that a staging-format credential is rejected before
transport, without using a real key or issuing an HTTP request. Its passing
transport/typing suite is scoped to that frozen SDK. The connected frontend uses
separate generated real-service contracts. A real-service SDK must be generated
and accepted against the current Rust API; changing only the key regex would
leave the legacy financial contract mismatch unresolved.

The bounded hosted repeatability check made five reads of each of five customer
endpoints. All 25 returned HTTP 200; route medians were 199-211 ms and observed
route maxima were 340-530 ms. With only five samples per route, the reported p95
is that route's maximum observation, not a production latency guarantee. Missing
and incorrect Paystack signatures both returned HTTP 401, and the receipt
records remained exactly unchanged. A diagnostic harness comparison was corrected
to exclude fresh per-request IDs while retaining every receipt field.

## Executed results

The selected results comprise **356 check groups across 21 local product suites**.
The original Base failure is retained; its corrected full rerun is selected.
Both sponsorship reruns used the same financial runtime image as the initial run.

| Local suite | Groups | Result |
| --- | ---: | --- |
| M09 Account/onboarding and tenant isolation | 11 | PASS |
| M10 Asset identity, exact amounts and RPC guards | 10 | PASS |
| M11 Signer and key boundaries | 12 | PASS |
| M12 Wallet provisioning and recovery | 13 | PASS |
| M13 Receiving-destination bindings | 12 | PASS |
| M14 Solana observations and replay | 15 | PASS |
| M15 Base observations and finality | 16 | PASS |
| M16 Collections and webhooks | 18 | PASS |
| M17 Merchant checkout | 22 | PASS |
| M18 Payouts | 18 | PASS |
| M19 Batch transfers | 20 | PASS |
| M20 Financial limits and authorizations | 20 | PASS |
| M21 Solana gas sponsorship | 20 | PASS |
| M22 Base gas sponsorship | 22 | PASS |
| M23 Treasury | 22 | PASS |
| M24 Risk and compliance controls | 14 | PASS |
| M25 Cross-chain orchestration | 16 | PASS |
| M26 Verified Outcomes | 18 | PASS |
| M27 Signed receipts and auditor reconstruction | 13 | PASS |
| M28 Recovery and Failure Lab | 21 | PASS |
| M29 Billing and collection accounting | 23 | PASS |

Additional passing checks: 132 Rust tests; two separately executed PostgreSQL
suites; 81 frontend tests; TypeScript and frontend build; three generated-contract
checks; 12 gateway/renderer/device/website Node tests; seven SDK transport groups;
12 SMTP groups; 11 website/email groups; two supplementary fork/reorg suites;
and 13 actual captured-response schema suites. Recovery includes all 18 Failure
Lab scenarios. A passing schema or fixture workflow is not native execution.

The fresh hosted checkpoint confirmed Alchemy, Turnkey and Paystack TEST access,
three fresh worker heartbeats, a fresh independent watchdog and unchanged
financial/wallet/creation counts. AnChain remained configured but was not probed
again. All four owned test projects have zero remaining containers; their eight
database/signer-state volumes are retained. Production execution stays disabled.

The local workflow run began at `2026-11-19T23:25:43.664622+01:00` and finished
at `2026-11-20T01:09:26.084023+01:00` (Africa/Lagos).
The complete task also included the earlier unit/build and hosted checks.

GitHub-hosted CI remains a separate gate. All seven jobs for test bundle
`2060037c0de794f99ccd77522dda9b872e7ca58a` did not start because of the
account billing/spending limit; their executed step count is zero. The exact
annotations are retained in `hosted-ci.json`. No hosted CI pass is claimed.

## Evidence

Sanitized reports are in
[evidence/workflow-reliability/2026-11-19](../evidence/workflow-reliability/2026-11-19/).
Private account credentials, MFA seeds, cookies, private keys and raw operational
logs are excluded. Recorded PASS values apply only to their stated test scope;
no production reliability percentage or availability guarantee is inferred.

## Repeating the isolated product run

Build a current-source `azums-local` image with the pinned Dockerfile and Cargo
lockfile first. Supply the offline vendor context if using
`infra/Dockerfile.offline`. Then run:

```powershell
python tools/check_product_workflows.py --image azums-local:YOUR_TEST_IMAGE --run-id YOUR_UNIQUE_RUN_ID
```

The run ID must be a lowercase name containing letters, digits or hyphens. The
runner reserves new local/sandbox test namespaces, refuses an already-started
run, checks the loopback ports before startup, and stops only its own stacks.
Secrets and detailed logs stay under `.local/reliability`. It retains database
volumes for inspection. The older fixture suites share some mutable check
collections; the published module counts are derived from each module's actual
PASS lines rather than cumulative shared lists.

The hosted checks require the independently authenticated test account described
in [testing access](engineering/testing-access.md). They do not require founder
sign-in. They do not authorize provider wallet creation, funding, signing, a new
subscription or production activation.
