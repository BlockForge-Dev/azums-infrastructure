//! Business declarations and retained fixture facts are independent truth axes.
use super::checkout_model::{add, subtract};
use serde::Serialize;

pub(super) fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}
pub(super) fn positive(v: &str) -> Result<(), &'static str> {
    add(v, "0")?;
    if v == "0" {
        return Err("positive canonical raw units required");
    }
    Ok(())
}
pub(super) struct Facts<'a> {
    pub expected: &'a str,
    pub finalized: &'a str,
    pub pending: &'a str,
    pub late: &'a str,
    pub observed_finalized: usize,
    pub observed_pending: usize,
    pub observed_holds: usize,
    pub mismatches: usize,
    pub holds: usize,
    pub failed: usize,
    pub expired: bool,
    pub accept_partial: bool,
    pub accept_overpay: bool,
    pub accept_late: bool,
    pub require_ack: bool,
    pub ledger: &'a str,
    pub disputed: bool,
}
#[derive(Debug, Serialize)]
pub(super) struct Summary {
    pub chain_state: &'static str,
    pub matching_state: &'static str,
    pub ledger_state: String,
    pub business_state: &'static str,
    pub finalized_raw: String,
    pub pending_raw: String,
    pub late_raw: String,
    pub remaining_raw: String,
    pub overpaid_raw: String,
    pub mismatches: usize,
    pub source_holds: usize,
    pub disputed: bool,
    pub native_chain_verified: bool,
    pub independent_chain_proof: bool,
    pub actual_invoice_settled: bool,
    pub financial_credit_created: bool,
}
pub(super) fn classify(f: Facts<'_>) -> Result<Summary, &'static str> {
    positive(f.expected)?;
    for v in [f.finalized, f.pending, f.late] {
        add(v, "0")?;
    }
    let n = if f.accept_late {
        add(f.finalized, f.late)?
    } else {
        f.finalized.into()
    };
    let cmp = compare(&n, f.expected);
    let partial = n != "0" && cmp.is_lt();
    let matching = if f.mismatches > 0 {
        "MISMATCH_REVIEW"
    } else if f.late != "0" && !f.accept_late {
        "LATE_PAYMENT_REVIEW"
    } else if cmp.is_gt() {
        "OVERPAID"
    } else if cmp.is_eq() {
        "EXACT"
    } else if partial {
        "PARTIAL"
    } else {
        "UNMATCHED"
    };
    let ready = f.mismatches == 0
        && f.holds == 0
        && f.pending == "0"
        && (f.late == "0" || f.accept_late)
        && (cmp.is_eq() || cmp.is_gt() && f.accept_overpay || partial && f.accept_partial);
    let chain = if f.observed_holds > 0 || f.holds > 0 {
        "UNKNOWN_OR_CONFLICT_FIXTURE"
    } else if f.observed_pending > 0 || f.pending != "0" {
        "PENDING_FINALITY_FIXTURE"
    } else if f.observed_finalized > 0 || n != "0" || f.late != "0" {
        "FINALIZED_FIXTURE"
    } else if f.failed > 0 {
        "FAILED_FIXTURE"
    } else {
        "NO_FINALIZED_EVIDENCE"
    };
    let business = if f.disputed {
        "DISPUTED"
    } else if f.mismatches > 0
        || f.holds > 0
        || f.late != "0" && !f.accept_late
        || cmp.is_gt() && !f.accept_overpay
    {
        "REVIEW_REQUIRED"
    } else if !ready {
        if f.expired {
            "DEADLINE_PASSED_UNFULFILLED"
        } else {
            "PENDING_CHAIN_OR_AMOUNT"
        }
    } else if f.ledger == "REJECTED_CUSTOMER_ASSERTION" {
        "REVIEW_REQUIRED"
    } else if f.require_ack && f.ledger != "ACKNOWLEDGED_CUSTOMER_ASSERTION" {
        "PENDING_LEDGER_ACK"
    } else if partial {
        "PARTIALLY_FULFILLED_FIXTURE"
    } else {
        "FULFILLED_FIXTURE"
    };
    Ok(Summary {
        chain_state: chain,
        matching_state: matching,
        ledger_state: f.ledger.into(),
        business_state: business,
        finalized_raw: n.clone(),
        pending_raw: f.pending.into(),
        late_raw: f.late.into(),
        remaining_raw: if cmp.is_lt() {
            subtract(f.expected, &n)?
        } else {
            "0".into()
        },
        overpaid_raw: if cmp.is_gt() {
            subtract(&n, f.expected)?
        } else {
            "0".into()
        },
        mismatches: f.mismatches,
        source_holds: f.holds,
        disputed: f.disputed,
        native_chain_verified: false,
        independent_chain_proof: false,
        actual_invoice_settled: false,
        financial_credit_created: false,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn facts<'a>(amount: &'a str) -> Facts<'a> {
        Facts {
            expected: "100",
            finalized: amount,
            pending: "0",
            late: "0",
            observed_finalized: usize::from(amount != "0"),
            observed_pending: 0,
            observed_holds: 0,
            mismatches: 0,
            holds: 0,
            failed: 0,
            expired: false,
            accept_partial: false,
            accept_overpay: false,
            accept_late: false,
            require_ack: true,
            ledger: "MISSING",
            disputed: false,
        }
    }
    #[test]
    fn finality_and_assertions_are_separate() {
        assert_eq!(
            classify(facts("100"))
                .unwrap_or_else(|e| panic!("{e}"))
                .business_state,
            "PENDING_LEDGER_ACK"
        );
        let mut f = facts("0");
        f.ledger = "ACKNOWLEDGED_CUSTOMER_ASSERTION";
        assert_eq!(
            classify(f).unwrap_or_else(|e| panic!("{e}")).business_state,
            "PENDING_CHAIN_OR_AMOUNT"
        );
        let mut f = facts("100");
        f.ledger = "ACKNOWLEDGED_CUSTOMER_ASSERTION";
        let s = classify(f).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.business_state, "FULFILLED_FIXTURE");
        assert!(!s.independent_chain_proof && !s.actual_invoice_settled);
    }
    #[test]
    fn policies_never_override_conflicts_or_disputes() {
        let mut f = facts("101");
        f.accept_overpay = true;
        f.require_ack = false;
        f.holds = 1;
        assert_eq!(
            classify(f).unwrap_or_else(|e| panic!("{e}")).business_state,
            "REVIEW_REQUIRED"
        );
        let mut f = facts("100");
        f.disputed = true;
        assert_eq!(
            classify(f).unwrap_or_else(|e| panic!("{e}")).business_state,
            "DISPUTED"
        );
        let mut f = facts("10");
        f.accept_partial = true;
        f.require_ack = false;
        assert_eq!(
            classify(f).unwrap_or_else(|e| panic!("{e}")).business_state,
            "PARTIALLY_FULFILLED_FIXTURE"
        );
        assert_eq!(
            classify(facts("101"))
                .unwrap_or_else(|e| panic!("{e}"))
                .matching_state,
            "OVERPAID"
        );
    }
    #[test]
    fn exact_wide_amounts_and_late_policy() {
        let mut f = facts("9007199254740993");
        f.expected = "9007199254740995";
        assert_eq!(
            classify(f).unwrap_or_else(|e| panic!("{e}")).remaining_raw,
            "2"
        );
        let mut f = facts("0");
        f.late = "100";
        assert_eq!(
            classify(f).unwrap_or_else(|e| panic!("{e}")).matching_state,
            "LATE_PAYMENT_REVIEW"
        );
        assert!(positive("01").is_err());
        assert!(positive("0").is_err());
        assert!(positive("1e2").is_err());
    }
}
