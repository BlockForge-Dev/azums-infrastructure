# Two-wallet staging pilot with corrected key expiry check

The last repair opened staging admission, committed two allowances, and issued the QA key with its approved permissions. The Windows clock comparison rejected the key before submitting the frozen batch. The staging readback confirmed the key was revoked, the temporary policies were removed, and there were zero wallet dispatches. The corrected tool checks the key against authenticated staging time and retains the 15-minute lifetime. [Staging and local evidence](WALLET-SCALE-HOSTED-CLOSURE.md)

## Proposed run

1. Prepare the QA session, both original holder keys, and the existing Turnkey dashboard before opening the timed grant. The first pinned SSH check verifies the last scope's expired allowance rows, revoked key, zero jobs and zero dispatches. It archives only the terminal lease pointer and reuses the installed admission repair after checking its digest. It then reads the original Turnkey baseline with four read-only calls.
2. Use the existing non-root Turnkey writer with a native approval for the deny policy and one bounded create-only grant of at most 12 minutes. Independently verify the two policy IDs and rules. The staging watchdog and exact two-slot allowances remain required before admission opens.
3. Issue one scoped QA key. Register the same frozen business and customer holders and revoke the key before one bounded worker tick. Keep the original idempotency key. A possible provider effect requires readback and closes further creation attempts. The two wallets are unfunded and use Solana Devnet and Base Sepolia.
4. Confirm both customer-control proofs and four persisted balance observations. Remove both temporary policies, restore closed admission, and confirm closure with independent provider and staging evidence.

## Limits

The run allows four pinned SSH sessions within 30 minutes, 90 read-only Turnkey queries, up to two creations, 18 Alchemy reads and 400 compute units, and US$0.01 combined incremental provider spend. The actual provider headroom must still pass preflight. The grant expires automatically. The staging watchdog restores the closed API and temporary role state on timeout or failure. Production, transaction signing, wallet funding, transfers and Git publication remain outside this pilot.

| Local control | SHA-256 |
| --- | --- |
| Authorized runner | `4973b281f4251123e11bc9ff598829ca8ca6fef07500640aaab254d6fc123c7d` |
| Closed-staging preflight builder | `710e4d25efcbd3311aa54fb26745d8c7603da07ee8a9011ff51d3717ff06786c` |
| Repaired terminal lease archival | `97cc0a0ef4d04328733de2ef54d86064606ca267fb4aff4322a82f1867ef3cc6` |
| Original batch history check | `f2f28a14cea51a48e62c9f77d15eec4253646c64cb8353acd2acab4ac2fe9885` |
| QA key expiry and revocation | `7229e489d33d95b829239361808fc0f6b505fbc40b528ac83b37c9c2dc70ef3e` |
| Original admission and holder registration | `b8367cfaafd7fe22426ac47ae63b060d3a70b0974d4ab018a32826500a3b18c7` |
