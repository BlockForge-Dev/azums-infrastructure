# M24 risk operations memo - draft, unsigned

Owner: Obinna Victor, solo founder. Status: engineering proposal only; no compliance officer, vendor contract, legal opinion or reviewer signature has been recorded.

The current internal adapter sends no network request. Its retained provider-shaped request contains only an opaque subject-reference SHA-256, subject type and network. Evidence records dataset version, fixture scenario, outcome and unique fixture source reference. The local case additionally binds tenant/environment, exact fixture subject and current profile/binding context. It contains no identity document, birth date, account credential, customer signing key or raw vendor payload. Fixture merchant names and country declarations remain in the existing onboarding module. No actual business or wallet has been screened.

| Activity | Proposed accountable party | Local implemented boundary | Acceptance still required |
| --- | --- | --- | --- |
| Data accuracy and risk feed | Contracted screening provider | Internal dataset only, versioned provenance | Select vendor, verify sandbox and signed service/data terms |
| KYB and jurisdiction decision | Merchant and qualified legal/compliance reviewer | Current simulated M09 review and explicit fixture country gate | Real KYB, lawful basis and jurisdiction approval |
| Policy configuration | Merchant authorized owner/admin | MFA, immutable history, revision fences | Approved production policy and operating limits |
| Ambiguous case review | Separate authorized risk reviewer | Different human, one retained reason/disposition | Named qualified reviewer, escalation SLA and signed RACI |
| Sanctions/high risk block | Compliance owner | Sticky hold; no API override | Vendor correction/appeal procedure and legal requirements |
| Outage handling | Azums engineering and compliance operations | Fail closed; no manual outage override | Vendor redundancy, alert routing, support coverage and runbook exercise |
| Customer asset signing | Customer or verified external signer | Customer development protocol key remains external | Native signer route certification and contractual allocation |
| Evidence retention and data rights | Azums plus merchant under agreement | Append-only local evidence and tenant isolation | Approved retention/deletion/access policy and vendor DPA |

Any future vendor adapter needs an approved endpoint and credentials from secret provisioning, bounded timeout/response size, authenticated response provenance, correlation and replay handling, supported asset/network identities, retained minimal evidence and controlled data transfer. No arbitrary caller URL, webhook verdict or personal-document upload is exposed by this slice. An unavailable or unrecognized outcome must hold work. Case evidence is a digest-bound local record, not a signed vendor report or compliance certification.

Production activation remains disabled. No legal/risk reviewer has signed this memo or the RACI above. Deferred acceptance is explicit and is not reopened as a blocker for fixture engineering.
