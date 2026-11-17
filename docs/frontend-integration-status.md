# Frontend integration implementation

17 November 2026. The user's instruction **“integrate”** authorized implementation following the four-document audit. Work is isolated on `frontend/lovable-rust-integration`; the authenticated application is not merged or publicly deployed. The subsequent public website release and its distinct hosting scope are recorded in [the launch record](go-live.md).

## Implemented arrangement

`apps/web` contains the redesigned React/TypeScript visual system and a TanStack Start Node renderer. The mock client, mock financial records, preview provider, global error capture and Lovable telemetry plugins are excluded from the application. Private resource views and actions use the actual Rust M30 contracts. No second database, replacement authentication provider, shared service key or frontend financial engine was introduced.

The local gateway serves one origin at `http://127.0.0.1:18080`: `/app` and its module pages go to Start; `/v1/*`, the exact OpenAPI/SDK downloads and operational backend routes go to Rust. The API's internal port and image are unchanged; only its published loopback port moves to 18083 through an additive Compose overlay. The renderer runs privately on loopback 18150. The existing database/volumes, workers and signer fixture remain in place. An independently selected sandbox uses 18090/18093/18160 and its existing distinct cookie name/upstreams.

The gateway forwards Origin, cookies, CSRF and environment headers to Rust unchanged and never substitutes an elevated credential. Customer cookies are removed before forwarding presentation requests to Node. Exact legacy asset names go to Rust; hashed React files, including `app.index-*.js`, go to Start. Unknown APIs retain Rust errors; unsupported admin/operator browser paths return 404.

Renderer HTML uses CSP hashes of its actual hydration-script text, including HTML parser newline/NUL normalization. The Rust API's existing CSP is preserved. Only the renderer permits inline styles required by the design/components; no third-party fonts/scripts are loaded. Router scroll restoration is disabled to avoid storing private routes or payer capability URLs in session storage. No hosting security exception is implied.

## Connected modules

| Module | Implemented frontend behavior | Explicit limit |
| --- | --- | --- |
| Identity and tenancy | Rust registration, email token verification/resend, MFA enrollment/confirmation, one-time recovery codes, MFA sign-in/recovery-code use, memberships, organization selection/creation, invitations and logout. | Email is the existing local fixture channel; no live Zoho delivery or alternative auth provider. |
| Overview | Backend organization counts and capability details, explicit unavailable balance and disabled live-execution cards. | No invented valuation, account balance, chart or transaction history. |
| Wallets | Real provisioning DTO/idempotency, listing/detail/reconcile, registry and external signer-binding surfaces. | Addresses are null, balances unavailable and fixture provisioning cannot accept funds. |
| Collections and checkout | Registration/destination/indexer operations, movements/unmatched/events, merchant settings and immutable payment-order operations. | No mock invoice/payment-link pause/resume semantics. |
| Public payer | Anonymous backend-issued token lookup; exact asset amount/version, backend expiry/time, revision, projection staleness and actual fixture state. | No address, QR code, wallet connection or claim of real payment verification. |
| Payouts and batches | Contract-defined requests, token conversion from selected registry asset/version, separate native fee caps, approval/signature submission and original-record inspection/reconcile. | Customer signatures must come from the existing external signing boundary; browser never creates them. Unknown results never retry automatically. |
| Treasury, financial controls, sponsorship and CCTP | Backend accounts/rules/proposals, policy/control/request/reservation/usage views and actions, source/attestation/mint operations. | Manual sweep only; lamports/wei remain native units; USDC-only CCTP; all execution remains synthetic. |
| Compliance, outcomes and recovery | Backend risk/KYB, obligations/allocations/acknowledgements/disputes/evidence and revision-controlled original-source recovery. | Case closure or customer assertions cannot establish chain settlement or release uncertain holds. No invented guardians/key recovery. |
| Billing | Catalog/subscription, usage, previews/invoices, exact USD-minor displays, ledger/costs/events/exports, credits/disputes and asynchronous collection/lookup operations. | Browser cannot call the provider callback through its client or mark invoices paid. |
| Developer, team and support | Real key issuance/list/revocation/rotation, fixture webhook registration/control/delivery replay, transaction diagnostics, members/invitations/audit and tenant-consent support operations. | No arbitrary webhook URL/send-test/HTTP-request-log endpoint; no staff impersonation or cross-tenant admin authority. |
| Website/docs | Updated public site with honest fixture boundaries, searchable actual 255-operation reference, unchanged Rust OpenAPI/SDK downloads. | This is not hosted certification or an independent usability study. |

The original layout, colors, typography, icons, tables, cards and responsive navigation are retained. Mock-only financial screens were replaced by connected resource views and backend-schema forms. Complex policy/signed-package fields use validated JSON inputs rather than inventing simplified financial contracts. This is a functional contract-oriented console; it does not claim every original demo interaction has an equivalent backend capability.

## Request, permission and amount boundaries

