# Passkey-free unfunded wallet creation test

The founder's latest instruction is to remove passkey friction and test whether
a genuine wallet can be created. This is an isolated provider smoke test, not a
change to customer custody, login/MFA or existing financial state machines.

Turnkey accepts registered API-key stamps as well as WebAuthn credentials.
The retained 18 November operator test already has an API-key-only root in
suborganization `94dbb0ce-1d15-48d1-a834-51f7699c8db0`. Its private credential
remains on the founder's local machine; it is not uploaded or added to Azums.

Use that existing test identity to create exactly one additional UNFUNDED wallet
inside that same test suborganization, deriving one Solana and one EVM account.
No new parent permission, suborganization, signing action, key export, recovery
change, funding or transaction broadcast is included. No passkey is used.
Provider authentication still uses the existing API key.

`tools/turnkey_unfunded_wallet_smoke.py` defaults to inert mode. Execution pins
the exact test organization/root, verifies current registration and wallet
inventory, persists its single dispatch before the only `create_wallet` POST,
then independently reads the original activity, wallet inventory and accounts.
An uncertain response is held; the write is not repeated. Its fixed case path
also prevents a second run from issuing another create request.

The original uncertain founder browser-enrollment case and all its immutable
records remain untouched. A successful result proves API-key-authenticated
provider wallet creation only. It does not prove independent customer-device
ownership or complete the customer-wallet/RSG-02 acceptance gates, and it must
not be inserted into customer financial records as if those gates had passed.

Private request/readback records go under
`.local/provider-tests/passkey-free-wallet-20261124/`; publish only sanitized
activity ID, wallet ID, public addresses and exact acceptance limits.

Sources: [Turnkey credentials](https://docs.turnkey.com/features/users/credentials),
[Create wallet](https://docs.turnkey.com/api-reference/activities/create-wallet),
[List wallet accounts](https://docs.turnkey.com/api-reference/queries/list-wallet-accounts).
