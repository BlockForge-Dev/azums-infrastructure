# M34 read-only closure verification

The third M34 pilot renewed the QA session and passed staging preflight. The founder confirmed the temporary deny-only policy and confirmed its removal. The existing Turnkey UI showed only the original policy afterward. The pilot expired before the create-only grant, staging activation or wallet dispatch. Automatic review rejected use of the expired pilot authority for the pinned closure check. [Pilot evidence](WALLET-M34-STAGING-ROLLOUT-RESULT.md#third-pilot-reached-native-policy-verification)

This separate verification applies only to original scope `036c2bc7-6551-45d3-b2f5-4e5db4abdd7c`. It uses one pinned SSH connection capped at 180 seconds and launched within 15 minutes of approval. It reads the exact original M34 staging images, schema 79, closed wallet admission, provisioner role, worker state and absence of a pilot lease. It then uses four read-only Turnkey queries to compare the current policy inventory with the exact original preflight. Expected additional cost is $0 with a $0.01 ceiling.

The reviewed program records private audit receipts. It makes no service, database or provider settings changes. It permits no new credential, grant, wallet creation, deployment or funds movement. If the lease or baseline has changed, the check stops and retains evidence without retrying. [Original pilot limits](WALLET-M34-TWO-DASHBOARD-WALLETS-APPROVAL.md)

| Bound input | SHA-256 |
| --- | --- |
| Host readback program | `bc9dccd4d7176b8d30b47fe21e86841a0a9a5297ea6641f2e87b3a0abd4f9937` |
| Readback runner | `11cf7921cce2d621fd25878c87a48b3bfe1b985891fbdf9ea98e63c58280a240` |
| Original preflight | `fa20f44adcd6a206d006afd8a20700180a47a5584057321219112757e4b8094e` |
| Native cleanup evidence | `c8b97750c40f281f9f27b5ed658f43ba4ccdf577d056ab0b72f4e61814a668d9` |

Approval response `Approve the M34 read-only closure verification`.