- Generated wire types and operation metadata are reproducible from unchanged `docs/contracts/v2-m30.openapi.json`; `--check` rejects drift across all 255 operations. Named and inline schemas are included. Envelope-only auth/session responses use exact handler-backed runtime decoders; other generic envelopes remain honestly generic.
- Browser reads use same-origin credentials, no-store and bounded query contexts keyed by principal/environment/org/operation/contract. Logout and tenant change cancel/clear cached work; a new org mounts a new product subtree. Private account data is not server-hydrated. Public checkout omits cookies, authorization and tenant headers.
- Scope/role filtering is presentation only. Rust still checks current membership, MFA, scopes, signer authority, revisions, TTLs, limits, quotas and payment/billing state. Registry read-like POST lookups do not advertise financial creation authority to auditors.
- Financial values remain integer strings. `parseUnits`/`formatUnits` use BigInt; six-decimal tokens, two-decimal USD minor, nine-decimal lamports and eighteen-decimal wei are separate. Excess precision and floating/scientific notation are rejected. No USD portfolio sum is calculated from token balances.
- No automatic mutation retries or optimistic settlement. Each idempotent operation gets one original identity. Ambiguous transport/server/contract failures lock the form, and a canonical payload digest retains the original identity across form/page changes in memory. This commitment is not browser-persisted financial state: after reload, inspect the backend's original customer/merchant record before another action.
- Generated schema metadata hashes the LF-normalized OpenAPI source, matching Git across Windows and Linux. Hosted CI found the original raw-worktree digest differed only because of CRLF; an actual-contract regression now compares both representations. The authoritative Rust contract and exact download bytes are not rewritten. The documentation labels this normalized digest explicitly.
- Original document downloads require a matching backend SHA-256 and preserve exact UTF-8 bytes. A digest match establishes integrity only, not native settlement, independent signatures or business fulfillment. No spreadsheet rewriting changes authoritative CSV documents.

## Validation evidence

Detailed local results and screenshots are intentionally ignored under `.local/frontend-integration/`; account passwords, MFA seeds/recovery codes, cookies, API keys and public checkout capabilities are not committed. The repeatable gates are in `tools/check_frontend_integration.cjs`, `tools/check_frontend_gateway.test.mjs` and `apps/web/src/**/*.test.*`.

The final successful gates are recorded below and in [local-validation.json](../evidence/frontend-integration/local-validation.json). Lint completed with zero errors and eight development-only Fast Refresh warnings. The configured GitHub workflow is an additional future hosted check; writing it does not establish a hosted CI pass.

- [x] Node renderer build and TypeScript checks.
- [x] 29 frontend unit/contract tests, including 66 retained actual M30 wires. Retained wire checks are separate from fresh integration evidence.
- [x] Gateway API/asset ownership and exact hydration CSP tests.
- [x] Frozen existing Rust workspace tests in an offline, unmounted disposable test container: 84 passed. No Rust source change is included.
- [x] Read-only preservation checks: both databases retain all 25 exact Git/file/SQLx migration checksums; original M33 fixture financial rows match the retained close.
- [x] Final full rendered acceptance run: 17 checks passed, including registration/MFA/invitations, all modules, authorization, partial checkout, lost acknowledgment, webhook replay, exact amounts/invoice display, tenant isolation, mobile navigation and logout.
- [x] Final source/secret scan and handoff inspection. Credential-pattern and known-private-value scans passed; desktop/mobile screenshots were inspected.

The original M33 close still contains 6 invoices, 62 canonical usage events, 11 journals and 28 ledger entries: debits/credits are both `708` USD minor, simulated collections `354`, and accounts receivable `0`. These are unchanged synthetic books, not real cash. Fresh integration scenarios create separate synthetic tenants/records; the entire database is therefore not claimed to be unchanged.

## Remaining backend/deployment gates

Real balances, genuine receiving destinations/QR, native settlement and live payments remain blocked by the existing backend capabilities. Hosted HTTPS origins, Secure-cookie behavior, client-IP trust/rate limiting, public ingress and production environment activation need the separate backend/security approval described in the audit. This work does not add those capabilities or enable mainnet.

A separate platform staff/admin console remains proposed, not implemented: the backend has no approved staff identity/RBAC, cross-tenant administration or incident-management API. Tenant support/team/risk/billing tools use existing tenant authority only. See the [admin capability assessment](frontend-integration-plan.md#separate-restricted-internal-admin-proposal).

Start/stop and rollback commands are in [apps/web/README.md](../apps/web/README.md). Rollback changes presentation/API publication only; it never restores a database snapshot over subsequent financial state or deletes volumes.

## Confirmed Azums logo

The user confirmed the green A mark after the initial integration. Its matching existing vector geometry is centralized in [azums-mark.svg](../apps/web/public/azums-mark.svg) and a shared BrandMark component for public navigation, the console, authentication and checkout. The same SVG supplies the browser favicon. Build/type checks and three rendered route checks passed, with no script/CSP errors or financial mutations. [Branding validation](../evidence/frontend-integration/branding-validation.json) records the changed source hashes; the earlier full integration validation remains the historical pre-branding snapshot.
