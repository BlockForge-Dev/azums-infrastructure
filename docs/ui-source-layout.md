# UI source ownership

`apps/web` is the only current frontend application. It uses React 19, TypeScript, Tailwind and TanStack Start/Router. UI work belongs in these directories:

- `apps/web/src/components/site`: current public website.
- `apps/web/src/components/connected`: current customer workspace and billing.
- `apps/web/src/components/internal/lovable`: current Lovable admin screens.
- `apps/web/src/components/ui`: shared components reached by current pages.
- `apps/web/src/routes`: page routes.
- `apps/web/src/api`: typed Rust API clients and contracts.

The unused alternate marketing pages, old locked-admin view, unused shared components and unused helper hook were deleted after tracing imports from all application routes and entry points. The two tests that exclusively exercised the retired marketing page were removed with that page; current frontend tests remain.

The previous `apps/dashboard`, `apps/website` and `apps/developer` folders were removed from the application tree. Eleven static assets remain required by existing fixture-mode backend and browser regressions, so they were relocated without content changes into `tests/fixtures/legacy-web`. The Rust changes are asset include paths only. The SDK archive moved into its owning `sdk/typescript` folder, retaining its exact bytes and `/sdk/azums-sdk.zip` download URL. Docker build inputs, packaging and verification tools now use those paths. Financial API handlers, authentication rules, migrations and financial state machines are unchanged.

Historical milestone documents and evidence retain their original paths as historical descriptions. Current source ownership is defined here and in the root README. Historical fixture assets are not a second product frontend.

Validation: TypeScript, 76 frontend tests, production frontend build, eight API security tests, six gateway/renderer tests, generated contracts, exact router/OpenAPI parity, deterministic SDK packaging and Rust formatting passed. The runtime import graph has no remaining unreachable TypeScript source files, excluding tests/test setup. The contract check's pre-existing count of 31 extensions was corrected to 32 with an explicit check for the already implemented staff-record GET; exact router/method parity remains enforced. Source cleanup does not deploy or change database/provider state. Detailed verification is in `evidence/ui-cleanup/2026-11-19/verification.json`.
