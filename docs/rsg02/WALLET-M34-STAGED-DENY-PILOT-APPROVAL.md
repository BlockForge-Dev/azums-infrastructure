# M34 two-wallet pilot with staged provider confirmation

The previous pilot passed staging preflight and renewed the QA session. It created and removed its temporary deny-only policy. The create window expired before creation access opened. The separate read-only check verified closed staging and the exact restored Turnkey inventory. [Previous pilot and closure](WALLET-M34-STAGING-ROLLOUT-RESULT.md#third-pilot-reached-native-policy-verification)

The revised pilot renews the existing staging QA session and repeats the closed preflight. It uses the founder’s native Turnkey confirmation for the same temporary deny-only rule before setting the 12-minute create-only window. The recorded native confirmation and exact visible deny row must agree with the original request before the create grant can start. A second native confirmation is required for that grant. The activation readback resolves the provider policy IDs from the existing policy inventory response and checks the original roles, exact rules and original inventory using the same four reads. [Original limits and controls](WALLET-M34-TWO-DASHBOARD-WALLETS-APPROVAL.md)

Approval covers one run with at most four pinned SSH sessions within 30 minutes, one 12-minute grant, at most two unfunded customer wallets, up to 90 read-only Turnkey queries, up to 18 Alchemy reads and 400 compute units, and a $0.01 incremental provider ceiling. It covers native policy removal and independent closure verification. The worker may dispatch each original job once. An uncertain outcome is held for reconciliation. The scope excludes signing, deposits, transfers, mainnet, production changes, Git publication and additional credentials.

The dashboard test verifies both control proofs, one replay, and four persisted Solana Devnet and Base Sepolia balance observations. It then removes the temporary policies and verifies closed staging and the original provider policy inventory. The host watchdog and grant expiry bound interruption. The founder’s native confirmation is required for policy removal.

| Bound input | SHA-256 |
| --- | --- |
| Original pilot packet | `535a24953c5cd8654cd0550a4c957921bc77fd462e07ba795b87d6549eb6aa0e` |
| Original review | `0a761c2dd012812d9f50b1648125ed71f884c140fbaadea2986d4ac649fe97b9` |
| Previous closure | `9c83b6ebd30abf3bf50b5a0c4c7debed3d99524a59da18fa7bb2ce7b501d5345` |
| Verifiable staged runner | `584aa956e03fb28a4c3d22409b41a8315e14a2d2d2f4ea13ed953cbfa4fc3159` |
| Grant staging helper | `1b035398c1cca75958a9ac8728fb3df6e722a3af8cde642db996e8a9b3a38be9` |
| Native policy form helper | `d9328aa94e405ccc572929bdab1e53e69c1460f00bd128ac8db96169e4b36862` |
| Activation caller | `c45c589df816726bb14bb02cacb5910d7545cf362ca29dc66b0b66029deff4bc` |
| Activation frame | `d068f0b7273d530970270465377b23a32bea4fec6409300dd8a804e7ab6501af` |

Approval response `Approve the revised M34 two-wallet dashboard pilot`.
