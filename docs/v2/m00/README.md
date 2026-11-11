# V2 M00 — Founder charter, company category and ownership

Prepared: 11 November 2026 | Packet: 2.0.0 | Status: PREPARED FOR FOUNDER REVIEW; NOT COMPLETE

The user replaced the previous blueprint with the six V2 PDFs and requested starting from the beginning. This is the active milestone. Previous company packets and engineering evidence remain historical; their milestone numbers and completion claims do not transfer to V2.

## Review packet

| Artifact | Purpose |
| --- | --- |
| [Founder charter](charter.md) | Product thesis, target buyer, complete baseline, custody and release boundaries |
| [Product-line manifest](product-lines.csv) | Explicit P0/P1/P2 scope and delivery milestones |
| [Decision register](decisions.md) | Confirmed directions, V2 proposals and missing decisions |
| [Ownership and authority](ownership-and-authority.md) | Solo-founder responsibilities, equity/IP status and budget authority |
| [Change-control protocol](change-control.md) | Versioning, approval and scope-change procedure |
| [Source index](../../source/v2/README.md) | Exact supplied PDFs with page counts and hashes |
| [Artifact manifest](artifact-manifest.json) | Packet/source content integrity; not a signature |

## Definition of done

Source: V2 roadmap, page 2, M00, acceptance items 1–3.

| Item | Requirement | Prepared evidence | Remaining acceptance | State |
| --- | --- | --- | --- | --- |
| 1 | Signed charter explicitly includes wallet issuance, checkout, payout, gas, auto-sweep, risk, evidence, billing and developer platform | Charter and product-line manifest | Founder identity, signed/version-bound approval | OPEN |
| 2 | Founder approves change control; previous baseline labeled superseded | Change-control protocol; current README/source index/roadmap supersession notices | Explicit approval of the protocol | PARTIAL |
| 3 | Roles and budget authority named; no previous code assumed certified | Solo-founder authority register; legacy-to-V2 mapping | Named founder identity and approval of the authority/budget boundaries | PARTIAL |

User approval of the new source set establishes direction. It is not a fabricated signature, cap-table allocation, provider contract, incorporation or live-release permission. The signed charter, product manifest and decision register must identify their approved version before M00 can close. No M01 interview or implementation scope freeze is claimed here.

## Review decision

Review charter 2.0.0, the product-line manifest and change-control protocol. Record the founder name, approval date, exact packet version/manifest digest and any requested changes. Explicit chat approval can be retained as a product decision; a signature artifact must be supplied and recorded separately if the formal signed-charter gate is to be satisfied.

Country selection, entity formation, IP execution and the six-month financial budget belong to V2 M02. This packet records their pending status without requiring those tasks to be completed at M00. Paid-pilot discovery is V2 M01.

Verification requires Python 3 and `pypdf`: run `python tools/check_v2_m00.py`. That command checks local document/source integrity and consistency only. It cannot validate identity, signatures, legal authority or customer demand.
