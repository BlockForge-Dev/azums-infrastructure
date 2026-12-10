# Wallet ownership and signing acceptance

Current local follow-up: the owner is unsure whether an old Turnkey creation prompt was approved. The human non-approval proposal is withdrawn for this case. The [new bounded-request/provider-state path](proposals/bounded-original-request-v2/README.md) is implemented locally but inactive and is not an ownership proof. The email path is stopped; no alternative sender or new provider query is approved. Real wallet creation, customer control and signing acceptance remain unexecuted.

22 November follow-up: the approved [original-wallet readback](WALLET-ORIGINAL-READBACK-RESULTS.md) completed six genuine Turnkey reads. Original parent identity/quorum and absence of delegated allow policies were checked; no matching creation activity or customer-credential-bound child was found, and the child inventory was unchanged. This does not satisfy the current continuation gate, customer ownership or signing acceptance. No new scope/device prompt/creation or live database reconciliation occurred.

Source `56d13ddd2f251780…`; checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; artifacts/commands [release manifest](release-manifest.json). Environment: local source and sealed RSG-01 evidence review. Provider: Turnkey, intended Solana Devnet/Base Sepolia. Operation `RSG02-TURNKEY-REVIEW`; no new provider activity, sub-organization or financial transaction ID. Measured result: no current real ownership/signing proof; both verdicts NOT TESTED. Provider credits/spend and funds: zero.

The existing application has enrollment, durable single-attempt creation, customer authorization, original-dispatch reconciliation and tenant boundaries. Previous expired candidates remain closed. Local transport tests prove software behavior under supplied responses; they do not prove real device possession or actual provider permissions. Separate customer-local credentials present on the workstation are operator-test material and must not enter the service image or secret mounts.

Keeping a credential outside the application is insufficient to prove customer-only signing. Before acceptance, audit every Azums-held service/operator credential against the actual customer organization. If an Azums-held test credential is registered with signing/root authority there, acceptance fails until that authority is verifiably revoked with the required customer approval. Deleting a local key file alone is not revocation. The local `customer_local` settings have no organization binding; neither their registration nor authority has been verified. Do not reuse that key as the customer's ownership proof.

Turnkey documents that sub-organizations can model either customer-controlled or custodial arrangements. Root/quorum and credentials determine the result; creation alone does not prove non-custodial control. A parent has read visibility; sub-organization creation is an API activity. [Turnkey sub-organizations](https://docs.turnkey.com/features/sub-organizations).

## Required execution packet before creation

- Explicit Azums workspace, parent organization, candidate UUID, customer credential hash, exact frozen creation body and request digest.
- Customer-only root/quorum; enumerate Azums permissions and prove absence of signing, export, recovery or arbitrary management grants.
- One durable atomic claim with concurrency fencing; at most one provider dispatch. A lost response becomes uncertain and reconciles its original activity, without a new dispatch.
- At most 15 minutes, exact UTC expiry set immediately before activation; require founder/device approval. If provider single-use creation is unavailable, no reusable application-accessible creation policy/credential.
- Immediate revocation on result, failure or timeout, verified independently. If approval/revocation cannot complete, stop and escalate; never claim automatic revocation merely because code intends it.
- Compare provider child inventory before/after and retain activity ID, child ID, audit logs and revocation evidence. Keep workspace unfunded.

## Acceptance checklist

1. Prove customer possession and root/quorum on the genuine provider organization; bind each chain address and tenant.
2. Deny Azums-only signing of a fixed exact payload before any positive test. No mainnet operation.
3. Separately approve testnet transaction payload, asset units, gas/rent ceiling, source/destination and customer device authority.
4. Execute one genuine permitted test on each supported network; retain authorization, provider activity and chain result.
5. Test revoked credential, changed tenant/payload, duplicate enrollment and uncertain response without duplicate effects.
6. Reconcile finality, database state and customer-visible evidence; record permission closure.

Failed scenarios/limits: device-controlled steps, current policies, original uncertain attempts and provider child inventory have not been reverified. Local passkeys are not real ownership evidence. Prerequisites: fresh reviewed operation packet, device availability and approved provider budget. There is no authority in this report to create, sign, export, fund or recover a wallet.
