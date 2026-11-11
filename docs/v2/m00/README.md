# V2 M00 — Founder charter, company category and ownership

Updated: 11 November 2026 | Packet: 2.0.1 | Status: PLANNING APPROVED; FORMAL SIGNATURE PENDING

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
| [Planning approval record](approvals/2.0.0-planning.json) | Obinna Victor’s explicit approval, bound to the reviewed 2.0.0 commit/digest |

## Definition of done

Source: V2 roadmap, page 2, M00, acceptance items 1–3.

| Item | Requirement | Prepared evidence | Remaining acceptance | State |
| --- | --- | --- | --- | --- |
| 1 | Signed charter explicitly includes wallet issuance, checkout, payout, gas, auto-sweep, risk, evidence, billing and developer platform | Charter and product-line manifest | Formal version-bound signature artifact; founder name and planning approval recorded | OPEN |
| 2 | Founder approves change control; previous baseline labeled superseded | Change-control protocol; current README/source index/roadmap supersession notices | None for planning approval; recorded explicit reply | MET |
| 3 | Roles and budget authority named; no previous code assumed certified | Solo-founder authority register; legacy-to-V2 mapping | None for this M00 planning item; Obinna Victor and approval recorded | MET |

Obinna Victor supplied the founder name and explicitly approved the planning packet on 11 November 2026. The approval question expressly kept the signed-charter requirement separate. It is not a fabricated signature, cap-table allocation, provider contract, incorporation or live-release permission. The signed charter, product manifest and decision register must identify their approved version before M00 can close. No M01 interview or implementation scope freeze is claimed here.

## Review decision

The reviewed packet is 2.0.0 at the exact commit/digest in the [approval record](approvals/2.0.0-planning.json). The user’s answer was “Approve the planning packet”. Packet 2.0.1 records the founder name and approval without changing approved product scope. The previous packet and its evidence remain in Git history. Only the formal, version-bound signature artifact remains open for M00; planning approval must not be described as that signature.

Country selection, entity formation, IP execution and the six-month financial budget belong to V2 M02. This packet records their pending status without requiring those tasks to be completed at M00. Paid-pilot discovery is V2 M01.

Verification requires Python 3 and `pypdf`: run `python tools/check_v2_m00.py`. That command checks local document/source integrity and consistency only. It cannot validate identity, signatures, legal authority or customer demand.
