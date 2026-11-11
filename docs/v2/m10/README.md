# V2 M10 - Asset registry and source connection

Status: LOCAL ENGINEERING VERIFIED; MANIFEST SIGNATURE, REAL DUAL-PROVIDER AND HOSTED/FORMAL ACCEPTANCE OPEN.

User authorization: advance the next engineering milestone after locally verified M09. Company, discovery, paid-provider and formal acceptance work remains deferred. Source documents describe requirements; they are not evidence that an implementation or external approval already exists.

Scope: V2 roadmap page 5, items 32-34, architecture section 5. The runtime has an exact three-asset registry, checked integer conversion, and real HTTP reads against two RPC fixture roles. A separate opt-in public metadata checker performs only read calls against one public endpoint per network. No wallet connection, private key, signer request, broadcast, token movement or live payment is enabled.

## Use locally

```text
python tools/dev_stack.py up
python tools/dev_stack.py up --environment sandbox --no-build
```

Open http://127.0.0.1:18080/ and select **Assets & networks** after signing in with MFA. The independent sandbox is http://127.0.0.1:18090/. Inspect exact identities and versions, convert decimal/raw strings, and run a simulated source scenario. An owner/admin/developer/operator can record source checks; all seven current roles can inspect the registry and their organization's history. Finance/approver/auditor cannot initiate source checks. The amount converter is a pure calculation and is available to readers.

The API supports scoped service keys: `organization:read` is required throughout; source history additionally requires `jobs:read`, and recording a source check additionally requires `jobs:write`. Current membership, expiry and revocation still apply. Writes use the existing CSRF header for human sessions. Caller URLs, signing material and arbitrary RPC methods are not accepted.

## Exact manifest and amounts

The [embedded manifest](../../../crates/registry/src/manifest.json) is version `registry-2026-11-12.1`; each asset is version `2026-11-12.1`:

| Asset | Network | Issuer identifier |
| --- | --- | --- |
| USDC_SOL | Solana mainnet | `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` |
| USDT_SOL | Solana mainnet | `Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB` |
| USDC_BASE | Base mainnet, chain 8453 | `0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913` |

