# Automatic treasury proposals

The existing Rust observer can prepare bounded **unsigned** sweep proposals from genuine, persisted wallet observations. Every asset transfer still passes through the existing native financial admission, customer signature, dispatch and reconciliation states. The proposal worker never signs, broadcasts or calls an external provider.

## Customer flow

1. Prove customer control of the source and destination wallets. Register the destination in Treasury.
2. Review a policy's source, destination, USDC balance threshold, retained amount, maximum sweep, network fee ceiling, interval and expiry. Saving an enabled policy requires the existing verified MFA session and payout approval permission. Both wallets must be controlled by this workspace and on the same supported testnet.
3. The observer considers an eligible policy at its configured interval. It requires a bound wallet observation no older than two minutes, exact official USDC identity and six decimals, an active policy approver, and no pending proposal or unsettled original transfer for that source. It computes `min(balance - retain, maximum)` using exact raw units only when the threshold is met.
4. A proposal expires within five minutes or at the policy's earlier expiry. Its policy, observation, amount, destination, fee ceiling, original intent and review digest are immutable. Concurrent workers produce one proposal; an uncertain original transfer blocks another.
5. The customer reviews and prepares the proposal. The backend checks fresh wallet control, token accounts, balances, retained amount, current policy revision and the canonical financial policy. Admission and the link to the original unsigned transfer commit in one tenant-locked transaction. Repeated preparation returns that transfer.
6. The customer reviews and signs the exact original transfer in Payouts using their own wallet credential. Automatic signing is disabled. A proposal, policy approval, company receipt signature or platform credential cannot substitute for the customer signature.

Pausing creates a new immutable policy revision and closes future proposal admission under older revisions. Already prepared transfers retain their canonical signing and financial-policy controls; pausing proposal generation does not cancel a signed or uncertain transfer. A disabled policy can be saved without contacting a wallet provider.

## API and persistence

- `GET /v1/organizations/{org}/native/treasury/policies`: current policy revisions and bounded proposal history; payout read scope.
- `POST .../treasury/policies`: exact reviewed revision and original Idempotency-Key; human MFA plus payout write/approve scope. Original replay never creates another revision.
- `POST .../treasury/proposals/{id}/prepare`: exact expected review digest; human MFA and payout write/approve. The proposal ID determines its permanent original transfer identity.

Migration 0050 adds policies, proposals and scheduling in the existing database. Policy/evidence rows are immutable. Prepared proposals cannot reopen, source observations and destinations cannot cross tenants, and no transfer is created without its proposal being linked atomically. New admission also rechecks the human's current membership, verified email, MFA enrollment and product permissions after provider reads.

The Lovable Treasury screen exposes the same controls using existing components and actual Rust contracts. No mock balances, automated customer signatures, reusable Turnkey permission or provider workspace creation is added.

## Acceptance

- [ ] Exact threshold/retain/cap behavior, including values above JavaScript safe integers.
- [ ] Concurrent policy creation and proposal generation admit one original.
- [ ] Existing signed or uncertain transfers prevent new proposals.
- [ ] Concurrent customer preparation creates one linked unsigned transfer, with zero signing/dispatch attempts.
- [ ] Self-sweeps, foreign tenant IDs, changed revisions, expired proposals and missing approval authority are rejected.
- [ ] Policies and original proposals cannot be edited, deleted or reopened.
- [ ] Actual Rust response validates against OpenAPI and TypeScript.
- [ ] Recovered database retains proposal, financial and signature boundaries.

Genuine customer-controlled sweep execution, funded provider evidence and production approval remain separate acceptance gates. Automation here prepares transfers for customer approval; it grants Azums no unilateral asset authority.
