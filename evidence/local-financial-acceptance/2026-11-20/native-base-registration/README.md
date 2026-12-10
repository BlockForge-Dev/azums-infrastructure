# Local Base account registration and provider boundaries

**The full twelve-area requirement and full local implementation remain incomplete.** No VPS, push, genuine wallet creation, smart-account deployment, funding or financial provider request occurred.

Source fingerprint: `6679c7a8d113085d7e78469b35b421a7f30da487209917e03e87311462d61aee`. Base commit: `1e011868d8198afb5e3aa5072ab49f6204822e16` on `engineering/local-financial-acceptance`. [Validation](validation.json) records the source-bound private archive and checksum.

This fixed source passes 228 regular Rust tests, fourteen backend gates with four separately exercised infrastructure tests, and four frontend gates with 131 tests. Twenty-six actual Rust responses validate against OpenAPI. Cached dependency auditing reports zero vulnerabilities with no ignored advisories; advisory and yanked metadata were not refreshed.

The provider layer includes a pinned Base Sepolia LightAccount v2/EntryPoint v0.7 codec, independent OpenSSL Keccak reference, fresh finalized code/owner/account observations, complete approval-content binding and a bounded one-shot Gas Manager quote adapter. These tests are protocol/storage vectors, not genuine provider acceptance.

Migration 0057 connects registration of existing customer-controlled smart accounts to the existing Rust backend. Exact code review and observation records are immutable, tenant-bound and non-authorizing. Concurrent original requests retain one account and observation; changed ownership/authority, scoped-key borrowing, revoked MFA and tampering fail. Registration creates no transfer or successful usage. The existing Lovable Gas screen reads actual Rust records and preserves exact six-decimal balances and original request identity after a lost response. Restricted monitoring distinguishes smart-account observations and economic cross-chain parents from internal legs.

A network-isolated restore preserves 195 tables/sequences, financial and registration guards, 5 authenticated source archives and 2 independently verified signed receipts. One isolated drill took 130.935 seconds. Private encryption keys remain a separate recovery prerequisite; no production recovery or reliability target is certified.

The Base financial workflow still needs smart-account-specific principal reservations, tenant/global company budgets, original quote/signing/bundler fences, distinct UserOperation and bundle identities, exact operation receipt/effect reconciliation and customer execution controls. Native CCTP admission/signing/dispatch/attestation orchestration, accepted-network external screening and genuine USDT processing also remain incomplete. Genuine customer/device/funded/provider/commercial/production acceptance is separate. See [Base integration](../../../../docs/native-base-paymaster.md) and [the twelve-area record](../../../../docs/local-financial-acceptance.md).
