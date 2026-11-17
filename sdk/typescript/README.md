# Azums server-side TypeScript SDK — local M30

This private, unpublished package targets Node.js 22+ and the implemented sandbox API. It does not provide private-key custody, signing, production credentials or automatic retries. Keep API credentials on your server, outside source control. The constructor rejects browser use and unsafe API origins; serialization redacts its key.

Use `import { AzumsClient } from './dist/index.js'` from the downloaded package. Construct with `baseUrl`, `organizationId`, `apiKey` and optional `timeoutMs`. Call `client.request(operationId, input)` using the generated `Operations` types. Supported writes require an explicit stable `idempotencyKey`; paths and bodies match the OpenAPI snapshot. Read the guide at `/developers` and exact schemas at `/developers#reference`.

`AzumsError` retains sanitized status/code and server `requestId`. `AzumsTransportError.outcomeMayBeUnknown` is true for an interrupted write. The client sends once, follows no redirects and does not retry. Retain the original key/resource and inspect original state before deciding on a retry. No HTTP acknowledgement proves payment completion.

Amounts remain exact raw-unit strings. Customer-signed public envelopes and external approvals are separate from SDK transport; customer private signing material must never enter the SDK. Human-only approval, treasury, billing and consent actions remain in the MFA workspace.

Source generation: `python tools/generate_v2_m30.py`. Build/type-check with TypeScript 5.9.3 using `tsc -p sdk/typescript/tsconfig.json`. No runtime dependency is required. The repository's `tools/package_v2_m30_sdk.py` creates the deterministic local ZIP. No npm publication, independent usability study, hosted deployment or real provider acceptance is implied.
