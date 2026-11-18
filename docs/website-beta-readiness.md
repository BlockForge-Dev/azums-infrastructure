# Website beta-request release

Scope: the existing Lovable website on `https://staging.getazums.com/site`. The production website and real-money controls are unchanged.

## Visitor experience

The primary action is **Request beta access** (Join beta on narrow mobile headers). Header, hero, product/solution, developer and pricing entry points lead to `/site/contact`. Public login/signup entry points remain deferred. Existing customer and staff routes remain available directly to authorized users.

The form collects business/project name, work email, optional company website, use case, expected volume and message. Required privacy acknowledgement describes follow-up for this request, without subscribing the applicant to marketing. Invalid input stays on the page. A submission has loading, error, retry and server-issued receipt states. No email application is needed. The page never claims an email was sent based on a timer or frontend redirect.

All submitted enquiries go to `support@getazums.com`, using the existing privately configured Zoho SMTP identity. The visitor's validated address is Reply-To, never From or To. No applicant confirmation email, account, subscription or financial operation is created. Marketing workflow diagrams describe architecture; their artificial completion animation and automatic journey checkmarks have been removed. No fake transaction feed, balance, customer count or demo submission is introduced.

## Backend and delivery

`POST /v1/public/beta-requests` is part of the existing Rust API and published OpenAPI. An exact browser Origin, CSRF header and trusted ingress are required. The browser omits customer credentials. Backend validation rejects extra fields, control characters, invalid website schemes, missing privacy consent and a populated honeypot. Inputs are bounded to 16 KB with a 2,000-character message. Rate limits are five attempts per client IP and thirty globally per minute; pending deliveries are capped at 100. These controls reduce abuse; they are not a claim of comprehensive bot prevention.

Migration 33 adds a website-only outbox table; it does not modify identity or financial tables. A randomized authenticated ciphertext stores the complete enquiry. Request identifiers and canonical payload hashes provide atomic idempotency: concurrent retries return one original receipt, while a changed payload conflicts. No public lookup/list endpoint exposes enquiries. Accepted means durably received by Azums, not delivered to an inbox.

The existing mail worker processes this separate queue alongside identity mail using authenticated TLS SMTP. Dispatch is persisted and leased before sending. Concurrent workers claim one message; completion is fenced by owner, attempt and unexpired lease. Definite transient rejections have at most five attempts. Lost acknowledgements or expired dispatch leases become `unknown` and are not sent again automatically. Stable Message-IDs include the original request reference. Email content and credentials are absent from logs. Undelivered queued requests expire after seven days; content is purged after thirty days by the enabled worker. Zoho correspondence retention is described separately in the website privacy notice.

The feature flag `AZUMS_WEBSITE_LEADS_ENABLED=true` is added only to staging API/mailer configuration. SMTP fixtures/custom trust remain limited to local isolated tests. Production financial execution and collection flags are untouched. A failed staging activation must keep a migration-aware binary and disable website intake; an older binary missing migration 33 must not be started against the upgraded database.

## Acceptance and evidence

- [x] Typed frontend request/receipt agree with actual Rust OpenAPI, including Unicode volume ranges.
- [x] Local HTTP/PostgreSQL/TLS SMTP test verifies concurrency, encrypted persistence, consent, original-request replay, fixed inbox, Reply-To and uncertain delivery.
- [x] Existing identity-mail, staff authorization and financial accounting regressions pass in disposable databases.
- [x] Rust workspace tests and strict Clippy pass; frontend type checking and tests pass.
- [x] Local browser checks cover 26 linked public routes, receipt/error/retry states and 360-pixel mobile layout. Test-only responses are explicitly identified as UI checks, not provider delivery evidence.
- [x] Credential-free renderer/website builds and the Linux backend release build pass.
- [x] Staging activation preserves previous migration checksums, financial fingerprints, production containers and the staging database container.
- [x] Genuine hosted beta submission is accepted by the Rust API and Zoho SMTP, with one stored request and one send despite replay.
- [x] Actual hosted desktop/mobile public navigation, pricing and asset checks pass without API interception.

Evidence is under [website-beta](evidence/website-beta/). Local TLS SMTP tests send no external email. A real hosted delivery check uses an explicitly labelled Azums verification enquiry, not a fabricated customer. SMTP acceptance does not independently prove inbox placement; no mailbox password or applicant data is included in public evidence.

Before promotion to the production website, explicitly configure its public intake route and origin, deploy the compatible backend/schema and email worker, and repeat the same-origin submission proof there. Staging evidence is not a production deployment claim.

