# Read-only M34 dashboard pilot baseline

The M34 staging deployment is verified. This step checks that its exact API and both Lovable services are still running with wallet admission closed. It verifies the private Compose donor digests, the schema 79 journal and restricted provisioner grants, the paused workers, the QA workspace eligibility and the previous terminal lease. It reports whether an unexpired MFA-verified QA session exists in PostgreSQL. A separate browser check is needed to establish that the QA browser holds that session. [Verified rollout](WALLET-M34-STAGING-ROLLOUT-RESULT.md#m34-staging-rollout-passed)

| Bound input | SHA-256 |
| --- | --- |
| M34 rollout result | `b9343fd60b3415b10f0db59f9890c39eeb72cce97b1a0cc82cadcf52a7abebd3` |
| Host preflight | `6dab122baa174392f37512155a6045629ad150977dcbbf2c9a03c44e2e6ef058` |
| Local runner | `4f332fbcb91d23b30c52dbcacdced35810c3148da4c634861b48e89dab5f9d0b` |

One pinned Hostinger SSH session is permitted for up to 90 seconds, with at most two read-only PostgreSQL queries and no automatic retry. The program returns only digests, schema metadata and booleans. It leaves the existing lease pointer, database, services, and provider accounts in place. This step authorizes no provider usage, credential issuance, admission change or wallet creation. Expected additional spend is US$0.

Approval response `Approve the M34 dashboard pilot baseline check`.
