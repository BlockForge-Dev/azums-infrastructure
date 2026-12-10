# Native customer compliance review

Migration 0053 adds customer-owned wallet and recipient review holds to the existing financial backend. A hold prevents new transfer admission, customer signing submission and network dispatch under the same organization lock as financial admission. It does not interrupt observation, original signing reconciliation, settlement reconciliation, records or export access.

The customer Compliance screen uses existing Lovable components. It reads actual cases and review history, shows an empty state for an empty tenant and distinguishes a manual hold from external financial or sanctions screening. No demo alerts or artificial screening decisions are inserted.

Read access requires organization and outcome read scopes. Creating or releasing a hold requires an active human membership with verified email, MFA, outcome write and payout approval permissions. Reviewer authority is rechecked inside the canonical transaction. Tenant-scoped API credentials cannot borrow a human cookie to act as a reviewer.

A case binds one existing tenant wallet and its exact network, optionally one recipient. Base addresses are normalized; Solana addresses remain case sensitive. An original idempotency key cannot change its request. Concurrent creation retains one case. A release binds the original case and expected revision; it is terminal and records the reviewer, reason and audit event. Neither cases nor review evidence may be changed or deleted. A new concern after release requires a new case.

The configured AnChain Data adapter supplies intelligence for its documented mainnet protocols. It has no accepted financial screening coverage on Solana Devnet or Base Sepolia. Releasing a customer manual hold never changes that coverage, never asserts sanctions clearance and never permits production execution. Native testnet policy acknowledgement is still distinct from compliance clearance.

Accepted network-specific screening, vendor/coverage approval and production compliance procedures remain outstanding. These endpoints deliberately do not accept a client-supplied claim of provider clearance.
