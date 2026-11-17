# Hosted Azums sandbox

17 November 2026. The redesigned React application is connected to the existing Rust/Axum backend and PostgreSQL at **https://app.getazums.com/app**. The public site is **https://getazums.com**. This is a restricted, founder-owned sandbox. Mainnet, real-money execution and production onboarding remain disabled. This deployment does not satisfy the deferred M35 commercial, provider or independent-review gates.

## Verified behavior

- Actual Zoho SMTP submission and receipt in the connected owner's Gmail inbox passed, including SPF, DKIM and DMARC. The received original verification code passed the Rust verification handler and could not be used twice.
- Actual HTTPS browser password login, authenticator MFA, session rotation, logout, wallet loading and desktop/mobile rendering passed through Cloudflare. The browser enforced __Host-azums_sandbox_session, Secure, HttpOnly, Path=/, no Domain and SameSite=Strict.
- Wrong/missing browser Origin, missing CSRF, production selection, cross-tenant API-key use, insufficient wallet scope and revoked keys were rejected. Hosted tenant-isolation evidence here covers an API key across two owned organizations; it does not claim every user/role combination.
- Direct-origin forged CF-Connecting-IP, X-Forwarded-For and internal client-IP headers could not select the rate-limit bucket. A valid session sent directly to Rust was rejected because the socket peer was not the fixed proxy.
- The original 25 migration files remain byte-for-byte unchanged. Additive migration 0026_hosted_mail_delivery.sql tracks only identity-mail dispatch. Financial modules, custody/signing protocols and the 255 existing OpenAPI operations are preserved. A fresh, separate hosted sandbox database was provisioned; existing local fixture books and volumes were not copied, reset or replaced.
- A private hosted backup restored into a separate verification database with 26 migrations and matching recorded account/mail/financial counts. Automated offsite backups, production RPO/RTO and full recovery of a lost VPS are not certified by that rehearsal.
- Public administrative, health, diagnostic, fixture-mailbox and billing-provider-callback paths return 404. API, PostgreSQL, renderer, workers, lab and fixture signer have no published application ports.

Local source checks passed: **95 Rust tests**, format and strict Clippy, **31 frontend tests**, types/build/lint, presentation isolation, and 12 scenarios against the actual API, fresh PostgreSQL and authenticated TLS SMTP fixture. Existing frontend lint has eight warnings and no errors. See [hosted-sandbox.json](../evidence/frontend-integration/hosted-sandbox.json) for scoped evidence. The earlier hosted-boundary.json is the 91-test pre-SMTP foundation snapshot, not the final source inventory.

## Deployment and authority

