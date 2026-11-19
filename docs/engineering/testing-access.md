# Independent staging test access

The founder requested independent test-account access on 19 November 2026 so
routine engineering checks do not wait for founder sign-in.

Use the existing task-created customer account, `support@getazums.com`, in its
own staging organization. It has its own test password, MFA enrollment and private
browser state. Reuse this account instead of repeatedly registering accounts or
using the founder's identity. These credentials are held in ignored local/private
configuration; never include them, MFA seeds, recovery codes or session cookies
in source, screenshots, reports or chat.

Use normal authentication and current backend permissions. A fresh-browser
password/MFA sign-in is valid customer workflow evidence. A saved session may be
used for routine checks while valid. Session expiry is handled using this test
account's own authentication; it does not require asking the founder to sign in.
Do not copy a founder browser session or reset their credentials.

Routine checks should continue with this account: customer navigation, genuine
read APIs, tenant isolation, wallet setup state, team/API-key controls and billing
records. Run authorized mutations only within the test workspace, retain original
request identities, and reconcile unknown results before retrying. Preserve
existing paid test receipts and subscription records.

This account is a customer account, not a platform staff account. It grants no
cross-tenant access or administrative permission. Requesting independent testing
does not retarget the previously approved one-workspace Turnkey creation to this
organization, expand provider permissions or permit real-money execution.

The founder's customer-owned wallet proof remains separate. Its exact approved
workspace and original one-attempt guard remain unchanged. A real customer
passkey or privileged provider device approval cannot be fabricated or bypassed.
Keep that particular acceptance item pending while continuing independent
engineering checks. Do not make ordinary development depend on that login.

## Verified checkpoint

The independent account completed a fresh password/MFA login in a new browser
context without a founder session. All fifteen customer routes rendered with
zero uncaught browser errors. Wallet, billing and integration reads succeeded;
cross-tenant access and customer access to staff APIs were rejected. No fixture
API interception, virtual authenticator, provider creation, enrollment window or
financial execution was used. The wallet setup dialog correctly reflected its
closed creation window. Rendering a product page does not establish that its
financial workflow is connected.

See [hosted checks](../../evidence/independent-qa/2026-11-19/hosted-customer-workflows.json).
The founder sign-in window's always-on-top setting was removed. Routine
engineering is not waiting for founder sign-in.
