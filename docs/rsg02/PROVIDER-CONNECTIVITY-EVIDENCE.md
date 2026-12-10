# Genuine provider connectivity - 22 November 2026

Latest local repair: [original-wallet bounded-request reconciliation](proposals/bounded-original-request-v2/README.md) has made no additional provider requests and is not activated. The earlier read allowances below are consumed and their observations are historical, not a fresh continuation permission. The owner is unsure about the old approval prompt; no non-approval assertion or customer ownership result is inferred. No further email is authorized or scheduled.

Application source/checkpoint `56d13ddd2f251780...` / `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; candidate artifact digests in [release manifest](release-manifest.json). The Rust diagnostic ran in the **older existing deployed** backend image `sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b`. This distinction is mandatory: deployed-runtime connectivity is not candidate financial acceptance.

## Two direct Alchemy identity reads

Operation `RSG02-ALCHEMY-TWO-IDENTITIES`; private `alchemy-identity-3d8d0497d0.json`. Founder approval `call_6c0faa070aaf4adf8f79f44881fba620` allowed two requests / 10 compute units / US$0.01, with no retries or further operations.

| Network / method | Genuine result | Measured request duration / bytes |
| --- | --- | --- |
| Solana Devnet / getGenesisHash | PASS: `EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG` | 0.225 s / 81 bytes |
| Base Sepolia / eth_chainId | PASS: `0x14a34` | 0.104 s / 43 bytes |

Command: `python tools/rsg02_alchemy_identity_probe.py .local/rsg02/20261121T222247Z-5e023960 --execute --approval-reference <the recorded approval>`. Existing key stayed on the host. Exactly two requests were attempted, no redirect/retry, no subscription or customer address/transaction request. The probe checked fixed TLS hosts and identities matching the Rust implementation; it did **not** itself execute the Rust adapter. Isolated tests covered correct identities, wrong network, oversized replies, no retry and no secret output.

## Existing Rust provider diagnostic

Operation `RSG02-DEPLOYED-RUST-CONNECTIVITY-ONCE`; private `rust-readiness-3f83ac7838.json`. Founder approval `call_1dcb841a579e4432af5bf60b512aa3aa` allowed one diagnostic, at most five query requests / 10 Alchemy CU / US$0.01. Command: `python tools/rsg02_rust_readiness_probe.py .local/rsg02/20261121T222247Z-5e023960 --execute --approval-reference <the recorded approval>`; internally one `docker exec azums-staging-api-1 azums-api integration-status`. The inspected staging image was pinned; Paystack test mode was checked before execution.

| Provider | Actual deployed Rust result | Meaning and remaining scope |
| --- | --- | --- |
| Alchemy | configured=true, connection=connected, mode=test | Both supported testnet identities validated. Genuine balances/transactions/assets, subscriptions/reconnect, checkpoints/backfill and failure recovery still require their own bounded tests. |
| Turnkey | configured=true, connection=connected, mode=test | Existing platform identity and outside-root-quorum validation passed. This does not enumerate every policy or prove customer ownership, denied signing, creation, revocation or transfer authority. |
| Paystack | configured=true, connection=connected, mode=test | Test API plan-list authentication succeeded. Checkout initialization, paid TEST callback, verified activation, renewal/cancellation and invoice reconciliation are not accepted. |
| AnChain | configured=true, connection=not_checked, mode=read_only_intelligence | No AnChain query/credit was consumed; balance/expiry, Base/testnet/sanctions coverage remain unverified. |

This one operator process is not separately instrumented account usage: the bounded source path allows up to two Alchemy, two Turnkey and one Paystack query, but no independent account invoice/credit counter was captured. Do not report an exact billed cost or a verified remaining balance. The two direct Alchemy requests are independently counted; the extra Rust queries have a five-request ceiling, not a separate packet-capture claim.

Across these two approved provider operations: no creation, wallet signing, broadcast, payment, provider mutation, AnChain query, purchase, plan change, server configuration change or real-fund movement. No continuous service was started or stopped. Existing background traffic was not measured by these probes.

Public cost estimate, not actual account billing: Alchemy lists getGenesisHash at 10 CU and eth_chainId at 0 CU; at the published $0.525 per million PAYG CU, 10 CU is $0.00000525. [Unit schedule](https://www.alchemy.com/docs/reference/compute-unit-costs), [pricing plans](https://www.alchemy.com/docs/reference/pricing-plans), checked 22 November 2026. Each one-off budget is consumed; neither approval permits more calls or purchases.

Verdict: **PASS for the named identity/connectivity checks only**. All financial, ownership, screening, CCTP, billing lifecycle, hosted capacity and production gates retain their independent verdicts. No financial transaction or provider wallet activity ID exists for these read-only operations.

## Original customer wallet readback: six further approved queries

Approval `call_9deced6506be469e9d815fed876520e8` separately authorized one local original-case diagnostic, at most seven Turnkey queries. Six ran: identity, parent configuration, policies, complete bounded activity inventory, child inventory and original credential lookup. There was no matching activity requiring the seventh direct activity read. Five parent activities, one unchanged historical child, zero matching case creations and zero original-credential child bindings were returned. [Result, scope and remaining gate](WALLET-ORIGINAL-READBACK-RESULTS.md). This invocation is consumed; it is not permission for recurring checks.

No VPS/SSH, database operation, provider submission, signing, permissions or financial effect was exercised by this follow-up. Local ten-case tests verified the new operator separately, and all 862 previous application inputs remained unchanged. The observed platform remains outside the original root quorum with no delegated allow policy, but customer-only wallet ownership remains unaccepted because no matching child was found. Account invoice/usage was not independently measured. A support draft is prepared and unsent pending explicit external-email instructions.
