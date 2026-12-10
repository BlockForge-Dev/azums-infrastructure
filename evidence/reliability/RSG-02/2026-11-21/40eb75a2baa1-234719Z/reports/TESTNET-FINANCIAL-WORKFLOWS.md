# Genuine testnet financial acceptance register

Source `56d13ddd2f251780…`, checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; [artifact/commands manifest](release-manifest.json). Environment: local implementation and accepted simulation evidence only. Intended networks: Solana Devnet/Base Sepolia. Operation `RSG02-FINANCIAL-REVIEW`; genuine transaction IDs: none. Current Solana/Base financial verdicts: NOT TESTED. Zero real funds, testnet broadcasts and provider credits in this run.

| Journey | Existing local proof | Genuine acceptance still required |
| --- | --- | --- |
| Wallet/destination | Enrollment fences, ownership/tenant checks | Customer-controlled provider wallet and exact approved receiving account |
| Collections/checkout | Exact units, destination binding, finality, partial/over/late handling | Genuine issuer-supported deposit for each scenario; payer browser/QR journey; independent chain evidence |
| Payout/batch | Authorizations, uniqueness, reservations and recovery | Customer-approved funded testnet payout, small batch within existing 20-item bound, original-signature recovery |
| Treasury | Explicit and policy-controlled sweeps with local evidence | Genuine controlled-wallet sweep with fixed destinations, limits and custody proof |
| Gas | Local fee-payer/paymaster journals and budget checks | Real Solana fee payer and supported Base paymaster/smart-account path under separately approved budgets |
| Outcomes/reconciliation | Signed receipt distinguishes chain settlement from business assertions | Genuine chain, fees, authorization, receipt signature, webhook and reconciliation match |
| Recovery | Fenced unknown dispatch, failed-finalized and crash tests | Bounded interruption of approved testnet workflow; no unauthorized duplicate external effect |

Use a single stable request/operation identity, with original provider activity and chain transaction identities. For each case preserve seven-way comparison: API state, database state, chain result, customer authorization, webhook, signed receipt and reconciliation. Raw amounts remain asset-aware integer strings; never pass financial amounts through floating-point formatting or assume all assets have two decimals.

## Execution prerequisites and stop conditions

Verify chain identity, token issuer/deployment, decimals and receiver ownership before funding. Establish source wallet, test-token allowance, gas/rent budget and maximum number of transactions. No mainnet endpoint, broadcast or real customer asset. After an uncertain dispatch, reconcile the original signature/activity; do not create a replacement to get a green result. Stop on mismatched financial evidence or unaccounted fee/reservation.

`TEST_USDT` is local synthetic material. It is never official Tether USDT. Official-network USDT acceptance remains NOT TESTED unless issuer/deployment and genuine supported environment are established; unavailable official testnet scope stays separately untested.

Commands for local repeatability are in the release manifest and sealed [RSG-01 packet](../../evidence/reliability/RSG-01/2026-11-21/56d13ddd2f251780/README.md). No external financial command was executed. Failed scenarios/limits: no payer/device/chain evidence in this run. Remaining prerequisites are provider readiness, customer authority, numeric budgets, approved hosted deployment and retained operation-specific evidence.
