# Read-only native-stamp handoff review

The exact native root approval stays at `https://app.turnkey.com`, the provider-authorized origin. Its result is encrypted in the browser to a temporary local RSA public key (AES-256-GCM payload, RSA-OAEP-SHA256 key wrapping). Only the encrypted one-query authorization leaves that browser origin through a private operator capture. No private passkey or wallet key is exported. No browser security policy is disabled or bypassed.

The private local operator decrypts in memory and validates the exact body, origin, RP ID, UV/UP flags, credential identity, nonce and lifetime before making one TLS POST to `https://api.turnkey.com/public/v1/query/whoami`. A durable one-use marker is written before transmission. The provider verifies the native signature; success must identify the expected existing parent root. Raw assertions, keys and credentials are never printed or added to source control. The temporary DPAPI-protected envelope-decryption key is removed after the request, whether it passes or fails. It is not a provider credential or customer wallet key.

This differs from the prior direct browser fetch: it exports a **ciphertext containing a one-query authorization** to the private local operator. It does not export a private key. It authorizes no wallet creation, policy/credential changes, signing of a financial transaction, database writes, deployment or funds. Neither old wallet guard is reset or reopened.

Limits: one authenticated read, no retries, 12-second request timeout, at most 32 KiB response, five-minute proof lifetime starting only after fresh readiness. Expected incremental cost $0 under normal query terms; actual provider charges are not independently metered. No VPS is used for this read-only diagnostic.

Sequencing correction: install and verify the unarmed browser card first. It makes no browser request and cannot open a native prompt. Only after fresh device readiness does the private operator create a separate, one-use five-minute activation for that exact visible nonce. The browser rejects rearming or expiry renewal. The previous scope expired without a query and its temporary decryption key was removed; its records remain intact.

Local validation: 12 browser/encryption/sequencing tests and 12 operator/crypto/one-use tests passed using isolated simulated assertions/HTTP. They do not prove provider acceptance. The preparation hashes below identify the earlier reviewed method; the corrected source is kept in a new, separate private proof case and grants the same one-read scope.

Prepared private case: `detached-readproof-7417b21986`.

Scope SHA-256: `81abc3534b27b595b083640cb8d9133a52e714727695f4cc8fcef5ab005b36b8`.

Browser module SHA-256: `4891a6f2e872d51fce10afcb5ea845df0dd931fbc89b7353e7ad1bf66bfd3ddd`.

Operator SHA-256: `f432ce519435102b2966fd0fb0ecee2ec75b9d50c007d86f1d868cd8c369c28d`.
