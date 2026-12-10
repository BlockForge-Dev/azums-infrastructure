# Remaining external and local acceptance gates

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**External integration and production readiness: NOT TESTED by this local gate.** All recorded local checks passed; these conditions are not waived by test counts.

## Explicit local coverage limits

- **RSG-G02 (phase 3)**: Financial futures are cancelled deterministically after a committed dispatch/provider effect; actual API and observer OS kills are separate drills. A funded kill with an independently surviving provider process is not certified.
- **RSG-G03 (phase 9)**: Normal HTTP reads, synthetic history, bounded soak and in-process financial races are measured. These do not establish sustained funded throughput or every module write capacity/backlog-drain limit.
- **RSG-G04 (phase 10)**: PostgreSQL ENOSPC is injected in an 8 MiB RAM-backed tablespace, with CPU/memory bounds on the database. Whole host/PGDATA exhaustion and OOM are not exercised.
- **RSG-G05 (phase 11)**: A bounded two-minute soak and explicitly synthetic historical rows are recorded. This cannot establish long-run leak freedom, production retention or hosted capacity.
- **RSG-G06 (phase 5)**: Executed RPC, signing, screening and payment verification cases are listed. Automatic multi-provider failover and universal jitter/circuit-breaker behavior are not asserted.

## External acceptance prerequisites

| Product | Acceptance still required |
| --- | --- |
| Wallets | Real customer device/passkey, narrowly approved provider creation and independent accepted customer-control proof. All earlier temporary creation permissions remain closed; this session creates only QA workspaces. |
| Assets/collections/checkout | Official USDT identity/processing and supported-network acceptance; genuine funded testnet deposits, independent payer QR/destination/expiry/status checks and partial/late/overpayment demonstrations. TEST_USDT is explicitly synthetic. |
| Payouts/batches/treasury | Genuine customer-approved funded testnet dispatch, original receipt/recovery and controlled-wallet sweep acceptance. Local proofs do not authorize mainnet, larger batches or autonomous signing. |
| Gas sponsorship | Real Solana fee-payer/Base paymaster acceptance within separately approved budgets and customer authorization. |
| CCTP | Genuine source burn, accepted Circle attestation and original destination mint/finality certification on supported test networks. |
| Compliance | Genuine supported-network AnChain/provider coverage, contractual/credential validity and authorized review workflow acceptance. Simulated signed screening is not sanctions clearance. |
| Verified Outcomes/recovery | External issuer/key distribution and trusted context, independent original finality/failed-finality/signing-uncertainty evidence and accepted operator recovery drills. A business assertion remains distinct from settlement. |
| Developer delivery | The agreed real external HTTPS receiver and end-to-end event acceptance; it remains unconfigured. Local TLS delivery/retry/receiver deduplication is tested. |
| Billing | Actual provider lifecycle/renewal and usage-to-invoice acceptance, tariff/cost/margin approval, supported collection/settlement currencies and explicit customer authorization. Live collections remain closed. |
| Operations/security | Hosted resource allocation, measured targets/alerts, offsite recovery, independent security review and applicable production approval. |

No new provider permission, real staff grant, funding, production checkout, push or deployment follows from these local reports.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