Identifiers were rechecked against [Circle's issuer list](https://developers.circle.com/stablecoins/usdc-contract-addresses) and [Tether's supported protocols](https://tether.to/en/supported-protocols/). The [public metadata report](../../../evidence/v2/m10/public-source-checks.json) separately records read-only chain identity, six decimals for all three assets, and the expected original SPL token program for both Solana mints. Download hashes identify the checked issuer responses without copying full pages. These are dated observations, not perpetual authenticity or issuer guarantees.

Every wallet/deposit/checkout/payout/gas/sweep/cross-chain/mainnet operation flag is false. CCTP is disabled and only USDC entries are listed as future candidates. Base USDT, bridged substitutes, wrong network, unknown version, changed decimals and same-symbol lookalikes fail resolution. EVM address case represents the same bytes; SPL identity is case-sensitive. The manifest hash is compiled into the binary and the same version cannot install different content in the database.

Amounts are JSON strings. There is no floating-point conversion or silent rounding. Decimal input has at most six places; zero is valid for this calculation API, while future payment commands must enforce their own positive-value rules. SPL raw values fit u64; ERC-20 raw values fit uint256. Full-width values remain decimal strings in API, database reports and browser output. Native generated round-trip properties and an independent Python integer oracle exercise boundaries and adversarial forms. Schema: [M10 OpenAPI](../../contracts/v2-m10.openapi.json); this is implementation documentation, not formal M05 contract approval.

## Source and evidence boundaries

The bounded Rust JSON-RPC reader checks genesis/chain ID, finalized metadata context, SPL mint/program/initialization or Base contract code plus ABI decimals, and provider-height divergence. Base reads pin code/decimals calls to the returned finalized block number. Strict response ID/version/error checks, timeouts, response-size limits, no redirects/proxy, and a pinned local source origin apply. No tenant controls the destination URL or method. The fixture environment header must match the physical environment.

- `healthy`: both fixture sources match the configured metadata within the 32-height test tolerance. This is metadata agreement only.
- `degraded`: one source is unavailable and the other matches; secondary fallback is labeled. This does not become independently verified metadata or settlement.
- `unknown`: both unavailable, conflicting identity/metadata, invalid RPC envelope/environment or excessive height disagreement. There is no success inferred from an HTTP 200.

The two fixture roles share the same lab/operator and are **not independent providers**. Their synthetic heights and code are not real chain evidence. The 32-height tolerance is a test policy, not a chain-finality guarantee. Mainnet source freshness, independently operated provider choices, SLA/cost/credentials, retry/circuit-breaker and live certification belong to provider and indexing milestones. Public metadata checks use one endpoint per chain and do not close that dual-provider gate.

The API now mounts the generated lab credential solely to exercise local read fixtures; the worker does not mount it. This token already protects a trusted simulation domain and is never a customer signing key or real provider credential. The lab remains capable of its preserved simulated authorization/broadcast fixtures. Production/staging remain blocked. No new external credential is provisioned.

Source reports bind organization, actor/user and optional key ID, request, asset/version, manifest digest and timestamp. List responses are capped at 20; foreign organization/check IDs are inaccessible. Database triggers reject UPDATE and DELETE of registry versions and source reports. This is local append-only enforcement, not external WORM storage or independently signed evidence. Migration 5 is additive; preserve exact applied SQL bytes. Retained activation archives are catalog-checked, not restoration-certified. M09 binaries cannot run against the migration-5 database.

## Verification and acceptance

```text
python tools/check_v2_m10.py
node tools/check_v2_m10_browser.cjs
python tools/check_v2_m10_public_sources.py
```

The last command is optional network-dependent read-only metadata research; CI does not rely on public endpoint availability. Local test evidence is stored under `evidence/v2/m10/`; prior milestone evidence is preserved.

| Roadmap requirement | Engineering scope | Open acceptance |
| --- | --- | --- |
| 32 exact issuer identities, versioned | Exact three-asset manifest, digest, negative identity fixtures, issuer/public metadata observations | **Approval signature absent**. Do not represent SHA256 or a local Git tag as an independent asset-manifest signature. Recheck before any live release. |
| 33 checked raw-unit conversion | String arithmetic, explicit u64/uint256 limits, generated properties and independent integer oracle | Financial command validation and independent review remain future work. |
| 34 dual-provider reads | Actual bounded HTTP transport and deterministic failure/disagreement evidence using two local roles | Real independent primary/secondary providers, deployed failover and live freshness/finality acceptance remain open. |

Next engineering milestone: **M11 external non-custodial signer adapter and key-boundary proof**. Its stop condition remains real signer/key-control certification; local mocks cannot satisfy that gate.

## Local verification - 12 November 2026

| Check | Evidence |
| --- | --- |
| Native Rust | 20 unit tests, including 30,000 generated integer round-trip cases; formatting and all-target Clippy with warnings denied |
| M10 API | [10 groups](../../../evidence/v2/m10/api-checks.json), including an independent Python integer oracle and [39 HTTP source scenarios](../../../evidence/v2/m10/provider-fixtures.json) |
| M10 browser | [8 groups](../../../evidence/v2/m10/browser/browser-checks.json): exact metadata, full-width conversion, invalid input clearing, source distinctions, persistence, roles, tenant switching and physical sandbox sessions |
| Foundation regression | [15 groups](../../../evidence/v2/m10/regression/foundation-regression/runtime-checks.json) |
| Worker regression | [12 groups](../../../evidence/v2/m10/regression/m06-regression/runtime-checks.json) |
| IAM and onboarding APIs | [12 IAM](../../../evidence/v2/m10/regression/m07-regression/api-checks.json) and [11 onboarding](../../../evidence/v2/m10/regression/onboarding-api/api-checks.json) groups |
| Existing UI flows | [6 identity](../../../evidence/v2/m10/regression/browser-regression/browser-checks.json) and [9 onboarding](../../../evidence/v2/m10/regression/onboarding-browser/browser-checks.json) browser groups |
| Public research | [Two issuer reference checks and two single-network public source observations](../../../evidence/v2/m10/public-source-checks.json); no dual-live-provider certification |
| Engineering gates | [32-path/37-operation contract parity, syntax, actionlint, fresh dependency audit and credential scans](../../../evidence/v2/m10/engineering-checks.json) |
| Release binding | [Source/image/check/migration evidence](../../../evidence/v2/m10/release.json) |

Runtime/browser total: 83 passing check groups; the 39 source scenarios are cases inside one API group, not 39 additional groups. Public source observations are recorded separately. Native generated properties span u64 and wide decimal strings, with full uint256 boundary checks and full-range randomized API checks by the independent integer oracle.

The release record distinguishes the first backend candidate from the final UI candidate. Only the conversion-result clearing behavior changed between those images; Rust/SQL did not change. Historical M09 test tooling was scoped to the organizations it actually initializes: registry-only organizations can legitimately defer creating their onboarding row until its first GET. Prior evidence is untouched.

Preview: [desktop](../../../evidence/v2/m10/browser/registry-desktop.png) and [mobile](../../../evidence/v2/m10/browser/registry-mobile.png). No hosted CI, deployed live provider pair, independent review or manifest approval signature is claimed.
