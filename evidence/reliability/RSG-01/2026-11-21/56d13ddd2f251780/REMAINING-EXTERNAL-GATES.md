# Remaining external and production gates

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

Mandatory before production: accepted customer device ownership with real custody provider; funded testnet deposit/payout/batch/treasury and recovery demonstrations; approved Solana fee payer and Base paymaster budgets; genuine CCTP burn/attestation/mint; accepted network-specific screening and review; trusted outcome receipt issuer; official USDT identity/coverage; real external HTTPS webhook receiver; approved tariffs/provider costs/currencies and renewal lifecycle; hosted security, capacity, offsite restore and operations acceptance.

Local TEST_USDT is an explicitly simulated six-decimal asset, not official Tether. QA passkeys and raw node fixtures establish local behavior only. No live financial execution is authorized.

These prerequisites are mandatory for production and are deliberately separate from the scoped local verdict.

Measured upper cohort: 32 concurrent complete financial workflows, 16 pooled connections. This is not a saturation ceiling or a production TPS claim. The unchanged 32-request ingress guard is shared by the API and measured financial handlers; financial admission remains 64 new / 32 recovery and 8 per tenant per lane. Recovery has separate capacity. Existing 20-item batch bound remains. Higher financial cohorts use declared finite QA-only gas approvals; negative exhaustion proofs remain mandatory.

Worker pressure uses 1/2/4 distinct OS processes, two independent receiving streams, 43 Solana and 47 Base events. Fixture due times are accelerated to avoid waiting a minute for each read-only lookup. Production lease checks, finality, signing, budgets and uniqueness are unchanged. This does not certify arbitrary network volume or provider subscription capacity.

The 60-minute soak exercises normal read APIs and synthetic history growth, not an hour of funded execution. It cannot prove indefinite leak freedom, retention/archival policy, contractual availability or hosted scaling. Shared host activity limits causal interpretation of one-run performance comparisons.

Reproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.
