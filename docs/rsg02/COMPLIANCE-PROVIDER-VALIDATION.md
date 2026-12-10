# AnChain.AI screening validation

22 November update: approved host/configuration review confirmed the staging key/settings mount with provider `anchain_data` and environment `staging`. The deployed Rust diagnostic reports configured=true, connection=not_checked. No AnChain query/credit was consumed. The earlier absence of a local settings file is not absence of host configuration; accepted financial screening remains BLOCKED.

Verdict BLOCKED for accepted financial screening. Source `56d13ddd2f251780…`; checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; artifact/commands [release manifest](release-manifest.json). Operation `RSG02-ANCHAIN-LOCAL-AUDIT`; environment local source/configuration audit. Zero AnChain requests/credits, no queried blockchain addresses, no paid package purchase.

`crates/providers/src/anchain.rs` is an intelligence adapter. It fixes the TLS origin, puts the API key in a header, bounds input/output and makes one request without an automatic retry after an uncertain response. It validates exact address binding, score/level consistency and freshness. Its protocol enum contains only `solana_mainnet` and `ethereum_mainnet`.

Returned intelligence explicitly carries `financial_clearance=false`, `sanctions_check_completed=false`, `testnet_applicable=false`, `base_network_verified=false`. This must not become accepted sanctions clearance or silently substitute Ethereum/mainnet intelligence for Base/testnet screening. No-result, stale, contradictory or unsupported responses cannot authorize financial activity. Existing compliance review/case rules remain the authority; AnChain data and reviewer assertions must remain distinguishable from verified settlement.

No local `anchain-staging.json` was found in the audited private settings directory. A VPS or account configuration may exist and has not been inspected. The claimed 1,000-credit allowance, expiry, endpoint eligibility, per-request charging and available Solana/Base/sanctions products are unverified. The $1,000 package is unapproved.

## Required bounded acceptance

1. Approved account metadata review confirms actual credits, expiry, entitled endpoints, networks and pricing before any query.
2. Obtain provider confirmation of Base and Solana coverage and sanctions semantics; unsupported products stay blocked. Select approved public addresses and record the reason for each query.
3. Approve a numeric request/credit budget; query once per case, preserve response metadata and consumption before/after. Never retry a lost paid response blindly.
4. Exercise score, classifications, flagged/manual-review cases, invalid auth, exhausted credits, timeout, stale/incomplete/contradictory data and unsupported network behavior. Simulated negatives remain distinct from actually exercised provider failures; do not deliberately burn free credits to induce exhaustion.
5. Bind accepted results to tenant/case, reviewer permission, evidence digest and expiry; verify Command Center display and fail-closed financial policy.

Commands inspected: the existing API `provider-test anchain-score` operator. It has not been executed, because it performs a real credit-consuming query and only accepts the currently supported intelligence protocols. There is no invented Base endpoint in the integration.

Failed scenarios/limits: missing local settings; no verified endpoint/network/sanctions coverage; no current live response or quota evidence. Remaining prerequisites: account review, credential provisioning, accepted coverage contract, numeric budget and approval. A successful HTTP score response alone cannot close this milestone.