## Deployed validation

Staging release `real_20261118T162624Z_2ea0d898` uses frontend `2ea0d8985e5f731b54d6e20d71064d20dfe45558` and backend `76094d370ba4dca76a1db59af39fabf4aec868db`. All packaged backend source/contract inputs are identical at both commits; the backend image was reused only after that equality check. [Activation evidence](evidence/website-beta/deployment.json) records migration 33 only, preserved earlier checksums and financial records, and unchanged production containers.

The [genuine Zoho check](evidence/website-beta/zoho-mail-readback.json) confirms the authorized operational enquiry was accepted through authenticated TLS SMTP for support@getazums.com on one attempt. Replaying the original identifier retained one request and did not dispatch another message. Account/organization counts and all recorded financial fingerprints remain unchanged. Inbox placement was not independently verified. No customer signing keys, payments, provider policies or production mail configuration were changed.

Local validation includes 119 Rust tests, 52 frontend tests, strict Clippy, type checking and the isolated website-mail, identity-mail, staff and commercial regressions. GitHub did not start the deployed version's hosted checks because its account payments/spending limit require attention; [exact annotations](evidence/website-beta/hosted-ci.json) are retained. No GitHub billing setting was changed.

[Actual HTTPS verification](evidence/website-beta/hosted-browser.json) passes 28 public route responses, exact OpenAPI bytes, five JavaScript/CSS/font asset hashes, real Rust pricing, desktop/mobile beta navigation, Origin/CSRF rejection and original-request replay. No API interception was used. The successful browser receipt is also retained in a reviewed private screenshot; the verification script's replay listener initially overwrote its observation flag, which was recovered from that screenshot and checked against the genuine replay reference. The product submission and SMTP dispatch each remained single.


## Applicant confirmation and modal update

Successful backend acceptance opens an accessible thank-you dialog and immediately clears every form field, checkbox and original-attempt state. The public dialog contains neither the applicant name nor the reference ID. Done, Escape and the close control dismiss it and return focus to the submit button. Errors preserve the original payload and idempotency key; no dialog appears before the backend confirms receipt.

New requests atomically create two independent delivery records: the existing support notification and a new applicant acknowledgement in migration 34. The acknowledgement uses the supplied business/project name (the form does not ask for a separate personal name), the backend-issued reference, a thank-you letter, support Reply-To and a distinct stable Message-ID. It does not echo the free-text message or website into the applicant email. SMTP acceptance is tracked independently for each recipient; a failed or uncertain acknowledgement cannot replay the support message. Existing requests are deliberately not backfilled. Production intake remains disabled.

Applicant acknowledgement follows the same bounded attempts, dispatch fence, unknown-outcome/no-auto-resend policy and seven-day queue expiry. Both delivery records use the original encrypted request rather than duplicating personal data. The form's success confirms durable receipt; it does not claim inbox placement or approval for beta access.


Confirmation rollout evidence: `docs/evidence/website-confirmation/`. Staging release `real_20261118T211154Z_9ed39c6a` deploys frontend and backend source `9ed39c6af659bec36a353b5c2325cd000c2d7938`. Later commits correct test-only assumptions (one-shot SMTP ACK loss and rate-limit minute rollover) and add evidence; deployed application inputs are unchanged. Migration 34 is applied, earlier SQL checksums and original financial records are preserved, and production services are unchanged.

Hosted browser validation used genuine HTTPS and API responses, with no interception: desktop and 360px modal, clear form/consent, close and original-receipt replay all passed. One labelled operational request to the founder address produced two independent Zoho SMTP acceptances, each with one attempt: support notification and applicant acknowledgement. Existing applications were not backfilled. SMTP acceptance does not independently prove inbox placement. Local workspace Rust tests, the three website unit tests, strict Clippy, frontend typecheck and 52 tests passed. The isolated Rust/PostgreSQL/TLS SMTP test passed concurrent-worker, duplicate, confirmation content and lost-ACK independent-delivery scenarios. A hosted CI refresh could not reach api.github.com; previously recorded GitHub account billing restrictions remain unresolved, so hosted CI is not claimed as passed.


## Production promotion

The public website and beta intake were subsequently promoted to https://getazums.com with explicit route-specific origin restrictions and genuine production email verification. See [production release](website-production-release.md) for the actual deployed source, preserved-record checks, browser and Zoho evidence. Earlier statements that production intake was disabled describe the staging phase above.
