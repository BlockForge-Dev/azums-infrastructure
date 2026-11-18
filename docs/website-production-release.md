# Production website promotion

Promote the verified Lovable public website and beta enquiry experience to https://getazums.com. The public form uses the existing Rust API and production PostgreSQL, with encrypted enquiry storage and independent genuine Zoho support/applicant deliveries. The public website host is allowed only for the beta request route; customer and staff authentication retain their existing exact application origin.

Caddy forwards only POST /v1/public/beta-requests with its trusted client address, stripped visitor forwarding headers and a 16 KB body limit. Website rendering remains a public GET/HEAD gateway. Production intake requires its explicit flag and genuine SMTP configuration. No customer signup is implied by a beta request.

The production Rust API, payment worker and mailer must share the same schema-aware build. Additive migrations 29, 30, 32, 33 and 34 are necessary to load the existing trusted backend build; migration 31 remains unfinished and is excluded. Before migration, back up production PostgreSQL, verify the archive listing and every previous SQL checksum, and snapshot original IAM and financial rows. Preserve the existing database container, secrets, customer frontend images, staging services and disabled financial execution. After migration, assert original data fingerprints and earlier checksums are unchanged.

Promote the committed branch to main, deploy its exact artifact, validate HTTPS, public routes, asset/font downloads, Origin/CSRF rejection, customer API isolation, form reset and thank-you dialog, then submit one labelled operational enquiry to the founder address and verify independent Zoho acceptances and safe replay. SMTP acceptance is distinct from inbox placement. Use a new schema-aware build with intake disabled for rollback after migration; never start an older SQLx binary against newer migrations or restore a database over new requests.

Deployment and verification evidence will be recorded separately. No live payment, customer signing policy or provider provisioning approval is enabled by this release.


## Activated and verified

Production public website: https://getazums.com. Beta form: https://getazums.com/site/contact. Active release `real_20261118T220654Z_cfa78d1d`, source `cfa78d1d051a2913829db3483096e748b1b47de7` on main. The final main merge differs from the built `06fda80f06c7a272193cdbf2236753e30f4d5b13` only in the contract test. Git comparison and complete packaged-input hash equality verified all deployed application inputs were identical before reusing the successful build; the release was tagged and recorded against main.

[Deployment evidence](evidence/website-production/deployment.json) confirms a verified backup archive listing, additive migration application, unchanged earlier migration checksums and original production record fingerprints, preserved database/customer frontend containers and unchanged staging containers. Migration 31 remains excluded. Live payments and customer signing remain disabled.

[Hosted browser evidence](evidence/website-production/hosted-browser.json) verifies 28 public routes through Cloudflare HTTPS, www canonical redirects, desktop/mobile modal and form reset, original-request replay, exact Origin/CSRF restrictions and the separation between public, customer and staging APIs. It uses genuine production responses with no interception. [Zoho readback](evidence/website-production/zoho-mail-readback.json) confirms one accepted support notification and one accepted applicant confirmation for a labelled founder operational enquiry. Both have one attempt; all original production data fingerprints remain unchanged. Inbox placement is not independently verified.

Local checks passed: four website unit tests, eight API boundary tests, strict Clippy, two public gateway tests, genuine isolated PostgreSQL/TLS SMTP delivery scenarios, exact historical/current API contract and deterministic SDK checks, and the production build. [Hosted GitHub checks](evidence/website-production/hosted-ci.json) did not start because of account payments/spending-limit restrictions. This is separate from passing local validation and actual production checks.
