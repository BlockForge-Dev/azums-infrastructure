# Azums public website launch

Historical public-only launch record. The subsequent restricted sandbox is now at https://app.getazums.com/app; see [hosted-sandbox-integration.md](hosted-sandbox-integration.md) for current transport, email, pilot limits and the required Caddy Compose override. Retain that override when updating Caddy.

17 November 2026. The user authorized connecting the existing Hostinger VPS, Cloudflare domain and Zoho mail. The first public release is the landing page and developer reference. This is not public customer onboarding, a hosted financial API, or real-money acceptance.

## Verified deployment

| Item | Current evidence |
| --- | --- |
| Website | https://getazums.com — trusted HTTPS, rendered desktop/mobile browser checks passed |
| Canonical hostname | https://www.getazums.com redirects permanently to the apex |
| Public documentation | https://getazums.com/docs — searchable reference for 255 existing Rust operations |
| Downloads | `/openapi.json` and `/sdk/azums-sdk.zip` match repository bytes exactly |
| Contact | `support@getazums.com`; a `mailto:` link, with no submitted form or claimed SMTP integration |
| VPS | Existing Hostinger KVM 2, Ubuntu 26.04.1 LTS, Manchester; Docker already installed |
| Release | `website_20261117T124755Z_5ec898f1` |
| Archive SHA-256 | `4d6d101166023c2fed01f974c5b1d17f325afd9c59d42c36d86628d2c1b35f65` |
| Server location | `/opt/azums/releases/website_20261117T124755Z_5ec898f1`; `/opt/azums/current-website` points to it |
| Compose project | `azums-website`, with renderer, public gateway and Caddy |
| DNS | Apex and `www` A records changed from `34.31.118.38` to the verified Hostinger VPS `2.24.128.187`; both now Proxied, Auto TTL |
| Cloudflare proxy/SSL mode | Full (strict), manual mode; explicitly saved and verified in the authenticated domain dashboard |
| Email | Existing Zoho MX, SPF, DKIM, DMARC, verification and ZeptoMail records retained |

The private deployment key stays in the ignored, access-restricted local deployment directory. Its public half was enrolled through the existing signed-in Hostinger account. No password reset, provider password, cookie export, API token or mail credential was needed. Provider sessions and deployment credentials do not enter the website build.

## Topology and exposure

```text
Visitor HTTPS -> Cloudflare -> Hostinger :443 Caddy (verified TLS)
                                  -> public gateway :8080 (private Docker network)
                                      -> TanStack Start renderer :3000 (private)
Zoho <- existing domain MX/TXT records
```

Caddy retains ACME certificate data in dedicated Docker volumes, redirects HTTP to HTTPS and `www` to the apex. Only ports 80/443 are published by this stack. Renderer and gateway run without root, with read-only filesystems, dropped capabilities and no backend secrets. The pre-existing SSH service remains available.

The public gateway permits only the landing page, documentation, logo/favicon, approved public static assets and exact contract/SDK downloads. It discards visitor credentials and query strings, never forwards `Set-Cookie`, and has no Rust, database or signing upstream. Private application/API/checkout/admin paths return 404. Mutations return 405. HTML uses hashes of actual hydration scripts in its CSP. `Cache-Control: no-store, no-transform` preserves contact links and script bytes through Cloudflare; its default email rewriting was detected during edge verification and corrected at the origin without weakening browser security checks.

Do not route the current local API onto this domain by replacing its Origin header or publishing its internal port. Public website deployment does not satisfy the authenticated backend's hosting requirements.

## Rebuild and operate

From the repository root:

```powershell
python tools/prepare_public_website.py --domain getazums.com --contact-email support@getazums.com
node --test tools/check_frontend_gateway.test.mjs tools/check_website_server.test.mjs
python tools/check_frontend_generator.py
python tools/check_public_website.py --require-cloudflare
```