~~~text
Browser HTTPS -> Cloudflare Full (strict) -> existing VPS Caddy :443
  getazums.com -> public gateway -> public TanStack Start renderer
  app.getazums.com /v1/* -> original Rust API -> isolated sandbox PostgreSQL
  app.getazums.com screens -> presentation filter -> application renderer
  private Rust workers / indexer / lab / fixture signer -> sandbox protocols
  private Rust mail worker -> Zoho verified TLS SMTP -> approved owner inboxes
~~~

The sandbox uses the same backend engine and migration lineage, with its existing database-owned tenancy, sessions, MFA, permissions, billing and financial state machines. There is no replacement authentication provider or frontend database. Gmail was used only as the owner's receiving inbox for verification.

Caddy is the only trusted application hop, fixed at 172.29.45.10 on azums_hosted_ingress (172.29.45.0/24). It trusts only the captured published Cloudflare proxy ranges, uses strict parsing, and overwrites X-Azums-Client-IP. Node receives screen GET/HEAD requests with credentials and query strings removed; it has no API upstream, signing key or SMTP credential. Rust requests retain their real Origin, cookie, CSRF and environment. Previous loopback HTTP behavior and cookie names remain the local default.

Hosted startup requires sandbox, exact browser/approved HTTPS origins, one private proxy IP, SMTP mode and explicit pilot addresses. Production/staging fail closed. Browser mutations require exact Origin and CSRF; existing scoped API-key authority remains separate. The authenticated billing callback retains its original signature authority privately and is blocked on public ingress.

Historical M30 OpenAPI/SDK downloads retain their existing local/sandbox metadata and exact contracts. This addendum records the HTTPS base URL and hosted cookie transport; it does not relabel the old SDK or fixture financial evidence as production acceptance.

## Email and access

The Zoho credential belongs to **founder@getazums.com**. Actual DATA submission as **support@getazums.com** returned 550 5.7.1 Sender is not allowed to relay emails, despite the earlier MAIL/RCPT envelope check succeeding. The deployed mailer uses **founder@getazums.com** as From and **support@getazums.com** as Reply-To. Direct support From requires its own Zoho authorization. No account password was used, no IMAP access was enabled, and no provider secrets entered Git, browser code or renderer images.

Approved pilot addresses are founder@getazums.com and support@getazums.com, with a deployment-test override for the verified connected owner blockforgelabs@gmail.com. Registration and invitations are restricted; this is not open signup. The founder application account was left uncreated so the founder can choose a password and enroll a personal authenticator at /app. Deployment QA accounts/organizations are synthetic sandbox data, not customers or platform administrators. Generated test credentials remain private and are not normal founder credentials.

The mailer claims the existing encrypted outbox transactionally, retains original token and Message-ID, checks expiry/consumption, fences concurrent dispatch and commits the dispatch claim before SMTP. Explicit temporary refusals have bounded retries. Lost acknowledgements, timeouts and expired dispatch leases remain unknown without automatic retry. SMTP acceptance is separate from inbox delivery. The explicitly 550-rejected test message was repaired once after fixing its sender, preserving its original identity. No uncertain submission was requeued. The fixture mailbox is disabled in SMTP mode.

## Operating the deployment

Backend/renderer release: sandbox_20261117T142929Z_9d584098. Archive SHA-256: 3351dbe917746c723ffea83f72e09f6c1cdb4f9d22f7b6ca3f52ba7b0312c2c3. Ingress release: ingress_20261117T144921Z. Resolved image identities and private verification reports remain on the VPS and are summarized in repository evidence.

The public site now links to the verified sandbox. Its release is website_20261117T150256Z_83801ffd, archive SHA-256 607f5209a69b144e2db96c279dcf6033ec6262f2cb452943f62713bf7efe7a08. Rebuild it with the public-site builder and the explicit --sandbox-url https://app.getazums.com/app option, validated against the owned domain. The public origin still rejects private /app and /v1 routes; its sign-in link goes to the separate app hostname.

For code commit 9c559ae63d8e3f2eb5cb09ec67049b0d00a706a8, [frontend CI passed](https://github.com/BlockForge-Dev/azums-infrastructure/actions/runs/44111375454) and [hosted SMTP/identity CI passed](https://github.com/BlockForge-Dev/azums-infrastructure/actions/runs/44111375596). Its [broader engineering run](https://github.com/BlockForge-Dev/azums-infrastructure/actions/runs/44111375452) passed Rust and the M13 API groups, then failed the legacy M13 destination-console browser after a workspace switch. Synthetic test sessions and remaining test keys were revoked after hosted verification; financial state was retained.

An isolated reproduction confirmed that an exhausted account's onboarding read returns 429 and leaves the legacy overview unloaded, while a fresh MFA account receives 200 and renders it. Test-only commit 437d7e6192cef3cd96c7f5c56b70ce79d556d933 separates the M13 browser actor from its high-volume API cohort, paces browser organization requests at three per second, and adds path/status-only failure diagnostics. Original API/export identities and all assertions remain. No quota rows, backend limits or financial operations were changed.

That commit's [engineering run](https://github.com/BlockForge-Dev/azums-infrastructure/actions/runs/44118086330) passed Rust but stopped at the fresh-database pre-migration backup, before browser verification. PostgreSQL initialization briefly accepts Unix-socket connections before its final TCP server is ready. The development and fresh-hosted-stack health checks now require the TCP listener, as does the isolated SMTP driver. An isolated initialization test observed the temporary Unix-only phase, then verified a backup after final TCP readiness. The 95 Rust tests, strict Clippy and isolated SMTP scenarios passed again. The active hosted database was preserved. The full engineering rerun remains a separate [tracked gate](https://github.com/BlockForge-Dev/azums-infrastructure/actions?query=branch%3Afrontend%2Flovable-rust-integration); it is not claimed green.

The existing azums-website Caddy owns ports 80/443 and its original certificate volumes. Its active override is /opt/azums/ingress/ingress_20261117T144921Z/website-ingress.override.yaml. **Include that override when operating Caddy**; an old standalone website Compose definition would remove app routing. Root/www website services were preserved while extending Caddy. Only the app A-record address changed in this follow-up; all other DNS values, including mail records, matched the previous snapshot. Cloudflare remains Proxied, Auto TTL, Full (strict).

The azums-hosted-sandbox project has its own PostgreSQL and fixture-signer volumes. Secrets are generated/provisioned under /opt/azums/sandbox/, outside releases. Only the mailer mounts the Zoho password. Include /opt/azums/sandbox/owner-test.override.yaml when recreating API/mailer if retaining the owner test address. Preserve that directory and both volumes. Never delete volumes or restore a database to roll back a renderer.

For rollback, switch ingress to the retained setup-only 503 configuration or verified prior renderer/API images. Keep certificates, secrets and financial state. Migration 26 is additive; do not remove its table or rewrite historical migrations. The original public-only release is retained. App DNS previously pointed to 34.31.118.38, Proxied, Auto TTL; that server's application health was not established.

## Acceptance boundaries

- [x] Public website, exact downloads and separately verified application HTTPS.
- [x] Actual owner-inbox email receipt, verification, MFA, secure session and logout.
- [x] Tenant-scoped API key, wallet scope, revocation, CSRF and proxy-spoof checks.
- [x] Isolated TLS mail concurrency, expiry, duplicate, crash and uncertainty checks.
- [x] Original migration bytes/financial modules preserved; separate backup restore.
- [x] Restricted pilot; no mainnet, real-money, real receiving address or payable QR claim.
- [x] Frontend and hosted SMTP/identity CI passed for the recorded code commit.
- [ ] The broader engineering run remains separately tracked; its pending result is not treated as green.
- [ ] All hosted roles/cross-user journeys, independent review, real chain/provider/PSP acceptance, offsite recovery and commercial launch approval remain separate gates.

Provider references: [Zoho SMTP sender requirements](https://www.zoho.com/mail/help/zoho-smtp.html) and [Caddy trusted-proxy configuration](https://caddyserver.com/docs/caddyfile/options#trusted-proxies). Actual account authorization and deployment results above were checked directly.

