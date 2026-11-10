# SC-001 - Add USDT on Solana

Version: 0.1.2 | Recorded: 10 November 2026 | Status: USER-CONFIRMED SCOPE; NOT IMPLEMENTED

Authority: the user's direct instruction, "we will add usdt for the solana". This supersedes the original PDFs' native-USDC-only limit for Solana. The originals remain intact as provenance; the amended charter and this record express the new scope.

| Network | Original scope | Amended MVP scope |
| --- | --- | --- |
| Solana | Native USDC | Native USDC and issuer-issued USDT |
| Base | Native USDC | Native USDC |
| Conditional CCTP route | Solana/Base USDC | Solana/Base USDC; unchanged by this amendment |

## Requirements and milestone impact

| Area / requirement IDs | Required amendment | Milestones |
| --- | --- | --- |
| Charter, BRD and product boundary | Record the explicit asset/network matrix and preserve unrelated exclusions | M00, M02, M05 |
| Legal service/asset eligibility; BR-006 | Include Solana USDT in the counsel-reviewed activity/issuer/asset analysis | M03, M21, M24 |
| Registry, wallet and balance; BR-009 to BR-012 | Verify exact USDT issuer mint, program, decimals and network; asset-key every amount | M08, M09 |
| Observation and deposits; BR-013 to BR-017 | Parse USDT transfers, track correct token accounts/finality, and reject look-alikes | M10, M12 |
| Payout and controls; BR-018 to BR-026 | Bind approvals and signatures to USDT identity; define cross-asset spending-limit semantics without assuming parity or conversion | M09, M13, M14, M17 |
| Obligations and evidence; BR-027 to BR-031 | Keep USDC/USDT allocations distinct; receipts identify exact asset and source | M15, M16 |
| Sandbox, SDK and UI; BR-034 to BR-038 | Show asset explicitly, provide isolated USDT fixtures, and document verified test-network support | M06, M20 |
| Billing and finance; BR-039 to BR-044, BR-046 | Reference source asset/operation; deduplicate units without treating transferred token value as SaaS revenue | M04, M19, M20 |
| Independent assurance and release | Certify the enabled Solana USDT signer/asset path explicitly | M21-M24 |

BR-032 and M18 remain the conditional USDC CCTP workflow. M11's Base observer does not gain USDT support. Exact implementation schemas and acceptance contracts are frozen later at M02/M05; this change record does not silently rewrite their future approvals.

## Required negative and failure cases

- A same-symbol token with the wrong mint is rejected.
- USDT cannot fulfill a USDC obligation, or vice versa, by matching the display amount.
- Amounts use each verified asset's integer base units; no assumed decimals or fixed token identifiers appear in this packet.
- Signer approval cannot be replayed after asset, recipient, amount or network changes.
- Concurrent USDT intents obey the published asset-aware budget policy; no implicit USDC/USDT exchange rate is used.
- USDT payout timeout/restart does not create a second economic payment.
- A USDT request on Base or on the USDC-only CCTP route is unsupported.
- Test fixtures are labeled simulated. Test-network token availability and equivalence must be checked before claiming an issuer-backed USDT integration.

## Acceptance boundary

The user's product decision is recorded now. Mint verification, issuer controls, legal eligibility, actual signer integration, live/test-network validation and release approval remain open. No USDT mainnet operation, provider certification or deployment is claimed.
