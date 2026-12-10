# Resume an expired unsigned wallet registration

The founder explicitly requested reopening the passkey prompt after its prior
window expired, and instructed routine engineering to proceed without repeated
document approvals. This work preserves one unfunded customer-controlled wallet
and grants no signing, funds, export, recovery or reusable provider-create authority.

The 23 November read-only staging check found enrollment
`c0337663-6346-4a2d-8739-2fe73091302d` expired, with no credential, attestation,
provider identity, dispatch, creation guard or customer wallet. Its candidate is
`17ef648e-f797-4556-b96f-25e988862b78`, continuation
`966e19b6-b420-4176-8bb7-eec2c8409635`. The API is schema 69 with no manual scope.

The existing backend intentionally makes challenge/expiry context immutable and
allows only one enrollment per manual attempt. Reopening a browser cannot renew
that registration. Do not edit the old expiry, delete a guard, replay the old
approval or present an ad-hoc WebAuthn credential as an accepted Azums wallet.

Implement in a separate source copy a single case-bound registration restart:

- Append an immutable restart record binding the expired unsigned enrollment,
  prior approval, original guard hashes, same founder/workspace/Turnkey parent,
  fresh closure evidence and exact new candidate/approval.
- Under the tenant lock, require no accepted credential, intent, creation guard,
  provider identity, resolution or wallet. Any possible dispatch blocks restart.
- Fresh authenticated provider evidence must pass the existing original-case
  policy. Persist restart plus new continuation atomically; uncertain results
  stay held and never automatically retry.
- Preserve the old enrollment and approvals unchanged. Deny late use of the old
  candidate after restart. Admit at most one new registration restart; retain the
  global single active creation and single accepted wallet-resolution limits.
- Private operator only, separately gated and off by default. Ordinary API gets
  only its short public manual scope, with no provider/operator credential.
- Run migration, concurrency, role, immutable-history, negative-case, regression,
  Linux runtime and backup/restore checks before staged use. Preserve Lovable UI.
- Open the new timed scope only after genuine founder/session/window checks.
  Have the user click Create wallet passkey when ready, so the 60-second native
  prompt does not begin while they are still reading chat.

The public API contracts and financial processing modules remain unchanged.
No provider child creation is part of this implementation or browser reopening;
the final exact intent still requires the founder's native Turnkey confirmation.
