# Azums

Azums is a greenfield B2B stablecoin infrastructure product for controlled payments and verifiable business outcomes.

| Network | MVP assets |
| --- | --- |
| Solana | Native USDC and issuer-issued USDT |
| Base | Native USDC |

Customers retain wallet keys and signing authority. Azums coordinates authorization, payment tracking, reconciliation, evidence, exceptions, and separate subscription/usage billing. CCTP is conditional and USDC-only in this plan.

Target: conditional private beta in May 2027. This is a target, not a release commitment or evidence of readiness.

## Current milestone

**M07 - Organizations, access control and sandbox onboarding. Local engineering verified; hosted acceptance open.**

At the user's request, company setup is deferred and work has moved to the first engineering milestone, M06. [Roadmap status](docs/engineering/roadmap-status.md) keeps the deferred M00-M05 acceptance visible. No earlier Azums implementation, test result, certification, or milestone status carries into this project.

Start with the [M07 engineering scope](docs/engineering/m07.md), [sandbox quickstart](docs/engineering/m07-quickstart.md) and [local runbook](docs/engineering/runbook.md). The source PDFs are preserved under [docs/source](docs/source/README.md). The [Solana USDT scope change](docs/m00/scope-change-usdt-solana.md) records the user's amendment to those PDFs. The [M00 packet](docs/m00/README.md) remains available without blocking local simulated building.

The workspace contains a Rust API, PostgreSQL-backed diagnostic worker, simulator, organization identity/access controls, a local dashboard, migrations, Compose setup and CI workflow. Current operations are simulated local diagnostics. No mainnet integration, production deployment or verified legal approval is claimed.

## Run locally

```text
python tools/bootstrap_local.py
docker compose build api
docker compose up -d
python tools/check_m07.py
```

Open `http://127.0.0.1:18080/` for sandbox onboarding. Email delivery uses the encrypted local mailbox fixture described in the [quickstart](docs/engineering/m07-quickstart.md). Inspect `/v1/system` and `/health/ready` for runtime scope and readiness. The [runbook](docs/engineering/runbook.md) covers prerequisites, native development, verification, stop and rollback.

Founder model: the user is the solo founder and will lead the build from the ground up through launch. Product ownership and technical delivery sit with the founder. Legal name, incorporation, funding and specialist appointments remain pending.

For remaining founder decisions, see the [country, team and budget choice guide](docs/m00/founder-options.md). The solo-founder model is confirmed; country and budget remain unselected.
