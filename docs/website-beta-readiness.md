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
- [ ] Credential-free renderer/website builds and the Linux backend release build pass.
- [ ] Staging activation preserves previous migration checksums, financial fingerprints, production containers and the staging database container.
- [ ] Genuine hosted beta submission is accepted by the Rust API and Zoho SMTP, with one stored request and one send despite replay.
- [ ] Actual hosted desktop/mobile public navigation, pricing and asset checks pass without API interception.

Evidence is under [website-beta](evidence/website-beta/). Local TLS SMTP tests send no external email. A real hosted delivery check uses an explicitly labelled Azums verification enquiry, not a fabricated customer. SMTP acceptance does not independently prove inbox placement; no mailbox password or applicant data is included in public evidence.

Before promotion to the production website, explicitly configure its public intake route and origin, deploy the compatible backend/schema and email worker, and repeat the same-origin submission proof there. Staging evidence is not a production deployment claim.
