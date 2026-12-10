# Native creation window: review before activation

Status: LOCAL CANDIDATE. No activation, provider creation, deployment or spending is authorized by this document. Readiness results will be recorded separately against the final source manifest.

The genuine encrypted identity check returned HTTP 200 from Turnkey and verified the expected parent root at the permitted `https://app.turnkey.com` origin. That check created no wallet. Its authorization is consumed and its temporary decryption key was deleted. The approved identity handoff must never be reused for creation.

The old wallet attempt `314db30e-3943-47f9-9409-8db7f479451b` remains closed and historically unknown. The proposed fix creates separate disposition and submission-window records; it does not reopen that attempt, extend its dates, reset its counter, replace the accepted customer passkey, or assert that the founder never approved a prior prompt.

## Exact proposed scope

| Item | Bound |
| --- | --- |
| Customer | Obinna Victor, founder workspace `ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8` |
| Customer account | `163af4f1-ed18-4aad-ba8f-a791e2464c2e` |
| Retained enrollment | `9742feda-e642-423e-b492-e6fbecb075f3` |
| Retained request parameters SHA-256 | `98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d` |
| Original executed dispatcher SHA-256 | `d2c956eac68080fd717b5d1707647f567d48590e818eb0d34832584e89967061` |
| Turnkey parent | `60d45888-5f74-48f4-bfcf-104c6ff09050` |
| Parent device owner | `97c7d707-69c2-4a17-9bca-0e9b5cf67f2e`, quorum 1 |
| Only submission | `ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8` at the existing fixed Turnkey creation endpoint |
| Result requested | One customer-only-root workspace, one Solana account and one EVM account, with no funding operation |
| New window | At most 900 seconds; absolute issued/expiry times must be displayed before the native prompt |
| Latest dispatch | More than 360 seconds must remain, preserving a conservative clock/network margin |
| Creation attempts | One additional window for this exact retained case; one atomic reservation; one durable dispatch claim; no retry |
| Provider credentials or policies added | None |
| Financial authority | No transaction signing, key export, recovery, broadcast, sponsorship, sweep, transfer, live billing or funds |

## Evidence policy requiring review

Before a new window can be admitted, the private Rust operator obtains fresh, authenticated read-only Turnkey evidence. It checks the non-root service identity, unchanged parent root/quorum, absence of delegated allow policies, complete bounded activity/child inventories, parent-inception coverage and an empty binding for the retained customer credential. A full 100-item page is incomplete and must block.

Any matching old creation activity in any state, an unsupported creation shape, an unknown activity status, an unexpected child, or a changed customer binding keeps the case held. Both the provider HTTPS Date clock and database clock must be beyond the old request timestamp upper bound plus 65 minutes, agree within five minutes, and have fresh observations. The source-audited request bound and provider timestamp-admission assumptions remain part of the reviewed policy. This is a bounded-window evidence policy, not a provider-issued rejection certificate or a claim about past device prompts.

Only if every check passes can one transaction append the disposition and its separately identified window. Both remain retained permanently. The original unknown record remains unchanged.

## Native approval and transport

The operator first prepares an unarmed card on the permitted Turnkey origin. No timer, native prompt or provider request starts during card installation. Only after the customer session, visible window, private transport and independent watchdog are ready does the server issue the immutable body and absolute expiry.

The founder's actual Turnkey passkey approves the exact frozen creation body, with native user verification. The browser encrypts that request-specific authorization using a new temporary local envelope key before placing ciphertext in the private operator card. It performs no provider fetch. This financial capsule has a separate action identifier and authenticated-encryption context from the read-only identity capsule.

The local operator validates the capsule and forwards bounded plaintext only in memory over the separately reviewed pinned SSH transport to the existing Rust operator's stdin. It writes no raw native authorization file. Rust independently checks the exact body, permitted origin/RP, user verification, approved root credential digest, parent, intent and timestamp. A committed Postgres dispatch claim precedes the single HTTPS submission. Redirects and retries are disabled.

No reusable creation credential or permission is given to the application. The ordinary API receives no operator database URL, native stamp or envelope key. The new private command family is staging-only and disabled unless separately activated. No privileged public endpoint is introduced.

## Failure, expiry and closure

An independent runtime-role watchdog closes an unused window as expired and a consumed window as unknown. It cannot reset counters or create an authorization. A missing heartbeat prevents reservation/dispatch. Failure or timeout does not permit resubmission; late replies can only append evidence for the original window. The temporary local envelope key is deleted after handoff/failure and must also be removed by the supervised operator on timeout/cancellation.

HTTP 200 alone does not connect a wallet. Existing Rust reconciliation must independently verify the exact completed activity, native root vote, effective creation window, exactly one added child, sole retained customer root, no alternate API/OAuth/recovery authority, and both expected account derivations. A separate fresh customer passkey possession proof remains mandatory. Only positive verified resolution permits connection; it does not rewrite either unknown history record.

## Scope of a review decision

Approval of this document would approve this evidence policy and the encrypted one-creation method only. It is not an SSH allowance, migration/deployment approval, provider read/spending allowance, actual device approval, or production authorization. The current code is a local candidate. A later bounded execution request must identify the tested source/image, backup/restore evidence, exact staging changes, provider query ceilings, cost exposure and absolute activation deadline before using a real provider.

The RSG-02 assignment requires preservation of the previous temporary activation policy; the earlier reviewed evidence policy covered the older case, and the latest native handoff approval covered only `whoami`. Those scopes do not authorize this new creation method.
