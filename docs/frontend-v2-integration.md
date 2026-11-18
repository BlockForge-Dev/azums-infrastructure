# Lovable V2 frontend integration

Source: `azums-source-v2.zip`, SHA-256 `546261f6d7045f0622cf99ec3915b94f69e7957ee4b76ebe575bf2d9f13f53da`. The archive is a presentation reference; its AGENTS.md, roadmap and proposed backend endpoints do not authorize replacing existing Azums services or creating staff powers.

## Audit before implementation

The main customer product screens are unchanged from the first Lovable export, except for a mock Paystack button in Billing and a Command Center navigation item. The existing connected console already replaces the preview provider with Rust-backed session/tenant/wallet/billing clients. Preserve those implementations. V2 adds a multi-page public website, Instrument Serif headlines, interactive explanatory diagrams and an internal staff-console prototype. No dependency changes are needed.

The new archive still mounts createMockClient through PreviewProvider. Its internal console can auto-enable development demo data and select arbitrary preview roles. Neither mechanism belongs in the integrated application. The archive's azums-api.ts is a proposed client rather than a decoder generated from our Rust contracts: it lacks our CSRF/environment conventions and references nonexistent routes. Keep same-origin requests and existing runtime DTO validation. Six-decimal token strings and two-decimal catalog/payment amounts remain separate.

## Actual route and API mapping

| UI | Existing backend connection | Integration decision |
| --- | --- | --- |
| `/app` and `/app/:module` | Existing Rust identity, selected organization and module clients | Retain authenticated console and genuine unavailable states. |
| `/app/wallets` | Organization-scoped wallet capabilities/list/enrollment/balance observations | Retain customer passkey safety, testnet labels, permission and unknown-outcome handling. |
| `/app/billing` | Organization-scoped plans/status/checkout/checkouts/receipts/currencies/quotes | Retain server initialization/verification and allowlisted Paystack destinations. Never use source invoice initialize route. |
| `/site`, `/site/products`, `/site/products/:slug` | Public presentation, no financial execution | Integrate original layouts; mark planned functionality and use actual contract examples. |
| `/site/solutions`, `/site/solutions/:slug`, `/site/security`, `/site/faq`, `/site/legal` | Public content only | Integrate original page structure with accurate availability disclosures. |
| `/site/developers`, `/docs` | Exact existing OpenAPI/SDK downloads | Route to actual developer console/docs; do not advertise invented SDK methods as working contracts. |
| `/site/pricing`, `/pricing` | `GET /v1/pricing`, `GET /v1/pricing/currencies` | Preserve V2 visual layout, populate prices/allowances/overages from validated Rust catalog. Purchases stay closed. |
| `/site/contact` | No `POST /v1/public/contact-enquiries` in existing contract | Prepare a mailto enquiry for support@getazums.com; clearly distinguish an email draft from receipt/delivery. No invented submission success. |
| `/internal`, `/internal/:section` | No staff session/RBAC or `/v1/internal/*` APIs in existing contract | Integrate a locked readiness page using the new design. No customer-owner privilege escalation, demo roles or enforcement requests. |
| `/pay/:token`, `/checkout/:token` | Existing public backend-issued checkout lookups | Preserve existing real checkout and expiry/destination checks. Never import sample addresses. |

## Deployment topology and sequence

Keep the TanStack Start Node renderer behind the existing presentation gateway; Rust owns all `/v1` routes and PostgreSQL financial records. Expand only the explicit public screen allowlists for the new website paths; API/admin/operational paths remain isolated. Customer cookies and request queries never reach Node SSR. Website-only builds still link authenticated actions to app.getazums.com and never expose private routes.

1. Integrate public routes, shared design, local fonts and validated route translation.
2. Bind pricing to current catalog; make contact an explicit email draft until a separately approved backend intake endpoint exists.
3. Preserve connected customer screens and add a locked Command Center entry, documenting missing staff APIs without implementing them.
4. Validate type/build/contracts, gateway isolation, exact amount presentation, empty/error states, desktop/mobile navigation, no mocked financial data and no unintended mutations.
5. Publish the isolated frontend change and deploy staging only; verify original backend inputs/container identities and actual delivered assets. Production release remains separate.

