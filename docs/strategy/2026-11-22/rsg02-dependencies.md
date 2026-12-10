# RSG-02 protection and integration dependencies

## Verified local state at strategy start

The local foundation binding is `READY_FOR_FOUNDER_REVIEW_NOT_AUTHORIZED`. `staging_execution_approval` and `provider_use_approval` are null; wallet creation is unauthorized. Request hash is `52dd1d5797d73236c859ccb1611c15d4b4b4c792cc4c65b4862307941104984d`.

The source fingerprint is `3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a`; image manifest is `sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b`. Its sealed packet index `ef61cfc86456335163446d1964e379abbee1936b50fd7fc783b0ac998dc999c5` verifies all 87 artifacts. The separate evidence-policy decision is approved, not a deployment/creation approval.

The last recorded remote recheck, 22 November at 12:10:57 Lagos time, observed schema 45, the old administrator login and the original wallet case closed/unknown with one reservation. Seven staging services were running at that observation. This strategy assignment performs no SSH, so it does not claim to freshly verify remote state or that those services are now paused. A proposed rollout's paused-worker end state is not an execution receipt.

## Isolation

Strategy source is copied to `.local/strategy/2026-11-22-correctness`. All application edits occur there. The root 874-input manifest, pending approval documents, RSG-02 checkpoint/image/archive and existing evidence remain unchanged. Existing installed dependencies are reused offline; no package installation or provider purchase occurs. New audit/report files live outside the accepted application-source selector.

The local actual-Rust SDK check, if passed, uses the existing immutable image in disposable local containers with synthetic identities and an internal-only network. This is not Hostinger use or a provider query. A trusted-hop test gateway transports HTTP; it does not implement any financial operation or bypass Rust authorization. No signing/provider credentials or real customer data are mounted.

## Integration rules

1. Finish local SDK/UI gates and freeze a hash-bound patch. Do not overwrite the approved RSG-02 checkpoint or silently change the existing rollout request.
2. Review the strategy changes independently. They currently require no migration, backend endpoint, wire-contract or authentication change. Any later obligation/aggregate/delegation work needs a new design and affected gates.
3. If the foundation rollout proceeds independently, retain its exact result and candidate. Resolve overlap explicitly before combining source. Never substitute this strategy candidate under the earlier image digest or evidence claim.
4. Rebuild affected SDK/download and frontend/application artifacts on the final combined source, check contracts and rerun affected regressions. Historical financial/capacity evidence stays bound to its original source.
5. Obtain the corresponding staging execution approval before deploying the combined candidate. Provider reads, wallet creation, device prompts, funded testnet budgets and worker restarts retain their own approval boundaries.

No production/staging deployment, SSH, database mutation, provider operation, worker restart, Turnkey creation, email or real-money operation is authorized or performed by this assignment. The original real wallet remains held. The missing separately named strategy document is an input gap, not permission to restart Azums or override RSG-02.
