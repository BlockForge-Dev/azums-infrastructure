# Azums

The current frontend is **[`apps/web`](apps/web/README.md)**: React 19 and TypeScript for the public website, customer workspace and Lovable admin dashboard. Start UI work there.

| Location | Purpose |
| --- | --- |
| `apps/web/src/components/site` | Current public website |
| `apps/web/src/components/connected` | Current customer workspace |
| `apps/web/src/components/internal/lovable` | Current Lovable admin dashboard |
| `apps/web/src/components/ui` | Shared components used by the current UI |
| `apps/api`, `crates` | Existing Rust backend |
| `sdk/typescript` | Server SDK and its downloadable ZIP |
| `tests/fixtures/legacy-web` | Frozen inputs required by historical local backend/browser tests |

Azums V2 is a B2B non-custodial stablecoin infrastructure platform for fintechs and payment businesses. Planned capabilities cover wallets, customer deposit destinations, collections, checkout, payouts/batches, gas sponsorship, treasury sweeps, risk controls, Verified Outcomes, recovery, developer tools and separate infrastructure billing.

**Active milestone: V2 M34 - Finance, legal and go-to-market readiness preparation. Local preparation verified: 36 offline tests, six illustrative invoices and exact 708/708 USD minor-unit postings. The 354 minor units of fixture collections are simulated; actual cash and funded reserves are unknown. All 17 product claims remain scoped, with nine open launch gates and DO_NOT_ENABLE_LIVE. Full M34 and specialist/customer/provider/hosted acceptance remain open. The runtime remains M30.**

The user replaced the previous blueprint with the six V2 PDFs on 11 November 2026 and requested starting from the beginning. Start with the [M34 finance and readiness guide](docs/v2/m34/README.md), [M33 pilot and benchmark guide](docs/v2/m33/README.md), [M32 operational recovery guide](docs/v2/m32/README.md), [M31 security assessment preparation](docs/v2/m31/README.md), [M30 developer/support guide](docs/v2/m30/README.md), [M29 billing guide](docs/v2/m29/README.md), [M28 recovery and Failure Lab guide](docs/v2/m28/README.md), [M27 receipt and verifier guide](docs/v2/m27/README.md), [M26 outcomes guide](docs/v2/m26/README.md), [M25 CCTP guide](docs/v2/m25/README.md), [M24 risk control guide](docs/v2/m24/README.md), [M23 treasury sweep guide](docs/v2/m23/README.md), [M22 Base sponsorship guide](docs/v2/m22/README.md), [M21 Solana sponsorship guide](docs/v2/m21/README.md), [M20 financial policy guide](docs/v2/m20/README.md), [M19 batch guide](docs/v2/m19/README.md), [M18 payout guide](docs/v2/m18/README.md), [M17 checkout guide](docs/v2/m17/README.md), [M16 collections guide](docs/v2/m16/README.md), [M15 Base USDC guide](docs/v2/m15/README.md), [M14 Solana replay guide](docs/v2/m14/README.md), [M13 destination/attribution guide](docs/v2/m13/README.md), [M12 wallet provisioning](docs/v2/m12/README.md), [M11 signer adapter](docs/v2/m11/README.md), [M10 registry](docs/v2/m10/README.md), [M09 onboarding scope](docs/v2/m09/README.md) and [M08 foundation](docs/v2/m08/README.md) and [sequencing decision](docs/v2/m08/sequence-decision.md). The [M01 preparation packet](docs/v2/m01/README.md) remains deferred, with no invented customer evidence. Founding references: the [M00 review packet](docs/v2/m00/README.md), [founder charter](docs/v2/m00/charter.md), [current M00–M35 roadmap](docs/engineering/roadmap-status.md) and [V2 source index](docs/source/v2/README.md).

| Network / route | Planned assets |
| --- | --- |
| Solana | Native USDC and official Tether-issued USDT |
| Base | Native USDC |
| Solana ↔ Base | Native USDC via CCTP; sandbox baseline and separately gated live route |

Customer asset signing remains with the fintech, end user or verified external non-custodial signer. Azums does not hold customer keys or pooled payment principal. Initial target: a conditional May 2027 private beta; product descriptions are plans, not current live availability.

Current service-by-service implementation and evidence boundaries: [platform services and financial reliability](docs/platform-service-implementation.md). It distinguishes the twelve-product target, genuine-record staging activity, isolated engineering demonstrations and remaining native acceptance gates.

## Run the engineering workspace

```text
python tools/dev_stack.py up
python tools/fixture_demo.py --network solana --asset USDT
```

The stack runs the API, workers, database, fixture-only chain lab, resumable indexer and isolated protocol signer fixture. The demo waits for persisted synthetic phases; it is not a payment. Local dashboard: `http://127.0.0.1:18080/`. Public capability page: `/site`; developer guide, reference and help: `/developers`; private SDK download: `/sdk/azums-sdk.zip`. Open **Signer connections** for customer-approved fixture packages and receipts; see the [M11 guide](docs/v2/m11/README.md) for the external customer helper. To start the independent sandbox, run `python tools/dev_stack.py up --environment sandbox --no-build`. See the [M08 guide](docs/v2/m08/README.md) for offline builds, validation and safe stop/rollback.

## Preserved and reassessed local work

The repository retains the Rust API/worker, migrations, simulator and identity dashboard from the V1 plan. M08 adds the fixture lab/indexer and isolated stack tooling, and reruns the existing diagnostic, IAM and browser regressions. This is local V2 M08 evidence, not automatic transfer of V1 certification. M09 adds tenant onboarding, simulated KYB, sandbox plan selection and default-deny live eligibility. Future financial-module isolation and formal/provider acceptance remain open.

Historical evidence: [V1 M06](docs/engineering/m06.md), [V1 M07](docs/engineering/m07.md) and [V1 roadmap snapshot](docs/engineering/roadmap-status-v1.md). Historical founding artifacts remain in [docs/m00](docs/m00/README.md) and are superseded by [docs/v2/m00](docs/v2/m00/README.md). Original source PDFs remain unchanged.

The existing [local runbook](docs/engineering/runbook.md) and [identity-sandbox quickstart](docs/engineering/m07-quickstart.md) describe the preserved V1 simulated application, not a V2 completion certificate. There are no live chain transfers or production activation.

## Check the founding packet

```text
python tools/check_v2_m00.py
```

This verifies local source hashes, artifact integrity and document consistency. It does not sign the charter or validate external company facts. The user-named founder is Obinna Victor, working solo; independent identity verification, incorporation, equity/IP records, financial budget and specialist appointments remain explicitly pending where required by the V2 roadmap.

Hosting update: the founder reports Hostinger VPS payment completed and existing Zoho/Cloudflare accounts. These services still require configuration; local releases do not imply a VPS deployment or live signing provider.
