# M00 - Company charter, ownership and incorporation plan

Version: 0.1.2 | Prepared: 10 November 2026 | Status: IN PROGRESS

Current project status: remaining M00 company work is DEFERRED at the user's request. [M06 engineering](../engineering/m06.md) is active. The PDFs and manifests in this directory preserve the prepared founding snapshots; they do not certify the later application workspace.

Roadmap source: `04_Greenfield_Milestone_Roadmap.pdf`, page 2. Original target window: 10-14 November 2026. This window is a planning target, not proof of completion.

## Review packet

| Artifact | Purpose | Current state |
| --- | --- | --- |
| [Founder choice guide](founder-options.md) | Country, team and budget options with official references | Solo founder confirmed; country and budget pending |
| [Founder charter](charter.md) | Mission, buyer, MVP, boundaries and founder approval | Prepared; signature pending |
| [Decision log](decisions.md) | Distinguish user decisions from proposals and unknowns | Product direction and Solana USDT recorded |
| [Ownership and authority](ownership-and-authority.md) | Cap-table plan, accountable people and binding authority | Solo founder/product/technical lead recorded; legal name, equity and specialist roles pending |
| [Incorporation and IP checklist](incorporation-and-ip.md) | Entity, ownership, bank/tax and counsel work | Prepared; external work unverified |
| [Budget and spending policy](budget-and-spend-policy.md) | Six-month funding inputs and spending procedure | Proposed; budget inputs pending |
| [Budget workbook](azums-m00-budget-v0.1.2.xlsx) | Editable six-month cash model | Input cells blank; formulas prepared |
| [Scope change SC-001](scope-change-usdt-solana.md) | Carry Solana USDT through later requirements | User scope decision recorded; delivery unimplemented |
| [Source index](../source/README.md) | Original PDFs, page references and hashes | Original source snapshots preserved |
| [Review PDF](azums-m00-review-v0.1.2.pdf) | Portable reading copy of this packet | Generated from the linked documents |

## Roadmap acceptance

| ID | Required by the roadmap | Evidence prepared here | Still required | Status |
| --- | --- | --- | --- | --- |
| M00-01 | Signed, versioned founder charter and MVP scope, available to contributors; old assumptions excluded | Charter v0.1.2, local source snapshots, scope change | Named founder signature/date, controlled contributor access and source commit | OPEN |
| M00-02 | Incorporation/IP work has responsible counsel, checklist and dates; entity status honestly recorded | Incorporation/IP checklist with requested dates and explicit unknown status | Counsel assignment, confirmed jurisdiction/entity status, accepted owners and dates | OPEN |
| M00-03 | Decision log names release authority, security approver, finance owner and legal adviser | Solo-founder launch leadership, product ownership and technical delivery recorded | Founder legal name; legal/security/finance assignments; formal release authority and limits | PARTIAL |
| M00-04 | Startup budget and cash approvals cover legal, vendors, people, infrastructure, incident reserve and six months | Six-month workbook and proposed cash-approval procedure | Currency, available cash, cost assumptions, budget and policy approval | OPEN |

The document packet is prepared. Earlier PDFs and workbooks (v0.1.0 and v0.1.1) are preserved; v0.1.2 records the user's solo-founder and end-to-end build decision. **M00 is not complete.** A local content-hash manifest provides snapshot integrity; it does not replace a signed approval, Git commit, independent review, incorporation, funding, or legal opinion. Git was initialized for the subsequent M06 engineering work; no remote repository publication is claimed.

## Founder inputs needed

1. Founder legal name and intended legal ownership records. Solo-founder status and absence of co-founders are already confirmed.
2. Proposed incorporation country, actual entity status, and counsel contact if already selected.
3. Founder legal identity for recorded launch/product/technical roles; named security and finance owners and independent adviser/reviewer candidates.
4. Budget currency, cash available, six-month cost assumptions and spending approval limits.
5. Charter approval and accepted dates/owners for the company checklist.

Documents identify unassigned roles and unconfirmed facts explicitly. The project direction and USDT request are not treated as signatures, equity allocations, vendor commitments or permission to move customer funds.

## Evidence and closeout

The [artifact manifest](artifact-manifest.json) records source/artifact SHA-256 hashes and the prepared packet version. The local build/verification command is `python tools/build_m00_packet.py`; this checks document links, source-copy hashes, PDF text and workbook formulas. It does not assess external company facts.

Before closing M00, attach each missing acceptance artifact above, record reviewer names and approval dates, version the approved packet under a traceable source commit, and update this checklist honestly. Customer discovery at M01 remains a separate milestone; no buyer interviews, commitments or legal permissions are fabricated here.
