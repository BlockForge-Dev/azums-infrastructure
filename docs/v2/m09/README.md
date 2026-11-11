# V2 M09 — Tenancy and sandbox onboarding

Status: LOCAL ENGINEERING VERIFIED; REAL PROVIDER, HOSTED AND FORMAL ACCEPTANCE OPEN.

The user requested the next engineering milestone after M08 and has explicitly deferred discovery/company/provider work. Those deferred gates stay open. M09 extends the existing IAM foundation; it does not fabricate legal clearance, real KYB, commercial tariffs or certification of financial modules that do not yet exist.

Source: V2 roadmap p. 5, M09, items 29–31; BRD company/security requirements; PRD organization-home and sandbox journey. Scope is API/DB enforcement, usable onboarding and clearly disabled live access.

## Local product slice

- Existing organizations, seven roles, invitations, MFA, scoped keys, expiry, rotation/revocation and audit remain enforced server-side.
- A new **Workspace setup** page stores a minimal declared business name, two-letter country-code format, business-model category and versioned sandbox notice acknowledgment. These are declarations, not independent identity, registration or jurisdiction verification. No KYB documents, private keys, bank details or beneficial-owner IDs are requested.
- Owners/admins edit declarations and submit a sandbox KYB request. Owners/admins/finance select an unpriced sandbox profile. Other members read status; service keys with `organization:read` read metadata but cannot manage onboarding.
- Sandbox profile choices are `sandbox_free` and `evaluation`, catalog `sandbox-catalog-v1`. Neither supplies a commercial tariff, payment obligation, production entitlement or new financial permission.
- Simulated KYB progresses `not_submitted` → `submitted` → `in_review` → `fixture_approved` / `fixture_rejected`. Only the trusted development operator CLI applies review decisions. There is no tenant self-approval or vendor callback endpoint.
- The live-eligibility panel always shows blockers for release, legal, real compliance, security and production-plan approval. A fixture approval or profile selection cannot enable production. Existing schema constraints keep `production_enabled=false` and `legal_status=pending`.

## Run and use

```text
python tools/dev_stack.py up
python tools/dev_stack.py up --environment sandbox --no-build
```

Open `http://127.0.0.1:18080/` (local) or `http://127.0.0.1:18090/` (independent sandbox). Register, retrieve the verification token through the development mailbox, enroll an authenticator and create a workspace. Follow [the identity quickstart](../../engineering/m07-quickstart.md) for the existing local MFA/key steps; it is historical setup guidance, not a V2 certificate.

Local mailbox: `python tools/dev_fixture.py mailbox your-address@example.test`. For the isolated sandbox use `python tools/dev_fixture.py --environment sandbox mailbox your-address@example.test`. No SMTP or real mailbox control is certified. A token is returned privately once; never paste it into chat or commits.

In **Workspace setup**, save a test business declaration with its sandbox acknowledgment, select a sandbox profile, and submit a simulated review. Sandbox diagnostics remain available independently; no real business approval or payment is required to develop locally.

To exercise a review, run the following in the intended development project using UUIDs from its own onboarding response:

```text
python tools/dev_fixture.py kyb-review <organization-id> <submission-id> in_review fixture_case_demo
python tools/dev_fixture.py kyb-review <organization-id> <submission-id> fixture_approved fixture_case_demo
```

The case reference must begin `fixture_case_`; the second step must match the first case. Decisions require explicit local/sandbox fault-fixture enablement. Refresh the page to see **Simulated approval**; live access remains unavailable. For sandbox commands add `--environment sandbox` before `kyb-review`. Operator review is a fixture operation, not an independent compliance reviewer or real approval.

## Consistency and security boundaries

Every tenant route authenticates current membership/scopes before object lookup, locks the organization and refreshes authorization under that lock. New queries bind organization ownership, including submission-ID lookups. Profile/plan/submit mutations require an expected revision; stale updates conflict instead of overwriting another edit. Profile changes increment the declaration version and invalidate its current review. Historical submission snapshots remain readable and their identity/snapshot fields cannot be rewritten by an UPDATE. No HTTP deletion endpoint exists; this is not independently certified WORM/retention storage.

