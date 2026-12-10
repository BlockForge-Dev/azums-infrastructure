# M34 pilot with a verified Turnkey form handoff

The prior attempt closed before the create grant started. The native deny action had no exact policy row in Turnkey’s refreshed inventory. The independent readback matched the original policy inventory and closed staging. [Prior terminal evidence](WALLET-M34-STAGING-ROLLOUT-RESULT.md#staged-deny-pilot-closed-before-starting-the-grant)

This pilot uses the same staged deny and activation controls. The browser helper re-reads the exact form and leaves it ready for the founder to click Turnkey’s own Submit once and complete the native confirmation. The controller checks the exact policy row before proceeding. The 12-minute create-only grant begins only after verification of the deny-only policy. Its form uses the same handoff. An uncertain submission is reconciled before any new attempt.

The new approval binds the same scope as the sealed phase protocol. Activation retains the original review identifier so the deny evidence and activation request agree. Both local integration tests passed, including rejection of a mismatched review identifier before SSH.

This permits one pilot with up to two unfunded wallets through the normal staging QA dashboard, four pinned SSH sessions within 30 minutes, one 12-minute create grant, up to 90 read-only Turnkey queries, up to 18 Alchemy reads and 400 compute units, and up to $0.01 incremental provider spend. It covers one exact replay, two holder proofs, four persisted testnet balance observations, native policy removal and independent closure verification. The approved scope excludes signing, transfers, real funds, mainnet, production changes, Git publication and additional credentials. [Staged limits and controls](WALLET-M34-STAGED-DENY-PILOT-APPROVAL.md)

| Bound input | SHA-256 |
| --- | --- |
| Staged pilot review | `95f2798eccf55897bc236dbfd5714fbc9454b99e5db328093458f9afb88b76d1` |
| Closed prior attempt | `4bd94cdd09baa4f812557413e6aa7d3d5944bee0541bafd9827e8ed17d77d48b` |
| Operator runner | `14f0b48009ccb842b8288f3ebbb85ece53faaadd7f5a775c5af92c9517573d30` |
| Verified native form helper | `17c4376a7c1d5d626e07627aaa8734f79d8b73d3c4c19e49b86c0e4d56523a2e` |

Approval response `Approve the revised M34 two-wallet dashboard pilot`.
