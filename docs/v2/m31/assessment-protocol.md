# Independent assessment handoff

This protocol is preparation only. No reviewer is appointed, no external message has been sent, and no report or risk acceptance is signed.

1. Obtain the packet SHA-256 and source/image identifiers through a trusted channel separate from the download. Run the standalone verifier, then inspect source and reproduce the local six-class attacks. Validate reviewer identity, independence and signing authority outside this repository's self-asserted metadata.
2. Agree the exact proposed live paths. For each chain/asset/provider/version, identify signer policy, RPCs, receiving model, gas/fee key custody, smart-account/paymaster code/version, treasury delegation and jurisdiction. Review both CCTP directions separately; USDT has no CCTP route. A development envelope is not a native transaction certification.
3. Provision isolated assessor-controlled tenants, funded test accounts with explicit spending bounds and distinct customer/provider/company authorities. Real provider credentials remain in approved secret storage. Confirm engagement scope before any live or third-party testing; the checked-in runner is loopback fixtures only.
4. Test attacker sweep, wrong token, gas drain, signer bypass, double payout and invoice overcharge end to end against final canonical state. Include key/membership revocation after enqueue, races, timeouts after possible external effects, old signatures, stale policy/account revisions, finality conflicts, unknown outcomes, callback forgery, ledger imbalance and invoice/credit replay. Capture exact economic outcomes and exclusions.
5. Report every finding with an immutable ID, affected source/image/lane, severity rationale, reproduction and impact, owner and disposition. Link remediation commits, repeated regression artifacts and independent retest. Do not mark a critical finding accepted. For each high finding record treatment, residual risk, named authorized acceptor, scope, expiry and attributable signature.
6. Sign a report containing source and image digests, exact tested/excluded combinations, dates, methodology, findings, remediation commits, retest outcomes and remaining limitations. Bind the report attachment's exact digest. Verify the signature and assessor identity through trusted evidence external to this packet before recording independent acceptance.

Required report fields:

| Field | Required meaning |
| --- | --- |
| Assessor identity and signing key | Externally verified organization/person, independence, key fingerprint, signature and verification record |
| Reviewed target | Packet digest, source commit, runtime image, deployed environment/configuration and providers with versions |
| Scope matrix | Chain identity, official asset identifier/version, signer, receiving, gas/paymaster, treasury and CCTP direction; tested/untested/conditional |
| Findings | Stable IDs, severity, evidence, impact, remediation commit, retest artifact and assessor disposition |
| Risk acceptance | No unresolved critical on proposed live path; treated high findings explicitly signed by authorized risk owner |
| Attack results | All six required classes, request/source/effect identities, final-state evidence and native limitations |
| Signed conclusion | Exact attachment bytes, signing time, key identity and limitations; no broad claim beyond tested scope |

The preparation verifier deliberately has no flag that accepts a report, approves risk or enables live routes. External signed evidence must be validated in a separately authorized acceptance step. The hard stop remains until all applicable owners approve the exact proposed live combination; the planned launch date does not override this gate.
