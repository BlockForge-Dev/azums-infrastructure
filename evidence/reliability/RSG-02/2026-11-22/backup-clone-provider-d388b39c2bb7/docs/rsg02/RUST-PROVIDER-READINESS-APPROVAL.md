# Proposed next operation: one Rust provider-readiness diagnostic

Executed once on 22 November under explicit founder approval. Deployed Rust reported Alchemy/Turnkey/Paystack TEST connected and AnChain not checked. [Evidence and limits](PROVIDER-CONNECTIVITY-EVIDENCE.md). The original scope below is historical; its one-invocation budget is consumed.

Prepared, **not approved or executed**. The two direct Alchemy identity reads completed successfully under their own two-request approval; that budget is consumed and does not authorize this next operation.

Use `tools/rsg02_rust_readiness_probe.py` (default prints scope only). One pinned SSH session verifies that the staging API still runs the inventoried backend image `sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b`, then invokes the existing `azums-api integration-status` operator exactly once. Stop if the image, staging label or test-key mode differs. No image upload, service restart, new database connection/migration, account grant or HTTP administrator sign-in is involved.

The existing Rust read-only diagnostics inspect mounted configuration and query:

- Alchemy: Devnet genesis hash and Base Sepolia chain ID, at most 2 RPC requests / 10 publicly scheduled compute units.
- Turnkey: existing platform credential authentication (`whoami`) and parent configuration/quorum, at most 2 query requests. Requests are authenticated using local API-key stamps; no provider wallet signing activity is requested. Verify that the platform principal is outside the root quorum. This alone does not prove all signing policies or customer ownership.
- Paystack: one TEST-mode plan-list GET (`/plan?perPage=50`). No transaction initialization, subscription, charge, renewal, plan change or purchase.
- AnChain: configuration metadata only; **zero** credit-consuming requests.

Proposed budget: **one diagnostic invocation, at most five provider query requests, US$0.01 maximum incremental charge**, no purchases, top-ups, recurring services or automatic retries. Stop if known pricing/limits would exceed the budget. At current public Alchemy PAYG prices, the 10 CU component is approximately $0.00000525; exact account tariffs, balance and usage remain separately unverified. Turnkey's published signing prices concern provider on-chain authorization events; these two query requests do not request one. Do not claim independent account metering from a diagnostic connection status.

Sources checked 22 November 2026: [Alchemy unit costs](https://www.alchemy.com/docs/reference/compute-unit-costs), [Alchemy pricing](https://www.alchemy.com/docs/reference/pricing-plans), [Turnkey pricing and signature definition](https://www.turnkey.com/pricing). Private account terms take precedence over public estimates.

Deadlines: 30 seconds for the one operator process, 60 seconds for SSH, bounded output; no retry after failure/timeout. Return only allowlisted configured/mode/connection/network/timestamp fields, image identity and hashes. Provider credentials, identity key and request stamps remain inside the existing backend process/server. No customer keys are exported.

Record PASS/FAIL connection evidence independently for each provider. The deployed image is older than the local release candidate, so this is **deployed Rust connectivity evidence**, not candidate functional/financial certification. No wallets, deposits, signing, payouts, sanctions checks or live billing are authorized. No infrastructure change occurs; on failure close the process/session, preserve the sanitized result and stop. Provider audit/access logs may record reads.
