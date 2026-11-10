# Six-month startup budget and cash approvals

Version: 0.1.2 | Prepared: 10 November 2026 | Status: PROPOSED; no budget approved

Use the [editable budget workbook](azums-m00-budget-v0.1.2.xlsx). The workbook is an input worksheet, not a vendor quote, financial forecast or claim of available funding.

## Model boundaries

Proposed planning horizon: November 2026-April 2027, the six full calendar-month columns beginning in the kickoff month. May 2027 launch/operating funding is a separate decision and must be planned before launch. This worksheet does not represent November as six months of elapsed runway.

Budget currency and opening company cash are blank until supplied. Planned customer revenue is not assumed. Only enter confirmed company funding as inflows. Customer payment principal is never company cash or operating revenue.

| Category | Required estimate / evidence |
| --- | --- |
| Company formation and IP | Filing/adviser quotes for the chosen structure and assignment work |
| Legal/compliance | Counsel engagement and service/asset/jurisdiction review, including USDT |
| People | Founder cash draw, contractors, employees and applicable employer costs |
| Infrastructure | API/worker hosting, PostgreSQL, backups, object storage, monitoring and domains |
| RPC/indexing | Solana and Base providers, independent verification paths and expected volume |
| Signer and other vendors | Reviewed signer integration, risk tooling, email, support and developer services |
| Independent assurance | External assessment, remediation and retest allowance |
| Finance and billing | Accounting, collection fees, invoice/tax work and revenue reconciliation |
| Customer pilots | Onboarding, testing and any documented business development costs |
| Contingency expense | Explicit planned additional expense; kept separate from restricted reserve |
| Incident reserve | Minimum retained cash floor; not automatically counted as an expense |

Blank inputs mean UNKNOWN. Enter numeric zero only after confirming no cash spend for that category and month. Every cost needs an assumption, source/date and accountable reviewer on the Assumptions sheet. The workbook does not treat missing amounts as zero in headline results.

## Calculation rules

- Total spend per month = sum of that month's explicitly entered category costs, once all category inputs are numeric.
- Closing cash = opening cash + confirmed inflows - planned cash expenses.
- Next-month opening cash = prior-month closing cash.
- Headroom = closing cash - the incident reserve floor.
- Six-month funded means complete numeric inputs, named currency, and non-negative reserve headroom in every month. This is a scenario result, not proof that funding or costs are real.
- Reserve is a retained cash floor; do not deduct it as an expense and then also treat it as unavailable cash a second time.
- Record expenses in one named currency using a documented conversion assumption for any foreign quote. Do not invent an exchange rate.

## Proposed cash-approval procedure

1. The requester records purpose, supplier, one-off/recurring amount, currency, term, cancellation terms, category, quote and expected total commitment.
2. The finance owner checks available company cash, budget headroom, taxes and the full contract term. A low monthly amount does not hide a large annual commitment.
3. The named founder/budget authority approves the exact commitment before a signatory executes it. Spending/delegation thresholds remain pending; no monetary threshold is inferred.
4. New recurring contracts, unbudgeted spend, changes to a bank destination, and access/security-sensitive vendors receive a second documented review where staffing permits. The preparer and reconciler should be distinct where possible; staffing exceptions are explicit.
5. An authorized payer executes through company accounts, records invoice/receipt and reconciles the actual payment against the approved request. Approval, signature, payment and reconciliation are separate events.
6. Incident spending uses the designated incident authority and recorded emergency limit; both are pending. Retain the reason, amount, time and subsequent review. This draft creates no automatic emergency spending authority.
7. Review actual versus budget monthly, renewals before their notice deadlines, and runway whenever scope or funding changes. No customer principal or customer signing authority may fund company expenses.

## Approval fields

| Field | Current state |
| --- | --- |
| Budget owner / finance reviewer | UNASSIGNED |
| Currency and opening cash | PENDING |
| Cost assumptions and quotes | PENDING |
| Approved cash / delegation thresholds | PENDING |
| Emergency limit and incident authority | PENDING |
| Approved scenario, approval reference and date | PENDING |

The workbook is generated only if absent, preserving subsequent edits. To create a fresh version, save a new filename; the packet builder refuses to overwrite a changed existing PDF. Original source PDFs are preserved unchanged.
