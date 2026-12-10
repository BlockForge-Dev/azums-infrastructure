# Wallet device protocol review — 23 November 2026

The accepted customer registration is retained. This review does not claim that
Turnkey has created a wallet or that its device approval has occurred.

The frozen request uses `ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8`, one customer
passkey root with quorum one, no API keys or OAuth credentials, and the exact
Solana/EVM derivations. Recovery and alternate authentication are disabled in
this one unfunded creation. The request structure matches Turnkey's current
[create-sub-organization reference](https://docs.turnkey.com/api-reference/activities/create-sub-organization).

The private helper obtains the parent owner's real WebAuthn assertion. Its
challenge is the UTF-8 encoding of the hexadecimal SHA-256 digest of the exact
request body. Its JSON `X-Stamp-Webauthn` fields match the official
[WebAuthn stamper implementation](https://raw.githubusercontent.com/tkhq/sdk/main/packages/webauthn-stamper/src/index.ts).
No authenticator is simulated and no private key or assertion is exported.

The Rust reconciliation reads the original activity, exact intent, completed
status and parent root approval vote, including its method and time window.
The vote fields match the current
[activity reference](https://docs.turnkey.com/api-reference/queries/get-activity).
`SIGNATURE_SCHEME_TK_WEBAUTHN` is the UI WebAuthn scheme in the official Go SDK's
[generated signature model](https://pkg.go.dev/github.com/tkhq/go-sdk/proto/gen/immutable/models/v1#SignatureScheme).
Unknown or incompatible responses must remain held; the creation is not retried.

The follow-up customer ownership proof uses a fresh Azums WebAuthn assertion
verified locally against the retained public credential. It calls no provider,
signs no wallet transaction and moves no funds. Actual acceptance still requires
the genuine provider result, a verified customer-only root and the customer's
fresh possession proof.

Public protocol references establish wire compatibility only. They do not
establish this account's current configuration, a successful provider operation,
funded execution, legal status or production acceptance.
