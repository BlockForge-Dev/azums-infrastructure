# M30 local developer and support operations

| Observation | Safe action | Evidence to retain |
| --- | --- | --- |
| SDK write transport timed out | Keep original idempotency key/resource. Read original state or use its existing lookup. Do not create a replacement transfer | Operation, server request ID if known, original stable key and source UUID; no credential |
| Reference or SDK differs from runtime | Compare served bytes, OpenAPI/router parity and SDK ZIP commitments. Rebuild from the verified source | Source/image hashes and contract/package digests |
| Transaction has no cost rows | Check original sponsor state and M29 reconciliation. Do not label actual spend zero | Payout UUID and exact retained cost units |
| Support grant expired/revoked | Deny another download. A current owner/admin can create new consent on an open case | Original consent, expiry, revocation and export audit events |
| Grantor lost authority | Deny export even if its timestamp has not expired | Current membership/MFA authority and grant source |
| Secret or personal material entered | Reject common credential forms; ask for a minimal resource reference. Do not request private keys or documents | Sanitized request ID only; no echoed credential |
| Source changed after case capture | Treat exported snapshot as historical. Open a new case when investigation requires it | Original/current resource identities; never rewrite original support evidence |
| Tenant asks for a refund or success override | Use existing financial/recovery workflows with their own authority. Support cannot perform those actions | Original invoice/payout/recovery evidence and explicit uncertainty |
| Customer expects a response email | State that external delivery, staff sessions and production response service are not enabled | Tenant-owned request and a separately approved support-channel decision |

Support export consent is a tenant-owned local download permission. It does not create an Azums staff session. No impersonation, mailbox send, private-key recovery, unilateral signing, production activation or source-state override is implemented here. Already downloaded packages cannot be recalled by revocation; access and retention review precede any external sharing.

Database archives are catalog-validated before activation. A successful catalog check is not a restore exercise or a production backup certification. Preserve applied SQL bytes and both environment namespaces during rollback/recovery.
