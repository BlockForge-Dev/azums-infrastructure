# RFC: agent-initiated proposals with customer-controlled financial authority

Status: **future design only; not implemented, authorized or enabled**. This RFC is not a financial approval. Prerequisites are core financial correctness, RSG-02 real-provider acceptance, explicit founder/security review and any required provider/legal approval. No autonomous live-money execution is part of this work.

## Goal and non-goals

An identified agent may propose a supported operation to the existing Azums workflow. Customer authority, backend admission, signer policy, budgets, custody and recovery remain where they already exist. No second execution engine, agent wallet custodian, parallel ledger or new authentication provider is proposed. Native API-key writes remain human-MFA protected until a separately approved delegation design exists.

## Actors and authorization

- **Agent identity:** a tenant/environment-bound, revocable service identity with a stable agent ID, owner, version and narrow proposal scope. It is not a customer root, staff identity, arbitrary API-key bearer or signature authority.
- **Customer authority:** the existing authorized customer identity/device and supported signer policy. The agent cannot manufacture this approval or read/export the customer's signing keys.
- **Azums:** validate typed intent and current policy, persist original identity, apply existing tenant/financial/gas/commercial/compliance controls, reserve dispatch, reconcile evidence and expose an honest outcome.
- **Signer/provider:** enforce the exact approved intent and customer control independently of conversational text where supported. If a provider cannot constrain one-time authority, retain per-intent customer signing; do not leave a reusable platform signing credential as a workaround.

## Proposed delegation envelope

Bind tenant, environment, agent identity, customer authorizer, existing root operation ID, exact network/token identifier/decimals, sending account, recipient, canonical raw amount, maximum gas/fee exposure, expiry, policy revision, original idempotency identity, request/intent digest, approval purpose and one-use nonce. Bind the supported provider/account and any sponsorship budget. A USD catalog label is not permission to convert or spend another currency.

The schema must be versioned, reject unknown fields and have one reviewed canonical signing representation. Reuse existing exact-amount and intent primitives. A signed approval for a proposal, wallet creation, transfer signature or recovery action is specific to that purpose; none authorizes the others.

Spending limits apply to amount, fees, velocity, aggregate tenant budget and the set of permitted assets/networks/recipients. Multiple agents, replicas or human requests share the same canonical admission transaction and finite budget reservation; a per-agent counter alone is insufficient.

## State transitions through the existing workflow

1. Record an untrusted proposal under its existing durable operation identity. No economic effect occurs.
2. Validate identity/scope and present the frozen exact intent, customer cost/budget and evidence limitations for review.
3. Obtain the existing customer/device approval or a separately accepted bounded delegation. Text saying “approved,” an LLM completion, tool result or webhook message cannot advance authorization.
4. Under the original durable transaction, recheck policy/revocation/expiry/tenant/recipient/amount/budget/restrictions/commercial access and atomically consume the one-use approval with the existing dispatch reservation. Concurrent consumers must produce at most one reservation.
5. Obtain the supported customer-authorized signature and dispatch through the existing provider path/fence. Do not let the agent substitute a transaction after approval.
6. Retain final or explicitly uncertain results. A timeout/unknown signature or dispatch consumes authority pending reconciliation; it does not restore a token or permit fallback through another signer/provider.

These are design constraints on current state machines, not a new implemented agent state machine. Any future schema/API changes need explicit version/compatibility review and affected financial tests.

## Revocation, expiry and recovery

Revocation denies new consumption atomically and is checked at backend and signer boundaries. Changing policy requires a new reviewed revision. Expiry prevents new dispatch; it cannot retroactively cancel an accepted chain transaction or prove an earlier effect absent. Existing monitoring, evidence export and recovery retain their independent permissions and recovery-priority capacity.

After a crash, recover from the original persisted reservation, signature/provider activity and chain evidence. Never reuse a spent approval, silently increase fees, choose another recipient, refresh a nonce or create a replacement payment to make an agent task appear complete. Lost customer access uses the separately authorized customer recovery process; an agent is not a recovery authority.

## Prompt-injection and tool resistance

Prompts, merchant descriptions, retrieved pages, model outputs, documents and webhook bodies are untrusted data. They cannot change grants, policy, environment, provider endpoints, signing purpose, approvals, budgets or the frozen intent. Parse proposals into a strict non-executable schema; render untrusted strings as text. No prompt string becomes shell code, a policy expression or a signing instruction.

Keep proposal generation separate from approval verification and execution. Do not expose a reusable approval tool to the agent. Server-owned routing/allowlists and authenticated actor context determine the destination and tenant. An adversarial document claiming to be the founder still cannot satisfy a cryptographic/customer approval.

## Required future tests and acceptance

- Positive exact-intent proposal and permitted customer approval using test assets only.
- Forged/missing/wrong-purpose, wrong tenant/environment/agent, altered asset/decimals/recipient/amount/fee, expired/revoked or stale-policy approvals fail before signing/dispatch.
- Concurrent nonce consumption and shared-budget races admit at most one authorized effect; all replicas share the same durable guard.
- Crash before/after reservation, uncertain signing, provider timeout and webhook replay preserve original identity and produce no duplicate economic effect.
- Prompt/tool/document injection cannot modify authority, endpoints or canonical intent. An agent-generated approval string remains non-authoritative.
- Backend/signing-provider parity and customer ownership demonstrated with genuine providers before any live-money approval.
- Trusted receipt issuer, independent verifier and distinct chain/ledger/business truth assertions remain intact.

Open decisions requiring founder/security/provider review: available provider-level constraints; legal/customer consent for delegation; key rotation and revocation propagation; approval UX; additional policy schema; abuse/cost controls and external assurance. No date or promise of production availability is assigned.
