# Customer browser wallet local closure - 24 November 2026

**PASS for the executed local browser-key wallet software scope. Genuine customer/provider and hosted acceptance remain pending.**

New staging wallets can use customer-held browser keys instead of a wallet passkey after the pending staging rollout; this implementation is verified locally. The implementation covers public-key registration, bounded creation/reconciliation, exclusive-root inspection, ownership, genuine-address display/QR, exact balances, encrypted local backup/recovery and mode-aware payout/CCTP signing. Existing account authentication, MFA, permissions, limits and financial state machines remain enforced.

| Executed gate | Result |
| --- | --- |
| Real PostgreSQL migration/storage invariants | 38 checks passed |
| Actual Chrome IndexedDB persistence and encrypted recovery | 13 checks passed |
| Restricted-role Rust workflow + OpenAPI validation | 13 checks passed |
| Provider library unit tests | 137 passed; 1 separate test ignored |
| Identity unit tests | 116 passed; 4 default ignored (the wallet database driver was executed separately) |
| Complete frontend regression suite | 175 passed; 16 optional scenarios skipped |
| Actual Rust responses through frontend decoders | 3 passed; no skips in that file |
| TypeScript, frontend lint/build, Rust formatting, contracts | Passed; lint has 19 existing hot-reload-only warnings |
| Normal API/worker feature boundary and compilation | Passed; isolated simulator excluded |

The financial demonstration created exactly one simulated provider workspace despite a lost creation reply and concurrent retry. Both network accounts and customer ownership proofs were verified. Two exact customer-signed USDC test transfers finalized, including recovery of one lost signing reply. Provider totals were conserved; exactly two signatures, two submission calls, two ledger effects and zero duplicate submissions occurred. Platform signing was denied. These were simulated providers with real Rust handlers, cryptography and PostgreSQL; no actual blockchain funds moved. A redundant finalized dispatch may return its original state or a safe rejection.

All failed preparation/test runs were retained. Repairs addressed compiler environment, test future allocation, missing simulator derivation metadata and a test assertion that incorrectly required HTTP success for a safely rejected duplicate. Financial safety checks were retained.

The packet binds 508 source files and contains exact result records and public synthetic wire evidence. It excludes credentials, browser profiles, private keys, backup files and raw private database storage. See `source-hashes.json`, `validation-summary.json` and `index.json`.

## Remaining acceptance

- Roll out the reviewed schema 75/API/frontend and separated grants to staging; this closure performs no rollout.
- Configure a permitted bounded provider creation method without violating the existing prohibition on reusable one-off creation authority in the application.
- Create one genuine customer browser-key workspace and verify its actual exclusive root/accounts and ownership. Preserve and reconcile historical uncertain cases.
- Execute funded testnet receipt/transfer acceptance with real providers. Keep mainnet and real-money execution disabled.
- Complete security review of same-origin browser signing, backup custody and recovery. A nonextractable key is not an independent-device presence proof.

The previously created provider smoke wallet remains a separate operator-controlled test and is not relabeled as customer ownership. This packet does not close RSG-02 globally or certify production capacity, availability, external screening, billing or the other platform services.

Implementation and repeatable commands: [CUSTOMER-BROWSER-WALLET-FLOW.md](CUSTOMER-BROWSER-WALLET-FLOW.md).

Packet: `evidence/providers/2026-11-24/customer-browser-wallet-local-20261124T113757Z`

Index SHA-256: `a7be8616426841a9eb5c85a109e762f5098a7f43607a10fd46c67f04fc026664`
