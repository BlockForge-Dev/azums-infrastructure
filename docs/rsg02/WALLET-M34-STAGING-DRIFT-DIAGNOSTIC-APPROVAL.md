# Read-only M34 staging database comparison

The batched rollout completed and verified the encrypted backup and then reached installation. It held when the database comparison differed from the captured backup state. Recovery verified the original staging services and closed wallet admission. The held receipt does not identify the changed relation or the initial failed check. [Rollout history](WALLET-M34-STAGING-ROLLOUT-RESULT.md)

| Bound input | SHA-256 |
| --- | --- |
| Batched rollout packet | `e0e8fa61202be86d3ec2c1df5cf92578690a9eae995ab327be1dfcc8b3dce4ad` |
| Held on-host receipt | `a9f154bc628726675838a3d5aea862949d00fedf3b64650395eb714f9e274d6a` |
| Captured on-host snapshot | `2e4ebd5199c39276b98569f19af8d7e4516d515fb018fcf25140475d27991680` |
| Read-only diagnostic program | `b0c6f4a10b21853c98931554cfdee3e0141a2971addb2aa00d74d3dc3420d22f` |

One pinned Hostinger SSH connection may run for at most three minutes while staging stays online. The diagnostic verifies the exact restored staging baseline and reads the held attempt's marker states and the original failure stage. It takes one current batched read-only snapshot and compares it with the recorded backup snapshot. The receipt contains safe marker facts, aggregate changes by relation type, allowlisted schema labels, and flags for inventory or sequence changes. It identifies what differs at diagnostic time. It cannot reconstruct the exact database state at the failure time. Four local tests passed for the bounded comparison and diagnostic output.

The approved scope uses no write, restart, backup export, deployment, permission change, provider request, wallet creation, spend or production operation. Row values, row hashes, archive contents, keys and raw error messages stay on the host. Expected provider spend is US$0.

The affirmative decision is **Approve the read-only M34 drift diagnostic**.
