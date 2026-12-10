# Wallet first: customer flow and acceptance

The founder has prioritized this workflow before billing and the other financial
products. Use the existing Lovable TypeScript interface and Rust identity,
wallet, provider and PostgreSQL modules throughout.

Latest reliability work: [durable wallet observation and balance freshness](wallet-observer-reliability.md)
is deployed to staging from `021a7f5a289a52390fbd4f4bdf48c6910148de8d` with
41 migrations. Failed provider reads no longer stop polling other due accounts;
expired workers cannot append balance evidence. Customer and admin views expose
actual observation status. The first genuine customer/device creation remains
pending; this update did not arm its one-off allowance.

On 20 November the real customer passkey handoff succeeded, but a typed-versus-
object JSON digest mismatch stopped preparation before any Turnkey dispatch. The
expired original registration is retained and its scope is closed. The correction
preserves the one-workspace limit. The founder approved the separate replacement
and saved its fresh customer passkey. Its public intent passed inspection, but
Chrome's incomplete helper readback stopped execution before any provider request.
The replacement scope is now closed, with one consumed reservation and zero new
provider workspaces. See the [current closed-case checkpoint](staging-wallet-activation.md).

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
   added. The approved replacement helper has not run. This manual proof is not
   the permanent production enrollment design.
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
| Provider/device helper safeguards | Seven isolated tests passed; the approved replacement helper was not executed because complete source readback failed |
| Genuine customer passkey | Two actual customer public registrations accepted; no private key read or virtual authenticator used |
| New provider wallet | Not completed; replacement guard closed, one reservation consumed, zero creation activities and zero connected native accounts |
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

## Hosted creator-resume acceptance, 19 November 2026

Staging now runs `0ec3492835cb030abba9cb33857433d1ce36f127`. The first resume
deployment exposed a missing Axum GET registration and returned 405. That was
corrected, an HTTP-level GET/POST/DELETE regression test was added, and the
corrected deployment passed the actual authenticated creator lookup with the
task-owned QA account. Other tenants and staff routes rejected that customer
session. No API interception or virtual authenticator was used. Exact deployed
frontend assets and OpenAPI also match the source.

Validation recorded 132 passing Rust tests, 81 frontend tests, warnings-denied
Clippy, TypeScript, generated contracts and both isolated database suites.
See [acceptance evidence](../evidence/wallet-resume/2026-11-19/).

The actual staging backup was restored into a temporary, networkless PostgreSQL
container. Financial/staff fingerprints and all 40 migration checksums matched;
the temporary container was removed. An initial restore failed; the checker now
waits for the permanent TCP listener, avoiding the initialization server, and
the corrected checker passed. An interrupted SSH verification was reconciled
before repeating this isolated drill. This proves the bounded database-data
restore, not role/ACL restoration, offsite backup, full service recovery or
customer wallet-key recovery.

A separately controlled, visibly headed Chrome window was opened for the real
founder login because the original desktop controls did not match the visible
window. No founder session was copied, browser sandbox disabled, or device
authenticator replaced. The founder has not yet completed sign-in in that new
window at this checkpoint. No short enrollment window, provider creation,
reusable permission, signing or money movement has been activated. The pending
customer/device proof remains an acceptance requirement.

GitHub's current source jobs did not start because of the account billing or
spending limit, as recorded in `hosted-ci.json`; local and hosted application
checks remain separate evidence.