The builder creates an isolated release and ZIP under ignored `.local/website-builds/`, including an exact file-hash manifest. `--preview` permits example-domain local testing and marks the package non-deployable. It never deploys automatically or copies Rust configuration, database files, signers, local secrets, Git history or provider sessions.

On the VPS, within the selected verified release directory:

```sh
docker compose --project-name azums-website build web
docker compose --project-name azums-website up -d
docker compose --project-name azums-website ps
docker compose --project-name azums-website logs --tail 50 caddy
```

Before future releases, inspect actual listeners and existing services, verify the archive and every manifest hash, then use a new release directory. Preserve the project name and certificate volumes. Never extract over another release or copy local credential directories into an archive. Docker base tags receive patch updates; record their resolved digests for each release and test updated images before reuse.

Detailed launch validation, screenshots, DNS rollback snapshots and SSH metadata remain under ignored `.local/launch/` and `.local/website-builds/`. A public summary belongs in `evidence/frontend-integration/website-launch.json`. These new website checks do not replace the earlier authenticated integration and Rust evidence.

Hosted CI initially found a cross-platform schema-digest mismatch: the legacy Windows contract file had CRLF while Git and Linux had LF, with identical JSON content. The generator now hashes the LF-normalized source and tests both forms. Documentation labels that digest explicitly. No Rust contract or exact download bytes were rewritten; downloaded OpenAPI/SDK bytes are checked separately. The final release includes this portability correction.

## Rollback

For an application release rollback, use the last verified website release's Compose file with the same `azums-website` project name and its exact image, then verify HTTPS and update the `current-website` symlink. Keep the certificate volumes. Do not restore a database or remove any volumes. The initial release `website_20261117T121312Z_d39e4841` remains on disk, but lacks the CDN `no-transform` fix; do not silently restore its email rewriting issue while proxying through Cloudflare.

For this first DNS cutover, the captured original apex and `www` records were A → `34.31.118.38`, Proxied, Auto TTL. Restoring those entries would return traffic to the previous server; its health was not established. Restore only those two web entries if that rollback is deliberately required. Leave all mail records and unrelated application subdomains untouched. The previous zone SSL mode was Automatic / Full; it is now manual Full (strict), which validates origin certificates for all proxied hostnames in the zone. Do not weaken it to repair a certificate problem on a future application hostname; provision that hostname's certificate first.

## Remaining authenticated-platform gates

- Permit exact reviewed HTTPS sandbox origins, add Secure-cookie behavior and validate reverse-proxy/client-IP trust and rate limiting in the existing Rust identity path.
- Add and test actual Zoho/ZeptoMail verification delivery through the existing outbox boundary, with securely provisioned mail credentials, retries, expiry and duplicate handling. Do not expose the fixture mailbox command publicly.
- Prepare isolated hosted sandbox PostgreSQL/worker/signer-fixture secrets and durable backups; validate restoration before inviting users. Never move the local fixture database into a real-money environment.
- Repeat registration, verification, MFA, invitation, tenant isolation, CSRF, revocation, exact amounts, uncertain results and financial authorization checks through the final HTTPS browser origin.
- Only then publish a sandbox application hostname. Existing `app`, `api`, `admin`, `callbacks` and `status` DNS entries still refer to the previous server and are not evidence of an Azums deployment there.
- Real balances, genuine payment destinations/QR, native settlement, live providers and independent acceptance remain separate existing backend gates. Mainnet and real-money execution stay disabled.

Use `founder@getazums.com` for direct founder conversations and `security@getazums.com` for security reports. The public launch uses the already approved support mailbox; it does not change provider account ownership or recovery email.

Cloudflare Full (strict) requires a trusted, unexpired certificate matching the origin hostname; both origin hostnames passed trusted HTTPS checks before proxy activation. See [Cloudflare's official setup](https://developers.cloudflare.com/ssl/origin-configuration/ssl-modes/full-strict/). The origin's `no-transform` directive follows [Cloudflare's documented email-obfuscation behavior](https://developers.cloudflare.com/waf/tools/scrape-shield/email-address-obfuscation/).
