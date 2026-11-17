# Frontend routes, actions and actual Rust API mapping

> Implementation update, 17 November 2026: the user authorized integration. This document retains the pre-integration audit/design snapshot; see [current implementation and acceptance status](frontend-integration-status.md).

**Audit baseline: 7382b394fef1a5375b1d04d7d2815fed6530edf5, 17 November 2026. Proposed mappings; no integration implemented.**

Authority: [current OpenAPI](contracts/v2-m30.openapi.json), [router](../crates/identity/src/lib.rs), [tenant dispatcher](../crates/identity/src/operations.rs) and product handlers. All 255 registered method/path pairs match the snapshot. `O` below means `/v1/organizations/{org}`, with a verified active membership UUID. Resource placeholders must match the exact contract, not mock IDs.

EXISTS means implemented, mostly fixture-only capability, not live certification. COMPOSITE requires several authoritative resources. GAP has no equivalent operation and needs redesign/separate approval. Proposed /app URLs change frontend routing only after review.

## Every exported URL route

| Lovable route/file in src/routes | Proposed canonical URL | Backend counterpart and compatibility |
| --- | --- | --- |
| / (index.tsx) | /app | COMPOSITE: GET /v1/auth/me, /v1/organizations, O, O/developer/overview; permitted product lists. GAP: total USD balance, global transaction feed and FX/volume analytics. |
| /wallets (wallets.tsx) | /app/wallets | GET O/wallets/capabilities; GET/POST O/wallets; GET O/wallets/{wallet}; POST .../{wallet}/reconcile; signer bindings, registry, deposit destinations. GAP: balances, live addresses and persisted display-name editing. |
| /collections (collections.tsx) | /app/collections | O/collections, movements, unmatched, events, control and reconcile. Creation registers destination/stream, not a payer invoice. Optional invoice-kind O/obligations workflow is distinct from platform billing. |
| /checkout (checkout.tsx) | /app/checkout | O/checkout/capabilities/settings; O/payment-orders, details/allocations/events/reconcile. GAP: reusable link/session resources, link pause/resume/use counts. |
| /payouts (payouts.tsx) | /app/payouts | O/payouts and capabilities/control/events/approve/signed/reconcile; O/payout-batches and child flows. GAP: generic reject or actual free-form-address send. Batch UI is missing. |
| /treasury (treasury.tsx) | /app/treasury | O/treasury; accounts/{treasury}/confirm and disable; rules/evaluate/control; proposals/attach/release/events. Existing mode MANUAL_SWEEP_ONLY, not the mock balance-allocation workflow. |
| /gas (gas.tsx) | /app/gas | Both O/solana-sponsorship/* and O/base-sponsorship/*; Base account eligibility separate. GAP: monthly USD gas budget, real funding/spend certification and per-policy active toggle. |
| /cross-chain (cross-chain.tsx) | /app/cross-chain | O/crosschain-intents: capabilities/control/quotes/create/detail/events/attestation/cancel/mint-approve/mint-signed/reconcile. USDC-only fixture; source and mint authorization are separate. |
| /compliance (compliance.tsx) | /app/compliance | O/risk capabilities/control/screenings/cases/review/reviews/authorizations; onboarding KYB separate. GAP: arbitrary alert toggles/free-text clearance and vendor/legal certification. |
| /outcomes (outcomes.tsx) | /app/outcomes | O/obligations with allocations, acknowledgements, disputes, evaluate, events, evidence/receipts; O/evidence/*. No client evidence counter decides financial truth. |
| /recovery (recovery.tsx) | /app/recovery | O/recovery/capabilities/cases, case detail/events/actions. GAP: guardian quorum/customer-key recovery. Case closure does not settle or retry money. |
| /billing (billing.tsx) | /app/billing | O/billing catalog/subscription/usage/costs/preview/invoices/credits/disputes/collections/lookup/ledger/events/exports/reconcile/replay. GAP: real card/PSP browser checkout or mark-paid API. |
| /developers (developers.tsx) | /app/developers | O/keys/revoke/rotate; O/webhooks/control/deliveries/replay/receipts; developer overview/trace. GAP: arbitrary receiver URLs/send-test, recent HTTP logs. Rust /developers is PUBLIC documentation, so cannot become private key management. |
| /site (site.tsx) | /site | Public presentation with reviewed scope labels; existing Rust /site is legacy. Correct generic Base/USDT, unconditional live/non-custody and 100% claims. |
| /docs (docs.tsx) | /docs; public /developers alias | GET /openapi.json, /sdk/{name}, verified examples. Existing sample paths/units are incompatible. Keep SDK credentials server-side. |
| /pay/$linkId (pay/$linkId.tsx) | /checkout/{token}; optional /pay/{token} alias | Public GET /v1/checkout/{token}, credentials omitted. Only backend-issued token, no fixture slug/ID. Null address/QR and false live flags remain enforced. |

__root.tsx is a layout, not a seventeenth URL. No login/MFA/team/support/admin/batch route exists. Unknown-page handling and hidden chrome are not permission checks. Public payer routing must not make merchant checkout anonymous.

## All 31 mock-client methods

| Method | Actual operation / gap | Adapter requirement |
| --- | --- | --- |
| listWallets | GET O/wallets | Parse FixtureWalletList.wallets, not mock Wallet[]; preserve null address, binding and state; no balance invention. |
| listTransactions | GAP: no universal list | Compose separately identified authorized product resources. Developer trace currently accepts payout UUID only. Declare list bounds/completeness. |
| provisionFixture | POST O/wallets | Body customer_reference, network_id, binding_id, optional fixture_scenario; Idempotency-Key. Name/token are not request fields; result is asynchronous. |
| lookupFixture | POST O/wallets/{wallet}/reconcile, then GET | Original lookup only; no guaranteed resolution or new create. |
| listCollections | GET O/collections, movements, unmatched | Registrations/observations differ from receivable invoices. |
| createCollectionFixture | SEMANTIC GAP | Select/create destination and stream, then POST O/collections with destination_id/source_kind/stream_id/observed_account. Invoice obligation uses full OutcomeCreate(kind=invoice) with matching/ledger policies; never platform billing. |
| listPaymentLinks | GET O/payment-orders | Per-order immutable checkout paths, not reusable links. |
| listCheckoutSessions | Same orders, detail/events/allocations | No second invented session ledger. |
| createPaymentLinkFixture | POST O/payment-orders | merchant_reference, collection_id, amount, title, expires_in_seconds; amount is exact TOKEN DECIMAL string, not cents/raw; expiry 2-86400 seconds. |
| togglePaymentLinkFixture | GAP | No per-order pause/resume. Disable/redesign; never mutate status locally. |
| listPayouts | GET O/payouts/detail/events | Keep fixture states, revisions, reservation holds and original identities. |
| requestPayoutFixture | POST O/payouts | PayoutInput: wallet, merchant reference, pinned asset/version, fixture recipient, amount_raw, native max_fee_raw, scenario; stable idempotency. Not arbitrary address send. |
| decidePayoutFixture | Approve: POST .../{payout}/approve; reject GAP | Human MFA, expected_revision and TTL; exact customer/provider proof goes separately to /signed. Approval alone is not a completed transfer. |
| listTransfers | GET O/crosschain-intents | Preserve burn/attestation/mint, uncertainty, fees, expiry and authorizations. |
| requestTransferFixture | POST .../quotes, then POST O/crosschain-intents | Quote binds both wallets, USDC amount/fees/expiry; creation references quote_id and merchant_reference. Source payout and destination mint each require their own approval/signature. |
| checkTransferFixture | GET detail/events; explicit POST reconcile | Never progress on click, reburn or remint on timeout. |
| listGasPolicies | GET policies on both sponsorship families | Native units, revisions, expiry; no USD monthly aggregate. |
| listSponsoredTxs | GET requests/reservations/events/usage; billing costs if allowed | Separate modeled, held and actual costs; actual native spend is not certified. |
| toggleGasPolicyFixture | SEMANTIC GAP | Family control PATCH expects expected_revision/halted; not per-policy active. Policy changes are versioned POSTs. |
| setGasBudgetFixture | POST full native policy schema | Daily lamports/wei, full constraints/revision, owner/admin MFA. No silent conversion from monthly USD or automatic renewal. |
| listComplianceAlerts | GET O/risk/cases/reviews/authorizations | Keep blocked/unavailable/ambiguous source distinctions. |
| listComplianceControls | GET O/risk/control/capabilities | Supported fixture controls only. |
| resolveAlertFixture | POST O/risk/cases/{case}/review | clear_fixture/fixture_false_positive or hold/fixture_hold; independent owner/admin/approver MFA reviewer. No arbitrary free-text clearance/blocked override. |
| listOutcomes | GET obligations and evidence/receipts | Separate movement, matching, ledger assertions, business truth and receipt as-of scope. |
| recheckOutcomeFixture | POST obligation evaluate or receipt reconcile | Re-read retained sources; never set evidence observed=true locally. |
| listRecoveryCases | GET O/recovery/cases | Revision, original subject, operational status and allowed actions. |
| resolveRecoveryFixture | POST .../cases/{case}/actions | expected_revision/action/note/assigned_to; refresh/lookup/assign/escalate/resolve/replay differ. Source permissions apply; closure is not financial success. |
| listBillingPlans | GET billing catalog + subscription | Versioned illustrative tariff; not M09 unpriced onboarding profiles. |
| listUsageMeters | GET billing usage/preview | Canonical meters/allowances, not assumed API-call counters or gas allowances. |
| listBillingInvoices | GET invoice/detail/ledger/credits/exports | Original digest, exact USD minor units, tax, credits, due and fixture state. |
| payBillingInvoiceFixture | POST invoice collections; original lookup | Owner/admin/finance MFA, expected revision/scenario; retain pending/unknown. Only authenticated provider evidence books payment. Never call provider-callback from UI. |

## Behavior outside AzumsClient

| Export action/data | Existing counterpart or decision |
| --- | --- |
| Browser-generated key and read/write toggle | POST O/keys with exact scope array, sandbox environment and expiry. Rust issues secret; show once transiently, never persist, SSR-serialize or generate it in React. |
| Key list/revoke/rotate | GET O/keys, DELETE .../{key}, POST .../{key}/rotate; metadata/prefix on lists. No last-four field; do not invent one. |
| Receiver enabled toggle | POST O/webhooks/{endpoint}/control with expected_revision, enabled and fixture scenario; re-read persisted state. |
| Arbitrary external webhook URL | GAP: receiver is local_fixture. Node must not become an outbound delivery engine. |
| Send test toast | GAP: no dedicated send-test endpoint. Original delivery replay is different and requires a real delivery ID/revision. |
| Recent HTTP request table | GAP: tenant audit is not an HTTP latency/log feed. Operator logs are not a new browser API. |
| Local CSV buttons | View-only export may be labeled explicitly, escaped against spreadsheet formulas and bounded/completeness-aware. Backend immutable receipt/billing exports take precedence; do not call a local CSV signed evidence. |
| Outcome download | Backend evidence receipt/export with issuer/as-of/digest boundaries. |
| Guardian/quorum | GAP: no customer-key recovery scheme. Existing recovery is operational evidence management. |
| Fixed charts/USD totals/success rates | GAP: no authoritative valuation/analytics feed. Show unavailable or explicitly scoped source observations, never invented FX/reliability. |
| Workspace/profile/environment | GET /v1/auth/me memberships/permissions; POST logout. Fixed physical local/sandbox target; no live toggle or hardcoded persona. |

## Actual permission model

Use [role permissions](../crates/identity/src/lib.rs#L149), [scope intersection](../crates/identity/src/operations.rs#L63), tenant dispatcher AND module-level actor checks. The following is a routing summary, not an authorization implementation. MFA/email verification and active membership precede product access; foreign objects generally return 404.

| Area | Read | Additional write/authority checks |
| --- | --- | --- |
| Wallets/destinations | organization:read + wallets:read or destinations:read | Matching write scope; binding, capability and risk checks. |
| Signers | organization:read + signers:read | signers:write; management additionally owner/admin MFA. Public signed envelopes grant no key custody. |
| Collections/webhooks | organization:read + matching read scope | Matching write scope; original identity, idempotency/revision. |
| Orders/settings | organization:read + orders:read | orders:write. Public payer GET is a distinct token-only exception. |
| Payouts/batches | organization:read + payouts:read | payouts:write for creation/submission/reconcile; approval requires payouts:approve, human owner/admin/approver, revision/TTL/policy. Controls owner/admin. |
| Financial/treasury | organization:read + payouts:read | payouts:write AND human; management additionally owner/admin, treasury proof and mode. Finance is not automatically a policy editor. |
| Sponsorship | organization:read + payouts:read | payouts:write; management owner/admin MFA; eligible scoped keys can create requests. Fee authority is not asset authority. |
| Risk | organization:read + payouts:read | Mutations human; review payouts:approve + independent owner/admin/approver; other management payouts:write + owner/admin. |
| CCTP | organization:read + payouts:read | Most mutations payouts:write; control/cancel human. Mint approval/proof payouts:approve + human owner/admin/approver. |
| Outcomes/evidence | organization:read + outcomes:read | Ordinary changes outcomes:write; ledger acknowledgement/dispute actions independently require owner/admin/finance MFA. |
| Recovery | organization:read + outcomes:read | outcomes:write + owner/admin/developer/operator/finance MFA; source-specific permissions for financial lookup/webhook replay. |
| Billing | organization:read + billing:read | billing:write + owner/admin/finance MFA; keys read-only. Callback has separate MAC/timestamp authentication. |
| Support | organization:read + support:read | support:write + authorized human; owner/admin consent for exports, expiry/revocation and access checks. No staff impersonation. |
| Developer overview/trace | organization:read + payouts:read | Overview also wallets:read, orders:read, collections:read, billing:read. Trace currently payout-only. |
| Keys/team/audit | Exact keys:*, members:*, audit:read | Key/team mutations human; developer owns managed keys; owner/admin and last-owner/member safeguards. |
| Onboarding/registry/indexers | organization:read; chain/source-check read scopes as applicable | Profile/KYB owner/admin humans; plan also finance. Chain write scopes/source-check jobs:write; no real KYB/RPC certification. |

All seven tenant roles have baseline product reads. Owner/admin/developer/operator have broad creation rights; finance/auditor do not inherit payout creation; approver has payout approval. Assignable keys have 27 scopes, excluding payouts:approve, billing:write, support:write, keys:* and members:write. Key access is also bounded by the issuer's current active role, expiry and revocation. There is no staff/platform-admin tenant role.

## Wire types, amounts and coverage gaps

Generate from actual named AND inline schemas, allOf, literal false/null flags, response codes and per-operation idempotency/revision requirements. Wallet POST has a strict inline schema; an absent $ref does not mean no contract. Wallet detail uses the same wallets[] envelope as listing.

33 success responses are described only as Envelope containing request_id: identity/session, organizations/members/key listing/audit, onboarding and some capability/reconcile responses. Use exact handler-backed runtime decoders and propose schema-documentation refinement for review; do not redesign the underlying API. Five no-body mutation descriptions include empty-body and always-denied activation operations. Existing Node SDK covers 148 operations and rejects browser use; do not assume all 255 are supported by its credentialed constructor.

Auth me actually returns user identity/verification/MFA flags, organizations with IDs/status/roles/permissions and production_enabled=false. Login returns mfa_required=true and Set-Cookie, not a bearer/JWT response. Session endpoints need a separate first-party browser adapter because the server SDK intentionally rejects passwords/browser credentials.

| Unit/operation | Actual representation | Rule |
| --- | --- | --- |
| Asset | asset_id/version, exact network/mint/contract and decimals | USDC_SOL/USDT_SOL/USDC_BASE currently six decimals; no ticker-only selection, Base USDT or USDT CCTP. |
| Wallet | Network/customer/binding mapping | No invented exclusive token, balance, address, name persistence or custody certification. |
| Order create | amount positive exact decimal string | Parse using asset precision; read amount_raw/amount_decimal. Never send cents instead. |
| Payout/obligation/treasury | Raw-unit strings, per-schema bounds | BigInt locally, strings in JSON; pin asset/version and keep native fees distinct. |
| Solana gas | Lamport strings/bounded schema ceilings | SOL display nine decimals; not USD/token units. |
| Base gas | Wei strings/account eligibility | ETH display eighteen decimals; preserve all integers. |
| SaaS invoice | USD *_minor strings | Two decimals; company AR credit does not refund tokens. |
| Aggregate cards | No valuation feed | Group units; BPS/counts may be bounded display numbers, monetary totals may not become Number. |

Preserve raw state and provenance in every view model. Wallet includes queued/dispatching/unknown/provisioned_fixture/cancelled_authorization. Checkout separates awaiting/pending/partial/paid/overpaid/expired/late/wrong_asset/review fixtures. Payouts preserve original attempts and held reservations through uncertainty. CCTP retains separate source/mint identities. Outcomes separate chain, matching, ledger and business truth. PAID_FIXTURE, NO_PAYMENT_DUE and an unknown collection are not interchangeable.

## Exhaustive registered operation inventory

Generated from the audited OpenAPI and verified against Rust. The table lists all 255 operations. Full request/response schemas and metadata remain in the contract; permission and module checks above apply. Presentation/download/health/operator routes outside the tenant-contract inventory are discussed in the plan.

| Method | Actual path | Operation ID |
| --- | --- | --- |
| POST | `/v1/auth/register` | `post_v1_auth_register` |
| POST | `/v1/auth/login` | `post_v1_auth_login` |
| POST | `/v1/auth/logout` | `post_v1_auth_logout` |
| POST | `/v1/auth/verify-email` | `post_v1_auth_verify-email` |
| POST | `/v1/auth/resend-verification` | `post_v1_auth_resend-verification` |
| POST | `/v1/auth/mfa/enroll` | `post_v1_auth_mfa_enroll` |
| POST | `/v1/auth/mfa/confirm` | `post_v1_auth_mfa_confirm` |
| POST | `/v1/auth/mfa/verify` | `post_v1_auth_mfa_verify` |
| GET | `/v1/auth/me` | `get_v1_auth_me` |
| GET | `/v1/organizations` | `get_v1_organizations` |
| POST | `/v1/organizations` | `post_v1_organizations` |
| POST | `/v1/invitations/accept` | `post_v1_invitations_accept` |
| GET | `/v1/organizations/{org}` | `get_v1_organizations_org` |
| GET | `/v1/organizations/{org}/members` | `get_v1_organizations_org_members` |
| PATCH | `/v1/organizations/{org}/members/{member}` | `patch_v1_organizations_org_members_member` |
| POST | `/v1/organizations/{org}/invitations` | `post_v1_organizations_org_invitations` |
| GET | `/v1/organizations/{org}/keys` | `get_v1_organizations_org_keys` |
| POST | `/v1/organizations/{org}/keys` | `post_v1_organizations_org_keys` |
| DELETE | `/v1/organizations/{org}/keys/{key}` | `delete_v1_organizations_org_keys_key` |
| POST | `/v1/organizations/{org}/keys/{key}/rotate` | `post_v1_organizations_org_keys_key_rotate` |
| GET | `/v1/organizations/{org}/audit` | `get_v1_organizations_org_audit` |
| GET | `/v1/organizations/{org}/sandbox/jobs` | `get_v1_organizations_org_sandbox_jobs` |
| POST | `/v1/organizations/{org}/sandbox/jobs` | `post_v1_organizations_org_sandbox_jobs` |
| GET | `/v1/organizations/{org}/sandbox/jobs/{job}` | `get_v1_organizations_org_sandbox_jobs_job` |
| POST | `/v1/organizations/{org}/production/activate` | `post_v1_organizations_org_production_activate` |
| GET | `/v1/organizations/{org}/onboarding` | `get_v1_organizations_org_onboarding` |
| PATCH | `/v1/organizations/{org}/onboarding/profile` | `patch_v1_organizations_org_onboarding_profile` |
| PUT | `/v1/organizations/{org}/onboarding/plan` | `put_v1_organizations_org_onboarding_plan` |
| GET | `/v1/organizations/{org}/onboarding/kyb` | `get_v1_organizations_org_onboarding_kyb` |
| POST | `/v1/organizations/{org}/onboarding/kyb` | `post_v1_organizations_org_onboarding_kyb` |
| GET | `/v1/organizations/{org}/onboarding/kyb/{submission}` | `get_v1_organizations_org_onboarding_kyb_submission` |
| GET | `/v1/organizations/{org}/registry` | `get__v1_organizations_org_registry` |
| POST | `/v1/organizations/{org}/registry/resolve` | `post__v1_organizations_org_registry_resolve` |
| POST | `/v1/organizations/{org}/registry/convert` | `post__v1_organizations_org_registry_convert` |
| GET | `/v1/organizations/{org}/registry/source-checks` | `get__v1_organizations_org_registry_source_checks` |
| POST | `/v1/organizations/{org}/registry/source-checks` | `post__v1_organizations_org_registry_source_checks` |
| GET | `/v1/organizations/{org}/registry/source-checks/{check}` | `get__v1_organizations_org_registry_source_checks_check` |
| GET | `/v1/organizations/{org}/signers/catalog` | `get__v1_organizations_org_signers_catalog` |
| GET | `/v1/organizations/{org}/signers/bindings` | `get__v1_organizations_org_signers_bindings` |
| POST | `/v1/organizations/{org}/signers/bindings` | `post__v1_organizations_org_signers_bindings` |
| GET | `/v1/organizations/{org}/signers/bindings/{binding}` | `get__v1_organizations_org_signers_bindings_binding` |
| POST | `/v1/organizations/{org}/signers/bindings/{binding}/requests` | `post__v1_organizations_org_signers_bindings_binding_requests` |
| POST | `/v1/organizations/{org}/signers/bindings/{binding}/disable` | `post__v1_organizations_org_signers_bindings_binding_disable` |
| POST | `/v1/organizations/{org}/signers/bindings/{binding}/revoke-challenge` | `post__v1_organizations_org_signers_bindings_binding_revoke_challenge` |
| GET | `/v1/organizations/{org}/signers/operations` | `get__v1_organizations_org_signers_operations` |
| GET | `/v1/organizations/{org}/signers/operations/{operation}` | `get__v1_organizations_org_signers_operations_operation` |
| POST | `/v1/organizations/{org}/signers/operations/{operation}` | `post__v1_organizations_org_signers_operations_operation` |
| GET | `/v1/organizations/{org}/wallets/capabilities` | `get_v1_organizations_org_wallets_capabilities` |
| GET | `/v1/organizations/{org}/wallets` | `get_v1_organizations_org_wallets` |
| POST | `/v1/organizations/{org}/wallets` | `post_v1_organizations_org_wallets` |
| GET | `/v1/organizations/{org}/wallets/{wallet}` | `get_v1_organizations_org_wallets_wallet` |
| POST | `/v1/organizations/{org}/wallets/{wallet}/reconcile` | `post_v1_organizations_org_wallets_wallet_reconcile` |
| GET | `/v1/organizations/{org}/deposit-destinations/capabilities` | `get_v1_organizations_org_deposit-destinations_capabilities` |
| GET | `/v1/organizations/{org}/deposit-destinations` | `get_v1_organizations_org_deposit-destinations` |
| POST | `/v1/organizations/{org}/deposit-destinations` | `post_v1_organizations_org_deposit-destinations` |
| GET | `/v1/organizations/{org}/deposit-destinations/{destination}` | `get_v1_organizations_org_deposit-destinations_destination` |
| GET | `/v1/organizations/{org}/deposit-destinations/observations` | `get_v1_organizations_org_deposit-destinations_observations` |
| POST | `/v1/organizations/{org}/deposit-destinations/observations` | `post_v1_organizations_org_deposit-destinations_observations` |
| GET | `/v1/organizations/{org}/deposit-destinations/observations/{observation}` | `get_v1_organizations_org_deposit-destinations_observations_observation` |
| GET | `/v1/organizations/{org}/solana-indexer/capabilities` | `get_v1_organizations_org_solana-indexer_capabilities` |
| GET | `/v1/organizations/{org}/solana-indexer/examples` | `get_v1_organizations_org_solana-indexer_examples` |
| GET | `/v1/organizations/{org}/solana-indexer/streams` | `get_v1_organizations_org_solana-indexer_streams` |
| POST | `/v1/organizations/{org}/solana-indexer/streams` | `post_v1_organizations_org_solana-indexer_streams` |
| GET | `/v1/organizations/{org}/solana-indexer/streams/{stream}` | `get_v1_organizations_org_solana-indexer_streams_stream` |
| POST | `/v1/organizations/{org}/solana-indexer/streams/{stream}/control` | `post_v1_organizations_org_solana-indexer_streams_stream_control` |
| GET | `/v1/organizations/{org}/solana-indexer/streams/{stream}/events` | `get_v1_organizations_org_solana-indexer_streams_stream_events` |
| GET | `/v1/organizations/{org}/solana-indexer/streams/{stream}/pages` | `get_v1_organizations_org_solana-indexer_streams_stream_pages` |
| POST | `/v1/organizations/{org}/solana-indexer/streams/{stream}/pages` | `post_v1_organizations_org_solana-indexer_streams_stream_pages` |
| GET | `/v1/organizations/{org}/solana-indexer/pages/{page}` | `get_v1_organizations_org_solana-indexer_pages_page` |
| GET | `/v1/organizations/{org}/base-indexer/capabilities` | `get_v1_organizations_org_base-indexer_capabilities` |
| GET | `/v1/organizations/{org}/base-indexer/examples` | `get_v1_organizations_org_base-indexer_examples` |
| GET | `/v1/organizations/{org}/base-indexer/streams` | `get_v1_organizations_org_base-indexer_streams` |
| POST | `/v1/organizations/{org}/base-indexer/streams` | `post_v1_organizations_org_base-indexer_streams` |
| GET | `/v1/organizations/{org}/base-indexer/streams/{stream}` | `get_v1_organizations_org_base-indexer_streams_stream` |
| POST | `/v1/organizations/{org}/base-indexer/streams/{stream}/control` | `post_v1_organizations_org_base-indexer_streams_stream_control` |
| GET | `/v1/organizations/{org}/base-indexer/streams/{stream}/events` | `get_v1_organizations_org_base-indexer_streams_stream_events` |
| GET | `/v1/organizations/{org}/base-indexer/streams/{stream}/pages` | `get_v1_organizations_org_base-indexer_streams_stream_pages` |
| POST | `/v1/organizations/{org}/base-indexer/streams/{stream}/pages` | `post_v1_organizations_org_base-indexer_streams_stream_pages` |
| GET | `/v1/organizations/{org}/base-indexer/pages/{page}` | `get_v1_organizations_org_base-indexer_pages_page` |
| GET | `/v1/organizations/{org}/base-indexer/streams/{stream}/transactions` | `get_v1_organizations_org_base_indexer_streams_stream_transactions` |
| GET | `/v1/organizations/{org}/collections/capabilities` | `get_v1_organizations_org_collections_capabilities` |
| GET | `/v1/organizations/{org}/collections` | `get_v1_organizations_org_collections` |
| POST | `/v1/organizations/{org}/collections` | `post_v1_organizations_org_collections` |
| GET | `/v1/organizations/{org}/collections/control` | `get_v1_organizations_org_collections_control` |
| POST | `/v1/organizations/{org}/collections/control` | `post_v1_organizations_org_collections_control` |
| POST | `/v1/organizations/{org}/collections/reconcile` | `post_v1_organizations_org_collections_reconcile` |
| GET | `/v1/organizations/{org}/collections/movements` | `get_v1_organizations_org_collections_movements` |
| GET | `/v1/organizations/{org}/collections/unmatched` | `get_v1_organizations_org_collections_unmatched` |
| GET | `/v1/organizations/{org}/collections/events` | `get_v1_organizations_org_collections_events` |
| GET | `/v1/organizations/{org}/collections/events/{event}` | `get_v1_organizations_org_collections_events_event` |
| GET | `/v1/organizations/{org}/webhooks` | `get_v1_organizations_org_webhooks` |
| POST | `/v1/organizations/{org}/webhooks` | `post_v1_organizations_org_webhooks` |
| POST | `/v1/organizations/{org}/webhooks/{endpoint}/control` | `post_v1_organizations_org_webhooks_endpoint_control` |
| GET | `/v1/organizations/{org}/webhooks/deliveries` | `get_v1_organizations_org_webhooks_deliveries` |
| GET | `/v1/organizations/{org}/webhooks/deliveries/{delivery}` | `get_v1_organizations_org_webhooks_deliveries_delivery` |
| POST | `/v1/organizations/{org}/webhooks/deliveries/{delivery}/replay` | `post_v1_organizations_org_webhooks_deliveries_delivery_replay` |
| GET | `/v1/organizations/{org}/webhooks/receipts` | `get_v1_organizations_org_webhooks_receipts` |
| GET | `/v1/organizations/{org}/checkout/capabilities` | `get_v1_organizations_org_checkout_capabilities` |
| GET | `/v1/organizations/{org}/checkout/settings` | `get_v1_organizations_org_checkout_settings` |
| PATCH | `/v1/organizations/{org}/checkout/settings` | `patch_v1_organizations_org_checkout_settings` |
| GET | `/v1/organizations/{org}/payment-orders` | `get_v1_organizations_org_payment-orders` |
| POST | `/v1/organizations/{org}/payment-orders` | `post_v1_organizations_org_payment-orders` |
| GET | `/v1/organizations/{org}/payment-orders/{order}` | `get_v1_organizations_org_payment-orders_order` |
| POST | `/v1/organizations/{org}/payment-orders/{order}/reconcile` | `post_v1_organizations_org_payment-orders_order_reconcile` |
| GET | `/v1/organizations/{org}/payment-orders/{order}/allocations` | `get_v1_organizations_org_payment-orders_order_allocations` |
| GET | `/v1/organizations/{org}/payment-orders/{order}/events` | `get_v1_organizations_org_payment-orders_order_events` |
| GET | `/v1/organizations/{org}/payment-orders/{order}/events/{event}` | `get_v1_organizations_org_payment-orders_order_events_event` |
| GET | `/v1/checkout/{token}` | `get_v1_checkout_token` |
| GET | `/v1/organizations/{org}/payouts/capabilities` | `get_v1_organizations_org_payouts_capabilities` |
| GET | `/v1/organizations/{org}/payouts/control` | `get_v1_organizations_org_payouts_control` |
| PATCH | `/v1/organizations/{org}/payouts/control` | `patch_v1_organizations_org_payouts_control` |
| GET | `/v1/organizations/{org}/payouts` | `get_v1_organizations_org_payouts` |
| POST | `/v1/organizations/{org}/payouts` | `post_v1_organizations_org_payouts` |
| GET | `/v1/organizations/{org}/payouts/{payout}` | `get_v1_organizations_org_payouts_payout` |
| GET | `/v1/organizations/{org}/payouts/{payout}/events` | `get_v1_organizations_org_payouts_payout_events` |
| POST | `/v1/organizations/{org}/payouts/{payout}/approve` | `post_v1_organizations_org_payouts_payout_approve` |
| POST | `/v1/organizations/{org}/payouts/{payout}/signed` | `post_v1_organizations_org_payouts_payout_signed` |
| POST | `/v1/organizations/{org}/payouts/{payout}/reconcile` | `post_v1_organizations_org_payouts_payout_reconcile` |
| GET | `/v1/organizations/{org}/payout-batches/capabilities` | `get_v1_organizations_org_payout-batches_capabilities` |
| GET | `/v1/organizations/{org}/payout-batches` | `get_v1_organizations_org_payout-batches` |
| POST | `/v1/organizations/{org}/payout-batches` | `post_v1_organizations_org_payout-batches` |
| GET | `/v1/organizations/{org}/payout-batches/{batch}` | `get_v1_organizations_org_payout-batches_batch` |
| GET | `/v1/organizations/{org}/payout-batches/{batch}/events` | `get_v1_organizations_org_payout-batches_batch_events` |
| GET | `/v1/organizations/{org}/payout-batches/{batch}/events/{event}` | `get_v1_organizations_org_payout-batches_batch_events_event` |
| POST | `/v1/organizations/{org}/payout-batches/{batch}/retry-safe` | `post_v1_organizations_org_payout-batches_batch_retry-safe` |
| GET | `/v1/organizations/{org}/financial/capabilities` | `get_v1_organizations_org_financial_capabilities` |
| GET | `/v1/organizations/{org}/financial/control` | `get_v1_organizations_org_financial_control` |
| PATCH | `/v1/organizations/{org}/financial/control` | `patch_v1_organizations_org_financial_control` |
| GET | `/v1/organizations/{org}/financial/policies` | `get_v1_organizations_org_financial_policies` |
| POST | `/v1/organizations/{org}/financial/policies` | `post_v1_organizations_org_financial_policies` |
| GET | `/v1/organizations/{org}/financial/budgets` | `get_v1_organizations_org_financial_budgets` |
| GET | `/v1/organizations/{org}/financial/authorizations` | `get_v1_organizations_org_financial_authorizations` |
| GET | `/v1/organizations/{org}/financial/authorizations/{authorization}` | `get_v1_organizations_org_financial_authorizations_authorization` |
| GET | `/v1/organizations/{org}/financial/authorizations/{authorization}/events` | `get_v1_organizations_org_financial_authorizations_authorization_events` |
| GET | `/v1/organizations/{org}/solana-sponsorship/capabilities` | `get_v1_organizations_org_solana-sponsorship_capabilities` |
| GET | `/v1/organizations/{org}/solana-sponsorship/control` | `get_v1_organizations_org_solana-sponsorship_control` |
| PATCH | `/v1/organizations/{org}/solana-sponsorship/control` | `patch_v1_organizations_org_solana-sponsorship_control` |
| GET | `/v1/organizations/{org}/solana-sponsorship/policies` | `get_v1_organizations_org_solana-sponsorship_policies` |
| POST | `/v1/organizations/{org}/solana-sponsorship/policies` | `post_v1_organizations_org_solana-sponsorship_policies` |
| GET | `/v1/organizations/{org}/solana-sponsorship/requests` | `get_v1_organizations_org_solana-sponsorship_requests` |
| POST | `/v1/organizations/{org}/solana-sponsorship/requests` | `post_v1_organizations_org_solana-sponsorship_requests` |
| GET | `/v1/organizations/{org}/solana-sponsorship/reservations` | `get_v1_organizations_org_solana-sponsorship_reservations` |
| GET | `/v1/organizations/{org}/solana-sponsorship/reservations/{reservation}` | `get_v1_organizations_org_solana-sponsorship_reservations_reservation` |
| GET | `/v1/organizations/{org}/solana-sponsorship/reservations/{reservation}/events` | `get_v1_organizations_org_solana-sponsorship_reservations_reservation_events` |
| GET | `/v1/organizations/{org}/solana-sponsorship/usage` | `get_v1_organizations_org_solana-sponsorship_usage` |
| GET | `/v1/organizations/{org}/base-sponsorship/capabilities` | `get_v1_organizations_org_base-sponsorship_capabilities` |
| GET | `/v1/organizations/{org}/base-sponsorship/control` | `get_v1_organizations_org_base-sponsorship_control` |
| PATCH | `/v1/organizations/{org}/base-sponsorship/control` | `patch_v1_organizations_org_base-sponsorship_control` |
| GET | `/v1/organizations/{org}/base-sponsorship/policies` | `get_v1_organizations_org_base-sponsorship_policies` |
| POST | `/v1/organizations/{org}/base-sponsorship/policies` | `post_v1_organizations_org_base-sponsorship_policies` |
| GET | `/v1/organizations/{org}/base-sponsorship/requests` | `get_v1_organizations_org_base-sponsorship_requests` |
| POST | `/v1/organizations/{org}/base-sponsorship/requests` | `post_v1_organizations_org_base-sponsorship_requests` |
| GET | `/v1/organizations/{org}/base-sponsorship/reservations` | `get_v1_organizations_org_base-sponsorship_reservations` |
| GET | `/v1/organizations/{org}/base-sponsorship/reservations/{reservation}` | `get_v1_organizations_org_base-sponsorship_reservations_reservation` |
| GET | `/v1/organizations/{org}/base-sponsorship/reservations/{reservation}/events` | `get_v1_organizations_org_base-sponsorship_reservations_reservation_events` |
| GET | `/v1/organizations/{org}/base-sponsorship/usage` | `get_v1_organizations_org_base-sponsorship_usage` |
| GET | `/v1/organizations/{org}/base-sponsorship/accounts` | `get_v1_organizations_org_base-sponsorship_accounts` |
| POST | `/v1/organizations/{org}/base-sponsorship/accounts` | `post_v1_organizations_org_base-sponsorship_accounts` |
| PATCH | `/v1/organizations/{org}/base-sponsorship/accounts/{account}` | `patch_v1_organizations_org_base-sponsorship_accounts_account` |
| GET | `/v1/organizations/{org}/treasury` | `get_v1_organizations_org_treasury` |
| POST | `/v1/organizations/{org}/treasury` | `post_v1_organizations_org_treasury` |
| GET | `/v1/organizations/{org}/treasury/capabilities` | `get_v1_organizations_org_treasury_capabilities` |
| POST | `/v1/organizations/{org}/treasury/accounts/{treasury}/confirm` | `post_v1_organizations_org_treasury_accounts_treasury_confirm` |
| POST | `/v1/organizations/{org}/treasury/accounts/{treasury}/disable` | `post_v1_organizations_org_treasury_accounts_treasury_disable` |
| GET | `/v1/organizations/{org}/treasury/rules` | `get_v1_organizations_org_treasury_rules` |
| POST | `/v1/organizations/{org}/treasury/rules` | `post_v1_organizations_org_treasury_rules` |
| POST | `/v1/organizations/{org}/treasury/rules/{rule}/evaluate` | `post_v1_organizations_org_treasury_rules_rule_evaluate` |
| POST | `/v1/organizations/{org}/treasury/rules/{rule}/control` | `post_v1_organizations_org_treasury_rules_rule_control` |
| GET | `/v1/organizations/{org}/treasury/proposals` | `get_v1_organizations_org_treasury_proposals` |
| POST | `/v1/organizations/{org}/treasury/proposals/{proposal}/attach` | `post_v1_organizations_org_treasury_proposals_proposal_attach` |
| POST | `/v1/organizations/{org}/treasury/proposals/{proposal}/release` | `post_v1_organizations_org_treasury_proposals_proposal_release` |
| GET | `/v1/organizations/{org}/treasury/events` | `get_v1_organizations_org_treasury_events` |
| GET | `/v1/organizations/{org}/risk/capabilities` | `get_v1_organizations_org_risk_capabilities` |
| GET | `/v1/organizations/{org}/risk/control` | `get_v1_organizations_org_risk_control` |
| PATCH | `/v1/organizations/{org}/risk/control` | `patch_v1_organizations_org_risk_control` |
| POST | `/v1/organizations/{org}/risk/screenings` | `post_v1_organizations_org_risk_screenings` |
| GET | `/v1/organizations/{org}/risk/cases` | `get_v1_organizations_org_risk_cases` |
| POST | `/v1/organizations/{org}/risk/cases/{case}/review` | `post_v1_organizations_org_risk_cases_case_review` |
| GET | `/v1/organizations/{org}/risk/reviews` | `get_v1_organizations_org_risk_reviews` |
| GET | `/v1/organizations/{org}/risk/authorizations` | `get_v1_organizations_org_risk_authorizations` |
| GET | `/v1/organizations/{org}/crosschain-intents/capabilities` | `get_v1_organizations_org_crosschain_capabilities` |
| GET | `/v1/organizations/{org}/crosschain-intents/control` | `get_v1_organizations_org_crosschain_control` |
| PATCH | `/v1/organizations/{org}/crosschain-intents/control` | `patch_v1_organizations_org_crosschain_control` |
| POST | `/v1/organizations/{org}/crosschain-intents/quotes` | `post_v1_organizations_org_crosschain_quotes` |
| GET | `/v1/organizations/{org}/crosschain-intents` | `get_v1_organizations_org_crosschain_` |
| POST | `/v1/organizations/{org}/crosschain-intents` | `post_v1_organizations_org_crosschain_` |
| GET | `/v1/organizations/{org}/crosschain-intents/{intent}` | `get_v1_organizations_org_crosschain_intent` |
| GET | `/v1/organizations/{org}/crosschain-intents/{intent}/events` | `get_v1_organizations_org_crosschain_intent_events` |
| POST | `/v1/organizations/{org}/crosschain-intents/{intent}/attestation` | `post_v1_organizations_org_crosschain_intent_attestation` |
| POST | `/v1/organizations/{org}/crosschain-intents/{intent}/cancel` | `post_v1_organizations_org_crosschain_intent_cancel` |
| POST | `/v1/organizations/{org}/crosschain-intents/{intent}/mint-approve` | `post_v1_organizations_org_crosschain_intent_mint-approve` |
| POST | `/v1/organizations/{org}/crosschain-intents/{intent}/mint-signed` | `post_v1_organizations_org_crosschain_intent_mint-signed` |
| POST | `/v1/organizations/{org}/crosschain-intents/{intent}/reconcile` | `post_v1_organizations_org_crosschain_intent_reconcile` |
| GET | `/v1/organizations/{org}/obligations` | `m26_get__obligations` |
| POST | `/v1/organizations/{org}/obligations` | `m26_post__obligations` |
| GET | `/v1/organizations/{org}/obligations/capabilities` | `m26_get__capabilities_obligations` |
| GET | `/v1/organizations/{org}/obligations/{obligation}` | `m26_get__obligation_obligations` |
| GET | `/v1/organizations/{org}/obligations/{obligation}/allocations` | `m26_get__obligation_allocations_obligations` |
| POST | `/v1/organizations/{org}/obligations/{obligation}/allocations` | `m26_post__obligation_allocations_obligations` |
| GET | `/v1/organizations/{org}/obligations/{obligation}/acknowledgements` | `m26_get__obligation_acknowledgements_obligations` |
| POST | `/v1/organizations/{org}/obligations/{obligation}/acknowledgements` | `m26_post__obligation_acknowledgements_obligations` |
| GET | `/v1/organizations/{org}/obligations/{obligation}/disputes` | `m26_get__obligation_disputes_obligations` |
| POST | `/v1/organizations/{org}/obligations/{obligation}/disputes` | `m26_post__obligation_disputes_obligations` |
| POST | `/v1/organizations/{org}/obligations/{obligation}/disputes/{dispute}/resolve` | `m26_post__obligation_disputes_dispute_resolve_obligations` |
| GET | `/v1/organizations/{org}/obligations/{obligation}/events` | `m26_get__obligation_events_obligations` |
| POST | `/v1/organizations/{org}/obligations/{obligation}/evaluate` | `m26_post__obligation_evaluate_obligations` |
| GET | `/v1/organizations/{org}/evidence/capabilities` | `evidenceCapabilities` |
| GET | `/v1/organizations/{org}/evidence/issuer-key` | `evidenceIssuerKey` |
| GET | `/v1/organizations/{org}/evidence/receipts` | `evidenceListReceipts` |
| GET | `/v1/organizations/{org}/evidence/receipts/{receipt}` | `evidenceGetReceipt` |
| GET | `/v1/organizations/{org}/evidence/receipts/{receipt}/export` | `evidenceExportReceipt` |
| GET | `/v1/organizations/{org}/evidence/receipts/{receipt}/facts` | `evidenceReceiptFacts` |
| POST | `/v1/organizations/{org}/evidence/receipts/{receipt}/reconcile` | `evidenceLookupReceipt` |
| GET | `/v1/organizations/{org}/obligations/{obligation}/evidence` | `evidenceUnsignedEvidence` |
| GET | `/v1/organizations/{org}/obligations/{obligation}/receipts` | `evidenceObligationReceipts` |
| POST | `/v1/organizations/{org}/obligations/{obligation}/receipts` | `evidenceRequestReceipt` |
| GET | `/v1/organizations/{org}/recovery/capabilities` | `recoveryCapabilities` |
| GET | `/v1/organizations/{org}/recovery/cases` | `recoveryListCases` |
| POST | `/v1/organizations/{org}/recovery/cases` | `recoveryCreateCase` |
| GET | `/v1/organizations/{org}/recovery/cases/{case}` | `recoveryInspectCase` |
| GET | `/v1/organizations/{org}/recovery/cases/{case}/events` | `recoveryCaseEvents` |
| POST | `/v1/organizations/{org}/recovery/cases/{case}/actions` | `recoveryCaseAction` |
| GET | `/v1/organizations/{org}/billing/capabilities` | `billingCapabilities` |
| GET | `/v1/organizations/{org}/billing/catalog` | `billingCatalog` |
| GET | `/v1/organizations/{org}/billing/subscription` | `billingSubscription` |
| PUT | `/v1/organizations/{org}/billing/subscription` | `billingChangeSubscription` |
| GET | `/v1/organizations/{org}/billing/preview` | `billingPreview` |
| GET | `/v1/organizations/{org}/billing/preview/{month}` | `billingHistoricalPreview` |
| GET | `/v1/organizations/{org}/billing/invoices` | `billingInvoices` |
| POST | `/v1/organizations/{org}/billing/invoices` | `billingCloseInvoice` |
| GET | `/v1/organizations/{org}/billing/invoices/{invoice}` | `billingInvoice` |
| GET | `/v1/organizations/{org}/billing/usage` | `billingUsage` |
| GET | `/v1/organizations/{org}/billing/costs` | `billingCosts` |
| GET | `/v1/organizations/{org}/billing/ledger` | `billingLedger` |
| GET | `/v1/organizations/{org}/billing/events` | `billingEvents` |
| GET | `/v1/organizations/{org}/billing/exports` | `billingExports` |
| POST | `/v1/organizations/{org}/billing/reconcile` | `billingReconcile` |
| POST | `/v1/organizations/{org}/billing/replay` | `billingReplay` |
| POST | `/v1/organizations/{org}/billing/invoices/{invoice}/credits` | `billingCreditInvoice` |
| POST | `/v1/organizations/{org}/billing/invoices/{invoice}/disputes` | `billingDisputeInvoice` |
| POST | `/v1/organizations/{org}/billing/invoices/{invoice}/collections` | `billingCollectInvoice` |
| POST | `/v1/organizations/{org}/billing/collections/{attempt}/lookup` | `billingLookupCollection` |
| POST | `/v1/billing/provider-callback` | `billingProviderCallback` |
| GET | `/v1/organizations/{org}/developer/overview` | `get_v1_organizations_org_developer_overview` |
| GET | `/v1/organizations/{org}/developer/transactions/{id}` | `get_v1_organizations_org_developer_transactions_id` |
| GET | `/v1/organizations/{org}/support/capabilities` | `get_v1_organizations_org_support_capabilities` |
| GET | `/v1/organizations/{org}/support/requests` | `get_v1_organizations_org_support_requests` |
| POST | `/v1/organizations/{org}/support/requests` | `post_v1_organizations_org_support_requests` |
| GET | `/v1/organizations/{org}/support/requests/{id}` | `get_v1_organizations_org_support_requests_id` |
| GET | `/v1/organizations/{org}/support/requests/{id}/events` | `get_v1_organizations_org_support_requests_id_events` |
| POST | `/v1/organizations/{org}/support/requests/{id}/actions` | `post_v1_organizations_org_support_requests_id_actions` |
| GET | `/v1/organizations/{org}/support/requests/{id}/grants` | `get_v1_organizations_org_support_requests_id_grants` |
| POST | `/v1/organizations/{org}/support/requests/{id}/grants` | `post_v1_organizations_org_support_requests_id_grants` |
| POST | `/v1/organizations/{org}/support/requests/{id}/grants/{grant}/revoke` | `post_v1_organizations_org_support_requests_id_grants_grant_revoke` |
| GET | `/v1/organizations/{org}/support/requests/{id}/grants/{grant}/export` | `get_v1_organizations_org_support_requests_id_grants_grant_export` |
