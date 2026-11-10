# M00 decision log

Version: 0.1.2 | Prepared: 10 November 2026

`USER_CONFIRMED` records an explicit direction in this conversation. `BASELINE_PROPOSED` records a proposal in the supplied PDFs. `PENDING` means no decision has been supplied. None of these statuses implies incorporation, signature, spending authority or regulatory approval.

| ID | Decision | Status | Basis / next owner |
| --- | --- | --- | --- |
| D-001 | Build the greenfield Azums product described by the five PDFs | USER_CONFIRMED | User: "this is what we are building" |
| D-002 | Add USDT to Solana MVP alongside USDC; keep Base USDC | USER_CONFIRMED | User: "we will add usdt for the solana"; [SC-001](scope-change-usdt-solana.md) |
| D-003 | Start at M00, the first milestone in the zero-based roadmap | WORKING_INTERPRETATION | User requested the first milestone; roadmap starts at M00 |
| D-004 | Customer-controlled funds and external signing | BASELINE_PROPOSED | Founder Charter pp. 1, 4-5; formal charter adoption pending |
| D-005 | Rust modular backend, API + worker, PostgreSQL and transactional outbox | BASELINE_PROPOSED | Architecture pp. 1-4; M05 review pending |
| D-006 | Conditional May 2027 private beta; CCTP USDC-only and gated | BASELINE_PROPOSED | Charter p. 1; Roadmap pp. 8, 10 |
| D-007 | Incorporation country, entity name and legal status | PENDING | Founder and qualified counsel |
| D-008 | Solo founder; no co-founders; founder leads build from the ground up through launch | USER_CONFIRMED | User: "Im a solo founder here i will builkd this from ground to lunch"; legal name, equity records and IP paperwork remain pending |
| D-009 | Founder holds company direction, product ownership and technical delivery; coordinates eventual launch | PARTIALLY_RECORDED | Founder is the user, legal name pending; specialist legal/security/finance appointments and formal release record remain open; see [authority register](ownership-and-authority.md) |
| D-010 | Budget currency, available cash, approved costs and spending limits | PENDING | Founder and finance owner |
| D-011 | First serviceable customer geography and legal operating path | PENDING | Founder and qualified counsel; detailed assessment belongs to M03 |
| D-012 | Supported signer adapters and enforcement capability | PENDING | Technical/security owner at M05/M09 |
| D-013 | USDT issuer terms, controls and acceptable test asset strategy | PENDING | Technical/security and qualified legal owners at M03/M05/M08 |
| D-014 | Customer obligation acknowledgment source and trust contract | PENDING | Product/finance at M02/M05 |
| D-015 | Approved price catalog, budgeted provider costs and billing collection channel | PENDING | Founder/finance at M04 |
| D-016 | Dashboard framework, hosting provider and operational support windows | PENDING | Technical/operations owners; no legacy provider choice assumed |
| D-017 | Legal share ownership, any future equity arrangements, and IP assignment paperwork | PENDING | Solo-founder status is confirmed; no share issuance, numerical cap table or signed assignment is inferred |

## Decision procedure

Record the decision ID, date, accountable person, evidence, affected artifacts and approval scope. Amendments get a new version and history entry. Implementation, external validation and production activation are tracked separately from the decision itself.

The source PDFs are reference material supplied by the user. Their embedded action lists describe project requirements, not independent authority to contact buyers, hire advisers, allocate equity, spend funds, sign agreements or activate live financial services.
