# Admin page access and Lovable billing correction

The founder requested every admin page to be viewable and billing to match the Lovable redesign. The reference for this work is `azums-source-v2.zip`; its mock datasets, fake settlement actions, preview provider and role impersonation controls are excluded.

## Admin visibility

All thirteen Command Center destinations are navigable: Overview, Organizations, Payments Monitoring, Outcomes & Recovery, Support & Incidents, Risk Intelligence, Compliance & KYB, Account Enforcement, Audit & Security, Infrastructure, Wallets & Signing, Provider Integrations and Billing & Revenue. Each section has its own title and content. Unsupported paths show a section-not-found view. A transient provider/overview read failure no longer discards a valid staff session.

Eleven new bounded, read-only projections are served by `GET /v1/internal/sections/{section}`. Overview and provider checks retain their existing APIs. Records come from genuine organization, membership, commercial payment, native wallet, website-delivery and audit tables. Fixture financial tables are excluded. Risk and compliance pages remain viewable and explicitly state that genuine customer review processing is not connected; no synthetic cases, scores or approvals are displayed. Infrastructure observations describe database queries and queues, not invented CPU, worker-liveness or uptime measurements.

Migration 37 adds `iam_staff_access.platform_read`, default false. Existing overview grants do not silently gain record visibility. The founder's request authorizes adding `internal.platform.read` to the existing `founder@getazums.com` staff grant on staging through the private host operator. Customer ownership alone cannot acquire it. Each read requires an active, unexpired, MFA-verified staff session and locks/rechecks the grant before returning bounded records. Staff/customer session audiences remain distinct. The grant changes neither the existing password nor MFA and adds no signing, transfer, account-enforcement, billing-write or provider-policy authority.

Projections are explicitly allowlisted, limited to fifty latest records and audited. They exclude password hashes, MFA data, session tokens, provider credentials, attestation material, authorization URLs, encrypted payloads and cancellation tokens. Table search and CSV export operate on the authorized loaded rows, with spreadsheet formula escaping. Viewing a page is separate from executing a privileged action; no unimplemented administrative endpoint is advertised as successful.

## Customer billing

Billing now follows the Lovable page structure: four metric cards, usage rows, plan cards, monthly/yearly selection, searchable/filterable invoice and payment table, record details, export and plan-review dialogs. All prices and allowances come from the Rust pricing catalog. Original active grants, exact receipt amounts/currencies, subscription records and membership counts remain authoritative. Unmeasured operations/wallet usage are marked unmeasured rather than zero. A standalone payment receipt is not relabelled as an invoice, and a linked invoice/receipt is not counted twice in the table.

Existing original-checkout continuation, verification, renewal/cancellation views and currency information remain accessible through their connected controls. Merely reviewing any plan makes no charge. The existing Paystack renewal-price hold, proposed-tariff status and real-money restrictions remain enforced; this presentation change does not approve prices or alter financial state. Billing dialogs resolve the selected record from fresh query data, so a refresh cannot leave a stale copied status in the detail card. The customer Overview navigation link now uses exact matching, preventing it from appearing active on Billing as well.

## Product relationship

Azums offers modular products on shared infrastructure, not separate independent applications. Identity, organizations, permissions, provider configuration, financial records and billing are common. A business can adopt selected product areas, but collections and payouts depend on wallets, observation/signing controls and risk decisions; cross-chain workflows also require their supported asset and provider connections. Shared authentication does not merge customer and staff authority or staging and production environments.

## Validation and rollout

Frontend checks cover all thirteen navigation links, section selection, record-permission denial, exact integer export, CSV escaping and invoice/receipt identity. Disposable PostgreSQL checks cover all eleven projections, explicit grant expansion, MFA, audience isolation, revocation, read-only methods and secret exclusion. Local rendered billing QA uses read-only authenticated responses from the task-created staging customer; local staff layout QA uses isolated contract fixtures. Those fixtures are not deployed or represented as hosted authentication evidence.

The staging rollout backs up the database, preserves all earlier migration bytes, checks financial-record fingerprints, retains existing provider/payment flags and leaves production containers unchanged. Only the founder's existing staging staff grant receives platform record visibility. Hosted authenticated checks and deployment evidence are recorded separately in `evidence/admin-billing/2026-11-19/`.

Hosted billing checks passed without API interception or financial mutations. The first hosted route check caught a missing Axum registration for the new parameterized staff section endpoint. That route is now registered, and the outer API boundary regression exercises Organizations and Billing through the real router, rejecting bearer-key access before any database read. Final hosted route verification is recorded separately after deployment.

The first deployment integrity comparison detected only the existing verification worker updating `commercial_checkouts.next_verify_at` and `updated_at`. The pre-deployment dump was restored into an isolated temporary database; all financial values, states, prior migration checksums, users and organizations were identical. The comparison excludes only those scheduling timestamps, and the isolated verification database was removed. Production was not redeployed.

## Plain sign-in errors

Both admin and customer forms show only ?Incorrect email or password.? for rejected credentials. Initial signed-out state is quiet; expired sessions, verification failures and throttling use short user messages. Authentication still requires the existing password, staff grant and MFA checks. The sign-in card no longer explains internal grants or customer/staff authority. Schema validation errors, response bodies, error codes, request IDs and retry headers are excluded from shared error banners. Incompatible staff responses become a safe service error; they are not misreported as a wrong password. Unknown financial outcomes retain a safe instruction to inspect the original request before retrying. Five additional regressions cover customer/admin rejection, schema/error metadata, incompatible staff responses, verification and uncertainty.

## Final hosted verification

Staging release `real_20261119T111120Z_2d07419a` serves frontend commit `2d07419aa1ce5f3caebcc2e3aaf5ca941b6a55c7`. Its backend was compiled from `51573ef35c79ae6b0fa623fb32b891bc6603723e`; every archived backend input is byte-identical to the final frontend commit, and its immutable image digest was verified before reuse. No backend change is omitted by this reuse.

Hosted checks verified the exact frontend assets and OpenAPI bytes, all thirteen admin HTML destinations, anonymous denials on all eleven staff-record routes and customer-session denials on those same routes. Genuine authenticated customer billing passed desktop/mobile, plan-review, search, details and exact CSV export checks without intercepted or mocked responses. Anonymous admin and customer sign-in each received a real 401 and displayed only ?Incorrect email or password.?; screenshots are saved locally under `.local/exports/admin-billing-review-20261119/`. Production containers and financial values/states were preserved. GitHub CI could not start because of the repository account payment/spending restriction; local test results and VPS deployment evidence are separate from hosted CI.
