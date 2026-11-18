# Temporary unfunded customer-control proof

Status: **completed**. One unfunded customer workspace was created, genuine customer-control checks passed, and the temporary rule was deleted after founder device approval. The final Rust read-only check confirms zero parent policies, one retained workspace, unchanged customer root and zero native balances on both testnets. The founder explicitly authorized this temporary test sequence on 18 November 2026. This supersedes the unsubmitted indefinite policy.

Target: **Azums Staging Provisioner** (`e106882a-947b-4eb9-9da9-4cb6a3428642`) in parent `60d45888-5f74-48f4-bfcf-104c6ff09050`.

Policy name: **Azums one-hour unfunded control proof**.

Exactly one hour of eligibility, from **2026-11-18T07:11:55Z** to **2026-11-18T08:11:55Z** (UTC). Expiry is evaluated against Turnkey server time. It does not renew. The policy will also be removed after the proof; expiry does not by itself delete its record.

```json
{
  "effect": "EFFECT_ALLOW",
  "consensus": "approvers.any(user, user.id == 'e106882a-947b-4eb9-9da9-4cb6a3428642')",
  "condition": "activity.type == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'",
  "time": "time.now >= Timestamp('2026-11-18T07:11:55Z') && time.now < Timestamp('2026-11-18T08:11:55Z')"
}
```

There is no provider-side creation counter: the existing private operator records one original creation dispatch and this authorized workflow will create at most one unfunded child. The permission adds only suborganization creation, not signing/export/existing root management. New workspace creation can consume provider capacity. Signing challenges can incur provider signing costs. The test signs domain-separated non-payment challenges only; it never funds or broadcasts a transaction.

Customer credentials remain on this device. The original child must contain one customer-exclusive root credential and exactly the intended Solana and EVM accounts. Check genuine customer signatures, denied authenticated platform signing/export/root-quorum writes, unchanged root quorum, and genuine zero native balances on Solana Devnet/Base Sepolia. An unchanged-quorum write probe tests root-management authority without ever adding the platform. An export probe uses a customer-only encryption recipient and never retains or decrypts an unexpected export bundle. Provider errors with invalid authentication, malformed parameters or quota failures cannot count as permission-denial proof.

Cleanup: remove only this named and read-back-verified temporary policy through the founder-authorized provider workflow, complete any required device approval, then query the provider to confirm absence. Do not issue a second creation request to test removal. Preserve the unfunded customer workspace and local customer credential; no ongoing provisioning permission is authorized. If the proof fails, remove the permission and report the exact gap. If cleanup approval is delayed, confirm the expiry state rather than claiming deletion.

Source: [Turnkey time-based policies](https://docs.turnkey.com/features/policies/time-based-policies).

## Actual results

- One Turnkey customer suborganization, one wallet and two accounts; exactly one independent local customer root credential and no recovery/authentication overrides.
- Two genuine customer signatures on domain-separated non-payment challenges: Ed25519 for the Solana account and recovered secp256k1/Keccak identity for the EVM account. Neither challenge is a transaction.
- Four authenticated platform requests returned HTTP 403 with `REQUEST_NOT_AUTHORIZED`: both signatures, wallet export, and a valid unchanged-quorum write. No export bundle was retained. The quorum write never proposed adding the platform.
- Genuine Alchemy reads verified Solana Devnet and Base Sepolia identity and zero native balances before signing and after rule deletion. No funding, transfer signing or broadcasting occurred.
- Turnkey activity history was read back independently and matches the original creation and two verified signatures. No extra signing request was made for that readback.
- The temporary rule is absent, not merely expired. The platform remains non-root with its provider-default read access; no ongoing provisioning permission was granted. The customer credential was neither overwritten nor uploaded.

The initial control attempt stopped before signing because the API returns `apiKeys[].credential.publicKey`, rather than a flat public-key field. It was corrected against the official schema and the genuine read response. The original workspace creation was not repeated.

Evidence: [summary](../evidence/providers/2026-11-18/turnkey-unfunded-summary.json), [exact granted time gate](../evidence/providers/2026-11-18/turnkey-temporary-policy.json), [public challenge proof and permission denials](../evidence/providers/2026-11-18/turnkey-unfunded-control.json), [activity readback](../evidence/providers/2026-11-18/turnkey-activity-readback.json), [cleanup and retained balances](../evidence/providers/2026-11-18/turnkey-unfunded-cleanup.json).

## Reproduction boundaries

The existing Rust API executable supplies private operator commands, with local secret files and private raw activity reports:

```text
azums-api provider-test turnkey-provision <platform-file> <customer-local-file> <new-private-creation-report>
azums-api provider-test turnkey-control <platform-file> <customer-local-file> <original-private-creation-report> <alchemy-file> <new-control-report>
azums-api provider-test turnkey-finish <platform-file> <original-private-creation-report> <alchemy-file> <original-policy-readback> <cleanup-report>
```

Do not repeat the provisioning command after an uncertain dispatch. Its report has a sibling dispatch file; retain and reconcile the original provider activity. Control proofs also refuse to overwrite their original attempt file, and partial results remain explicit. `turnkey-finish` is read-only and does not test revocation by trying to create another workspace. Raw creation activities can contain authentication metadata and must remain private; only sanitized evidence is committed.

This test uses a founder-held customer API credential on the local device. It demonstrates provider-enforced separation between the platform and that test customer, not independent customer-device enrollment or production custody certification. Browser/passkey enrollment, recovery governance, tenant binding and native financial admission/dispatch/settlement integration remain separate work. The hosted applications and database schema were not changed or deployed by this proof.

Validation: [109 Rust workspace tests passed, zero failed, one isolated PostgreSQL test ignored in this run; workspace Clippy and formatting passed](../evidence/providers/2026-11-18/turnkey-unfunded-validation.json). Genuine provider observations above are separate from local tests. This change adds no database migration or public financial endpoint. Frontend source was not changed.
