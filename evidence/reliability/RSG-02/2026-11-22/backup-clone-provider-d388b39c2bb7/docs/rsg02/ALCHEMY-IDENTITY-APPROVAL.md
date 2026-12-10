# Proposed next provider operation: two Alchemy network-identity reads

Executed once on 22 November under explicit founder approval. Both identities passed, exactly two requests, no retries. [Evidence](PROVIDER-CONNECTIVITY-EVIDENCE.md). The original scope below is historical; its budget is consumed and grants no further requests.

Prepared, **not approved or executed**. This is connectivity evidence only, not full Rust adapter or financial workflow acceptance. The prior staging database-copy approval does not authorize provider usage.

Tool: `python tools/rsg02_alchemy_identity_probe.py .local/rsg02/20261121T222247Z-5e023960` prints the scope only. The execution form additionally requires `--execute --approval-reference <the specific founder approval>`. Keys remain on the VPS; no wallet/customer private credential is used or exported.

One strictly pinned SSH session reads the existing Alchemy staging settings from the staging API's read-only mount. It performs only:

1. `getGenesisHash` at the fixed Solana Devnet Alchemy host; verify the exact Devnet genesis hash already used by Rust.
2. `eth_chainId` at the fixed Base Sepolia Alchemy host; verify `0x14a34`.

No redirects/retries, address/transaction retrieval, subscriptions, signing, provisioning, funding, mainnet, other providers, purchases, plan changes, new credentials or service changes. Each TLS request has a 10-second deadline and 64 KiB response bound; the SSH operation has a 60-second deadline. Failure stops the sequence without retry. Persist a private dispatch marker before connection, then record sanitized identity/timing/results and source hashes. Secrets and key-bearing URLs are never printed. Ordinary provider/access logs may record the reads.

Proposed approved usage ceiling: **two RPC requests / 10 Alchemy compute units**, with **US$0.01 maximum incremental charge** and no top-ups or purchases. Stop rather than knowingly exceed these limits. Public schedule estimate: getGenesisHash 10 CU + eth_chainId 0 CU, at $0.525 per million CU = $0.00000525 if billed at that public PAYG rate. This is an estimate/inference, not verification of this account's tariff, remaining credits or actual invoice. Failed requests may still consume quota; they are not repeated.

Primary sources checked 22 November 2026: [Alchemy compute-unit costs](https://www.alchemy.com/docs/reference/compute-unit-costs), [Alchemy pricing plans](https://www.alchemy.com/docs/reference/pricing-plans). No customer balance or funded status is inferred from a paid historical invoice.

No financial rollback exists: these reads create no wallet, transfer, entitlement or ledger effect. On failure preserve evidence, close the connection and stop. Do not rotate keys, restart services or alter provider configuration under this scope.

Turnkey ownership/signing, Paystack lifecycle, AnChain credit/coverage, CCTP and continuous observers remain separately gated. In particular, no AnChain trial credit is spent before balance/expiry/endpoint eligibility is established, and no temporary Turnkey creation/signing permission is granted by this approval.