The review fixture locks the same organization, requires the current submission/profile version, enforces review transitions, and treats an exact terminal replay as idempotent. Old-profile decisions and foreign organization/submission pairs fail. Audit events contain actor, request, object and version/status metadata without raw identity documents. Development-operator events use nil actor UUID plus explicit `actor_type=development_fixture_operator`; no real reviewer identity is invented. Production activation attempts by authorized active members generate a committed denial event before the 403 response.

Physical local/sandbox sessions use different HttpOnly/SameSite=Strict cookies: `azums_session` and `azums_sandbox_session`. Cookies are not port-scoped; distinct names prevent simultaneous sessions overwriting one another on the same host. The server selects only its environment's cookie. Sandbox logout clears only the sandbox cookie. Existing local sessions keep their name; previously logged-in sandbox users may need to sign in again. Distinct names do not isolate cookies from an untrusted server sharing the loopback host. Production session isolation needs a separately reviewed host/HTTPS configuration. HTTP development cookies do not establish HTTPS production session readiness.

## Acceptance and gaps

| V2 requirement | Local evidence target | Remaining gate |
| --- | --- | --- |
| 29 — tenant isolation | Actual profiles, KYB submissions, plan selection, memberships, keys, audit and diagnostic jobs; foreign IDs and insufficient scopes denied | Wallets, orders, financial ledger, invoices and webhook histories do not exist yet. Their isolation must be tested when delivered, not counted as passing because missing routes return 404. |
| 30 — keys/MFA | Existing IAM suite plus new onboarding permissions, revocation/demotion and physical-cookie isolation | Hosted and independent assessment remain open. |
| 31 — production default-deny | Real DB/API denials despite simulated approval and plan selection, with auditable blockers | Real KYB provider, legal/security review, tariff/plan eligibility and live release are deferred/unimplemented. |

Migration 4 is additive. Do not change applied SQL bytes/checksums. Pre-activation archives are retained under ignored `.local/backups`; catalog checking is not restoration certification. Older M08 binaries cannot run against migration 4. Use compatible images or a separately restored database for rollback; never reset the current volume.

Verification commands and final local results are recorded under `evidence/v2/m09/`. No hosted CI, external mail delivery, genuine customer acceptance, legal permission or independent review is inferred from local test success.

## Local verification, 12 November 2026

| Check | Result / evidence |
| --- | --- |
| Rust | 16 unit tests; formatting and workspace/all-target Clippy with warnings denied pass |
| Onboarding API | [11 groups](../../../evidence/v2/m09/api-checks.json): declarations, notice/version conflicts, roles/scopes, actual tenant objects, review transitions, stale snapshots, revocation, DB/API production denials and both physical environments |
| Final onboarding browser | [9 groups](../../../evidence/v2/m09/browser-final/browser-checks.json): complete local/sandbox signup, MFA, setup, simulated review, read-only roles, session separation, logout, delayed workspace responses and desktop/mobile layouts |
| Foundation regression | [15 groups](../../../evidence/v2/m09/foundation-regression/runtime-checks.json), using the retained M08 harness against migration 4 |
| Historical worker/IAM regressions | [12 worker](../../../evidence/v2/m09/m06-regression/runtime-checks.json), [12 IAM](../../../evidence/v2/m09/m07-regression/api-checks.json) groups |
| Final legacy browser regression | [6 groups](../../../evidence/v2/m09/legacy-browser-final/browser-checks.json) |
| Engineering gates | [Recorded checks](../../../evidence/v2/m09/engineering-checks.json): refreshed RustSec audit, workflow lint, syntax, route contract coverage and credential scans |
| Source/runtime binding | [Local release record](../../../evidence/v2/m09/release.json): exact migration checksums, image IDs, source hashes and retained archive catalog checks |

The original 8-group onboarding browser report and screenshots are preserved beside the final 9-group run. The final run adds delayed-response workspace-switch coverage after a UI-only fix; these are successive candidates, not additive test counts. The release record distinguishes the earlier backend regression image from the final UI image. No claim of a hosted workflow run or independently certified release is made.

Preview: [desktop](../../../evidence/v2/m09/browser-final/onboarding-desktop.png), [mobile](../../../evidence/v2/m09/browser-final/onboarding-mobile.png). Next engineering milestone is **V2 M10: asset/network registry and source connection**. Provider selection and real issuer/source validation remain explicit dependencies.
