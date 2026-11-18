# Production website promotion

Promote the verified Lovable public website and beta enquiry experience to https://getazums.com. The public form uses the existing Rust API and production PostgreSQL, with encrypted enquiry storage and independent genuine Zoho support/applicant deliveries. The public website host is allowed only for the beta request route; customer and staff authentication retain their existing exact application origin.

Caddy forwards only POST /v1/public/beta-requests with its trusted client address, stripped visitor forwarding headers and a 16 KB body limit. Website rendering remains a public GET/HEAD gateway. Production intake requires its explicit flag and genuine SMTP configuration. No customer signup is implied by a beta request.

The production Rust API, payment worker and mailer must share the same schema-aware build. Additive migrations 29, 30, 32, 33 and 34 are necessary to load the existing trusted backend build; migration 31 remains unfinished and is excluded. Before migration, back up production PostgreSQL, verify the archive listing and every previous SQL checksum, and snapshot original IAM and financial rows. Preserve the existing database container, secrets, customer frontend images, staging services and disabled financial execution. After migration, assert original data fingerprints and earlier checksums are unchanged.

Promote the committed branch to main, deploy its exact artifact, validate HTTPS, public routes, asset/font downloads, Origin/CSRF rejection, customer API isolation, form reset and thank-you dialog, then submit one labelled operational enquiry to the founder address and verify independent Zoho acceptances and safe replay. SMTP acceptance is distinct from inbox placement. Use a new schema-aware build with intake disabled for rollback after migration; never start an older SQLx binary against newer migrations or restore a database over new requests.

Deployment and verification evidence will be recorded separately. No live payment, customer signing policy or provider provisioning approval is enabled by this release.
