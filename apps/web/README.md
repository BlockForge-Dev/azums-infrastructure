# Azums connected frontend

This is the only frontend application. The active website is in `src/components/site`, the customer workspace in `src/components/connected`, and the Lovable admin dashboard in `src/components/internal/lovable`. Shared UI components are in `src/components/ui`.

Historical static pages required by the backend's local fixture tests are isolated in `tests/fixtures/legacy-web` at the repository root. They are test inputs, not an application to develop or deploy as the current UI. The SDK archive is `sdk/typescript/azums-sdk.zip`.

React 19 / TypeScript / TanStack Start Node renderer using the Lovable visual system.
The existing Rust M30 API, PostgreSQL, custody model and financial state machines remain authoritative. No frontend database, service key or replacement auth provider is used. There is no mock runtime or financial success fallback.

Use Node 24 and Bun 1.4.4. From this directory:

```sh
bun install --frozen-lockfile --ignore-scripts
bun run build
bun run typecheck
bun run test
bun run lint
```

From the repository root, with the existing local fixture stack already healthy:

```sh
python tools/frontend.py --environment local
```

Open **http://127.0.0.1:18080/app**. Sign in using an existing Azums account or create one. Email verification uses the existing local-fixture delivery channel, not live email. The existing `azums-api local-mailbox <fixture-email>` operator command retrieves local verification messages; it is deliberately not a public browser endpoint. Set up an authenticator and save the recovery codes when shown.

The foreground supervisor moves only the API's published loopback port to 18083, starts the Node renderer on 18150, and serves both behind the original 18080 origin. Rust's configured Origin and internal container port remain unchanged. No secret file is supplied to Node. Stop with Ctrl+C, or from another terminal:

```sh
python tools/frontend.py --environment local --stop
```

The supervisor restores the original API port and legacy interface without resetting the database or deleting volumes. An isolated sandbox uses `--environment sandbox` and ports 18090/18093/18160; the two gateways have separate upstreams and existing backend-selected cookie names. The launcher refuses arbitrary origins or port sets. A forced supervisor kill or host crash requires restoring the ordinary `compose.yaml` API publication manually; never remove volumes to repair UI routing.

Paths: `/` is the branded landing page (`/site` is an alias). `/app` and `/app/<module>` are authenticated; `/docs` and `/checkout/<backend-issued-token>` are public. `/developers` aliases `/docs`; `/pay/<token>` aliases canonical checkout. `/legacy` opens the prior interface during rollout. API/SDK paths retain Rust's exact responses. Unsupported admin/operator browser surfaces return 404.

The forms expose backend-defined fields and permission-filtered operations. Complex signed packages/policies use schema-validated JSON inputs; the browser does not generate customer signatures. Token amount entry is optional and converts through the selected registry asset/version with exact integer arithmetic. Token raw, native fee and USD minor units remain distinct.

Mutation requests never retry automatically. An uncertain result locks its form and retains a payload digest/original request identity in memory across page/form changes; no payload, key or credential is saved to browser storage. After reload or session loss, inspect the original backend record using its existing customer/merchant reference before doing anything else. The browser does not provide a new durable financial intent store.

Original evidence documents can be downloaded only after their backend digest matches the exact UTF-8 bytes. Such an integrity check does not establish payment finality, independent signature validity or business fulfillment. Authoritative CSV bytes are not rewritten for spreadsheet escaping.

Public checkout is read-only and anonymous. It currently shows fixture status and backend expiry only: addresses/QR are null, real balances are absent and real-money execution remains disabled. Do not send funds.

Regenerate types/operation metadata with `python tools/generate_frontend_contract.py` from the root. Verify with `--check`. The contract snapshot stays unchanged. Tests also decode 66 retained actual M30 HTTP wires; these retained wires are separate from fresh browser integration evidence.

Fresh rendered gate (mutates new synthetic tenants only):

```sh
python tools/prepare_frontend_integration.py
python tools/prepare_frontend_webhook.py
node tools/check_frontend_integration.cjs
```

Playwright is loaded from the repository's existing `.local/qa` installation. Credentials, public capability tokens, screenshots and detailed local evidence remain under ignored `.local/`. The browser gate deliberately loses one real backend acknowledgment and checks that it cannot cause a fresh-key retry.

See [implementation status](../../docs/frontend-integration-status.md) and the original [audit](../../docs/frontend-integration-audit.md). This local gateway is not a hosted deployment: HTTPS origins, Secure cookies, trusted client-IP handling and independent/live acceptance remain separately gated by the backend audit.

The separate public-website release uses this same frontend with `VITE_AZUMS_WEBSITE_ONLY=true`. Build it with `python tools/prepare_public_website.py --domain getazums.com --contact-email support@getazums.com` from the repository root. Only approved public pages and exact documentation downloads are exposed; there is no API, database, checkout or authentication upstream in that deployment. Its contact button opens the visitor's email client. Backend email delivery is still the existing local fixture channel. See the [launch record and rollback procedure](../../docs/go-live.md).