## Acceptance checklist

- [x] Public website routes, dynamic product/solution pages, unknown-slug 404, navigation, theme and mobile layouts work.
- [x] Geist and Instrument Serif load locally without third-party scripts, fonts or telemetry.
- [x] Pricing reads the genuine Rust catalog, handles load/error states without substituting prices, displays monthly/yearly exact amounts and separates currency eligibility.
- [x] Contact creates a customer-controlled email draft without claiming delivery or recording an unimplemented enquiry receipt.
- [x] Internal routes stay locked for every customer role; no fixture organizations, selectable staff roles or enforcement mutations are shipped.
- [x] Existing customer auth/MFA, tenant isolation, wallet permission gating, billing verification and exact amounts remain intact.
- [x] Existing checkout never receives sample addresses/QR/payment confirmations.
- [x] Frontend tests, contract generation checks, type checks, renderer/website builds and gateway isolation checks pass.
- [x] Staging delivers verified assets; backend/database/production remain unchanged. Hosted signed-in visual review is a separate claim.

Missing capabilities for separate backend approval: staff identity/MFA and audited RBAC; organization-wide read scopes; enforcement with revision/idempotency and independent approval; incident/support/compliance/billing staff workflows; durable public contact intake and notification. The archive's proposed API routes remain proposals, not deployed endpoints.

## Local verification

The [landing comparison](evidence/frontend-v2/landing-style-comparison.json) records identical font, size, weight, line height, padding and geometry for ten shared selectors at 1440 x 1000, including the original Instrument Serif headline and Geist controls. Both fonts are self-hosted and the Instrument Serif OFL license is included. Dark workflow-card text contrast was corrected without changing the measured hero composition.

The [website review](evidence/frontend-v2/browser-review.json) covers twelve page URLs at desktop/mobile sizes, dynamic-slug 404s, backend-catalog monthly/annual amounts, exact overages, catalog failure, contact draft validation, clipboard rejection, locked staff routes, FAQ search and themes. The [console regression](evidence/frontend-v2/console-regression.json) retains the connected overview/product/wallet permission layouts. These are isolated local UI checks using public Rust catalog snapshots and an explicitly empty local test tenant; no fixture adapter is shipped or hosted authentication bypassed. No email, privileged or financial mutation was sent.

The existing historical 255-operation contract and the current 41-path real-service contract were preserved; frontend/commercial/provider generated clients pass their drift checks. Gateway tests pass for API/SSR ownership, stripped private headers/query data, CSP hashing, new public paths and refusal of internal/private routes on the public website. Forty-three frontend tests and six gateway tests pass. Type checking and lint pass, with eight existing warnings. Native provider, mainnet and recurring billing acceptance are outside this frontend change.

## Staging release

V2 frontend `ad889f261c7e28a582624b5015b53bc9c532d658` is live at https://staging.getazums.com/site in release `real_20261118T125846Z_ad889f26`. The existing console remains at `/app`; the new pricing page is at `/site/pricing` and `/pricing`. Only staging web/presentation containers were replaced. Backend inputs, the running Rust image, database and production containers are unchanged. Production remains at its previous release.

The [actual hosted verification](evidence/frontend-v2/staging-release.json) fetched eight anonymous page routes, confirmed deployed JavaScript/CSS/all fonts against the release manifest, loaded genuine pricing/currency endpoints, checked annual catalog values, verified exact published OpenAPI and SDK bytes, tested mobile navigation and confirmed unauthenticated wallet requests return 401. No API responses were intercepted and no email or financial/admin action was sent. The locked Command Center was verified through its actual staging route. The authenticated founder workspace was not visually inspected.

Hosted frontend contract/build and real-service boundary/payment workflows passed for the deployed source. The broader engineering workflow was still running at the evidence timestamp; those results do not establish native financial execution or live-payment certification.

## Subsequent staff authentication release

The later [staff-access implementation](staff-access.md) supersedes the original locked Command Center gate on staging. It adds an explicitly granted password/MFA login and read-only overview, while the other administrative sections remain unavailable. The original V2 release evidence above remains a historical record.
