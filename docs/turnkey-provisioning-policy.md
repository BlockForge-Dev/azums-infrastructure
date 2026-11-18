# Proposed Turnkey staging provisioning permission

Status: **superseded; this indefinite rule was never submitted**. The founder instead authorized the [one-hour unfunded control proof](turnkey-temporary-control-proof.md). Automatic approval review had rejected this indefinite version; it is retained here only as the historical review.

Target parent organization: `60d45888-5f74-48f4-bfcf-104c6ff09050`.
Target non-root service user: **Azums Staging Provisioner**, `e106882a-947b-4eb9-9da9-4cb6a3428642`.

The genuine Rust API identity probe authenticated this credential and confirmed it is outside the parent root quorum. The provider reports no existing policies. The platform credential remains local; no customer credential or blockchain private key is uploaded to the server.

Proposed name: **Azums staging customer provisioning only**.

```json
{
  "effect": "EFFECT_ALLOW",
  "consensus": "approvers.any(user, user.id == 'e106882a-947b-4eb9-9da9-4cb6a3428642')",
  "condition": "activity.type == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'"
}
```

This adds permission to create new suborganizations, including an initial wallet and root users, under the existing parent account. It does not add signing, export, policy modification or existing-organization root-management permissions. Turnkey's implicit read and self-credential permissions remain subject to the provider's existing rules. The rule has no count, expiry or spending cap: misuse could create unwanted suborganizations and consume capacity or incur provider costs. The staging label is organizational; Turnkey wallet keys are not inherently restricted to testnets. Azums' current native adapter accepts only Solana Devnet and Base Sepolia.

The rule itself does not enforce customer-exclusive roots for newly created organizations. The existing private Rust provisioning command supplies a separately held customer public key, disables platform email/SMS recovery, durably records creation dispatch and requires subsequent genuine root/signing/export/escalation checks before funding. No root change to the existing parent or customer organization is proposed. This permission alone is not proof of non-custodial product readiness.

After explicit authorization: submit the exact rule, complete Turnkey's required device approval, read back its effect/consensus/condition, recheck the platform root quorum, then create one unfunded customer test organization using the existing durable provisioning command. Keep production purchases and live execution disabled. Do not broaden the rule to resolve a failed test.

References: [Turnkey access-control examples](https://docs.turnkey.com/features/policies/examples/access-control), [policy evaluation and implicit permissions](https://docs.turnkey.com/features/policies/overview), [customer suborganizations](https://docs.turnkey.com/features/sub-organizations).
