# Wallet first: customer flow and acceptance

The founder has prioritized this workflow before billing and the other financial
products. Use the existing Lovable TypeScript interface and Rust identity,
wallet, provider and PostgreSQL modules throughout.

1. **Account access.** The customer registers, verifies their email, sets up MFA
   and signs in. The active organization and `wallets:write` permission determine
   who can begin setup. An admin session does not replace the customer session.
2. **Wallet reference.** The customer opens Wallets and gives the wallet a stable
   reference. Rust persists the original tenant-bound enrollment before any
   provider operation. A lost response resumes the same reference and idempotency
   key, including after a reload or after the admission window closes. A new
   creator-only pending-setup lookup also recovers the original record after the
   original tab is closed or browser storage is cleared. It requires the original
   human creator, MFA and current workspace permissions. Other team members and
   API keys cannot use it to resume setup.
3. **Customer passkey.** The customer creates the passkey in their own browser or
   device. Only its public registration attestation reaches Rust. The private key
   remains with the customer's authenticator. If an upload acknowledgement is
   lost, the browser can resubmit that original public attestation; it does not
   create a second passkey. This temporary public data is removed after Rust
   acknowledges it or a subsequent read confirms the enrollment advanced.
4. **Provider provisioning.** For the one approved unfunded proof, the exact owner,
   parent, customer attestation and two account derivations are frozen. The
   guarded, manually device-approved provider operation has at most fifteen
   minutes and one durable attempt. No application creation or signing grant is
   added. The proposed operator helper still needs founder approval; it has not
   run. This manual proof is not the permanent production enrollment design.
5. **Independent confirmation.** Rust reads the original Turnkey activity, full
   intent, device vote, child workspace, customer-only root, wallet and before/after
   workspace sets. Only accepted evidence can connect the wallet. An unresolved
   or contradictory result remains pending or under review, never “successful.”
6. **Addresses and balances.** One logical wallet has two separate account
   records: Solana Devnet and Base Sepolia. Turnkey supplies the verified wallet
   addresses; Alchemy supplies observations of their balances, using exact raw units and token decimals. Missing evidence
   displays unavailable, not zero. An observed balance is not ledger credit or a
   claim of spendability. USDT remains unavailable without an accepted token
   integration; no mint or sample address is substituted.
7. **Customer and admin views.** Wallet records refresh in the customer interface.
   Authorized staff see genuine enrollment states, wallet records and worker
   health. Empty accounts are shown as empty. The balance observer, payment worker,
   mail worker and independent approval watchdog expose measured liveness.

## Recovery and authorization boundaries

Account MFA recovery codes recover account access. They do not replace a wallet
passkey or give Azums wallet-signing authority. Wallet passkey loss requires a
separately designed and approved customer-controlled recovery flow. The customer
should save their passkey in an authenticator or manager they can recover.

Wallet provisioning itself does not authorize funding, signing, payouts, treasury,
cross-chain transfers or live execution. Those workflows follow only after the
wallet proof and their own explicitly bounded authorization checks. A permanent
customer onboarding service requires a separately reviewed provisioning model;
the temporary one-off cannot be silently promoted into a reusable application grant.

## Acceptance state

| Check | Evidence |
| --- | --- |
| Founder account sign-in | Verified through the actual Chrome customer workspace, MFA verified |
| Tenant and owner admission, immutable attempt, concurrency and expiry | Isolated PostgreSQL tests passed |
| Lost setup response after reload | Frontend regression passed; original reference and key preserved |
| Lost public-attestation acknowledgement | Frontend regression passed; one passkey prompt, exact replay |
| Provider/device helper safeguards | Six isolated tests passed; helper not executed or approved |
| Genuine one-off customer passkey and new provider wallet | Pending; zero enrollments, new attempts and connected accounts at the hosted checkpoint |
| Actual balance observation for the new wallet | Pending creation and ownership confirmation |
| Worker and watchdog liveness | Hosted checks passed; no customer wallet or zero balance fabricated |

Run the genuine customer/device steps only when the complete frozen intent and
absolute expiry can be reviewed. Do not start the short-lived enrollment window
while the creation method or device approval remains undecided.

## Deployed wallet recovery checkpoint

The wallet recovery UI is deployed from `a2706da0fd385cd8b6761aeebde7d6163ec926d2`
on staging. TypeScript and all 80 frontend tests passed. Exact public asset bytes,
OpenAPI, anonymous authentication gates, the three worker heartbeats and the
independent watchdog passed hosted checks. Existing financial values, staff grants,
production containers and all 40 migration checksums were preserved. See
[hosted evidence](../evidence/full-workflow/2026-11-19/wallet-first-hosted.json).

GitHub's jobs did not execute because of the account's billing/spending limit;
[the recorded annotation](../evidence/full-workflow/2026-11-19/hosted-ci.json)
is not a hosted CI pass. The founder Chrome login was verified before deployment;
the updated interactive device flow has not been completed. No new enrollment,
provider creation or connected wallet is claimed.

## Creator-only setup discovery

`GET /v1/organizations/{org}/wallet-enrollments` returns at most twenty pending
setups created by the current MFA-authenticated human. It does not return public
attestations, credential challenges, private keys or provider credentials. The
customer can select an original setup and use its existing detail/reconcile flow.
The UI completes this lookup before offering a new enrollment. A valid API key
cannot borrow a different human cookie to resume a setup. No provisioning grant,
new creation attempt, migration or signing capability is introduced.

The interactive device proof remains pending. Windows accessibility controls and
the visibly rendered window disagreed during the operator-console readiness
check, so keyboard input was stopped before opening an enrollment window or
submitting any provider operation. Browser security and authenticator controls
were not disabled or replaced. This software change is not proof of a new wallet.
