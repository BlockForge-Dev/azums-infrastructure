# Azums

Azums is a greenfield B2B stablecoin infrastructure product for controlled payments and verifiable business outcomes.

| Network | MVP assets |
| --- | --- |
| Solana | Native USDC and issuer-issued USDT |
| Base | Native USDC |

Customers retain wallet keys and signing authority. Azums coordinates authorization, payment tracking, reconciliation, evidence, exceptions, and separate subscription/usage billing. CCTP is conditional and USDC-only in this plan.

Target: conditional private beta in May 2027. This is a target, not a release commitment or evidence of readiness.

## Current milestone

**M06 - Engineering foundation. Local engineering verified; hosted acceptance open.**

At the user's request, company setup is deferred and work has moved to the first engineering milestone, M06. [Roadmap status](docs/engineering/roadmap-status.md) keeps the deferred M00-M05 acceptance visible. No earlier Azums implementation, test result, certification, or milestone status carries into this project.

Start with the [M06 engineering scope](docs/engineering/m06.md) and [local runbook](docs/engineering/runbook.md). The source PDFs are preserved under [docs/source](docs/source/README.md). The [Solana USDT scope change](docs/m00/scope-change-usdt-solana.md) records the user's amendment to those PDFs. The [M00 packet](docs/m00/README.md) remains available without blocking local simulated building.

The workspace contains a Rust API, PostgreSQL-backed diagnostic worker, simulator, migrations, local Compose setup and CI workflow. Current operations are simulated local diagnostics. No mainnet integration, customer tenancy, production deployment or verified legal approval is claimed.

## Run locally

```text
python tools/bootstrap_local.py
docker compose build api
docker compose up -d
python tools/check_m06.py
docker compose run --rm simulator
```

Inspect `http://127.0.0.1:18080/v1/system` and `/health/ready`. The diagnostic API requires the generated local token for writes; there is no customer dashboard yet. The [runbook](docs/engineering/runbook.md) covers prerequisites, native development, verification, stop and rollback.

Founder model: the user is the solo founder and will lead the build from the ground up through launch. Product ownership and technical delivery sit with the founder. Legal name, incorporation, funding and specialist appointments remain pending.

For remaining founder decisions, see the [country, team and budget choice guide](docs/m00/founder-options.md). The solo-founder model is confirmed; country and budget remain unselected.
