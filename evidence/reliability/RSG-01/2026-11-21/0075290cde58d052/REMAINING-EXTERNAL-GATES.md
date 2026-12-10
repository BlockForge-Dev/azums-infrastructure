# Remaining external gates and local limits

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` (825 files). Gate: `.local\rsg01\final-642483388ca1`; primary QA: `aa6a98723565`. The unchanged Git commit alone does not identify these uncommitted changes.

**External integration and production readiness: NOT TESTED.**

| Area | Required independent acceptance |
| --- | --- |
| Wallets | Customer device/passkey and narrowly approved real provider creation/ownership proof; earlier permissions remain closed. |
| Assets/collections/checkout | Official USDT identity and supported-network processing; genuine funded payer/partial/late/overpayment demonstrations. |
| Payouts/batches/treasury | Customer-authorized funded testnet dispatch, recovery and controlled-wallet sweeps. Existing 20-item bound remains. |
| Gas/CCTP | Approved real fee payer/paymaster budgets; genuine burn, accepted Circle attestation and original mint/finality. |
| Compliance/outcomes/recovery | Accepted network coverage and real screening review; trusted receipt issuer and independently verified original outcomes. |
| Developer delivery | Agreed real HTTPS staging receiver and end-to-end delivery; external delivery remains unconfigured. |
| Billing | Genuine renewal/lifecycle, tariff cost/margin approval, settlement currencies and explicit customer authorization. |
| Operations | Hosted capacity/alerts, offsite restore, independent security review and production approval. |

TEST_USDT and QA signing/screening prove local protocol behavior only. These checks authorize no production activation.

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

## Reproduction and evidence

From `C:/Users/hp/God`, run `python tools/check_rsg01.py` with installed offline dependencies and local Docker. The stage logs retain exact results. The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. Individual commands: `python tools/check_rsg01_extension.py process`, `python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. A focused run is not a substitute for the full final gate.

[Source-bound evidence](../../evidence/reliability/RSG-01/2026-11-21/0075290cde58d052/README.md) retains machine-readable manifests, source hashes, the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.
