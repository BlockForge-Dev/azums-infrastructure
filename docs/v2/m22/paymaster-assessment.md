# Base sponsorship design assessment

Reviewed: 15 November 2026. Status: DEVELOPMENT MODEL ONLY; NO PRODUCTION PROVIDER OR CONTRACT SELECTED/CERTIFIED.

The [ERC-4337 specification](https://ercs.ethereum.org/ERCS/erc-4337) separates the customer account, bundler, EntryPoint and paymaster, and describes deposits from which operation costs are charged. The [Base paymaster reference](https://github.com/base/paymaster) provides a verifying-paymaster example and an estimation/signature workflow. These are design references, not evidence that Azums has a usable agreement, audited deployment, funded account or supported endpoint. Their current contents were read during this milestone; no code, dependency or deployment from either is incorporated.

For local engineering we use a named transfer-only fixture model with pinned symbolic EntryPoint/paymaster references, explicit customer binding, a zero-value Base USDC transfer scope, separate customer/company protocol signatures, exact fee liability, quotas and conservative recovery. The `v0_7` model marker is an internal compatibility placeholder. It does not select that EntryPoint version for production or claim compatibility with later ERC-4337/7702/account implementations. Native implementation/version choice requires a new reviewed provider/contract record.

| Decision | Local behavior | Required native evidence |
| --- | --- | --- |
| Eligible account | Owner/admin registers an existing strict Base fixture wallet and customer protocol binding; document/hash immutable | Actual account address, deployed code/implementation/factory, owner verification, supported EntryPoint and upgrade policy |
| Customer asset authority | Exact customer-signed token intent remains mandatory; company signs only a separate bounded protocol obligation | Verified account signature validation, replay/nonce domain and signer custody/policy certification |
| Call allowlist | Only the modeled native Base USDC transfer selector, recipient, amount and zero ETH value | Exact account execution ABI, USDC calldata, no unintended approve/delegatecall/batch/upgrade paths, chain-aware transaction simulation |
| Gas quote | Deterministic modeled cost, gas/price/ceiling checks and maximum liability held | Version-specific call/verification/pre-verification/paymaster/post-operation limits, L1 data costs and signed quote lifetime |
| Sponsor funds | Tenant-editable modeled allowance; canonical separate fee ledger | Company-controlled funding policy, real EntryPoint/paymaster deposit, allowance allocation and independent chain reconciliation |
| Abuse/reentry | Quotas, immutable request identity, serialized admission, one-use dispatch; negative validation-reentry fixture | Independent EVM contract tests/audit for validation/postOp reentrancy, griefing, malicious accounts, fraud and real rejection behavior |
| Failure/dispute | Failed token execution retains modeled company cost; unknown signed attempts stay held and use identity-preserving lookup | Native receipt/user-operation evidence, actual fee attribution, dropped/replaced operations, deposit debits and dispute procedure |
| EOA and relay | Explicitly rejected; no universal gasless claim | Any future delegated EOA or relay model needs its own reviewed scope and certification |

The Base company key is separate from the Solana fee key, provider key and customer protocol key. All fixture keys remain controlled by the development host, and provider/company keys share a process. Separating files and mount permissions is useful local evidence, not independent custody or proof that an external signer enforces Azums limits. Native signing, broadcasting, account deployment and paymaster funding stay disabled.

Requirement 68 is open for actual sponsored smart-account execution; this milestone proves a local approval/accounting boundary only. Requirement 69 has an executable explicit EOA/relay rejection path. Requirement 70 is locally checked for protocol abuse, quote/rejection fixtures, retained liabilities and exact modeled company cost; real contract fraud, reentrancy, fee spikes and independent cost acceptance remain open.
