# Bounded staging wallet activation

The previous temporary Turnkey permission was deleted after its unfunded control proof. This request is a fresh, temporary provisioning window for the already implemented staging customer-passkey workflow.

- Parent organization: `60d45888-5f74-48f4-bfcf-104c6ff09050`.
- Service user: `e106882a-947b-4eb9-9da9-4cb6a3428642` (Azums Staging Provisioner).
- Effect: `EFFECT_ALLOW`.
- Consensus: `approvers.any(user, user.id == 'e106882a-947b-4eb9-9da9-4cb6a3428642')`.
- Condition: `activity.type == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'`.
- Time: one hour, starting at submission; exact UTC timestamps are generated immediately before preparing the provider dialog and checked against Turnkey's recorded rule.
- Application admission: one original customer workspace creation, enforced transactionally by the existing native provisioning approval record. An unresolved dispatch consumes that allowance.
- Turnkey itself does not impose a creation-count cap in this rule. Unauthorized requests during the window could incur provider costs; the application admission cap is not a provider quota.
- No signing, export, parent-root management or recovery permission is added. No mainnet transfer or real-money payment is authorized. The workspace starts unfunded.
- The customer creates and controls the passkey on their own device. No customer signing credential is copied to Azums.
- Delete the permission after one completed or uncertain creation, and verify its removal. Automatic expiry remains an independent boundary.

The operator prepares the provider form, but the founder must approve the policy using Turnkey's device/passkey prompt. The existing API subsequently verifies the exact parent, service user, policy ID and time rule before accepting the application approval file. Existing customer-control checks must pass before any accounts are exposed to the customer workspace. The deleted earlier permission is never silently restored.
