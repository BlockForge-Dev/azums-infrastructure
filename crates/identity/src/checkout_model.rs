//! Exact fixture order arithmetic. No fiat quote, balance credit or settlement.
use serde::Serialize;

pub(super) fn same_token(network: &str, left: &str, right: &str) -> bool {
    if network == "base-mainnet" {
        left.eq_ignore_ascii_case(right)
    } else {
        left == right
    }
}

fn canonical(v: &str) -> Result<(), &'static str> {
    if v.is_empty()
        || v.len() > 90
        || !v.bytes().all(|b| b.is_ascii_digit())
        || v.len() > 1 && v.starts_with('0')
    {
        return Err("canonical bounded decimal raw units required");
    }
    Ok(())
}
fn cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}
pub(super) fn add(a: &str, b: &str) -> Result<String, &'static str> {
    canonical(a)?;
    canonical(b)?;
    let mut out = vec![];
    let mut aa = a.bytes().rev();
    let mut bb = b.bytes().rev();
    let mut carry = 0;
    loop {
        let x = aa.next();
        let y = bb.next();
        if x.is_none() && y.is_none() && carry == 0 {
            break;
        }
        let n = x.map_or(0, |v| v - b'0') + y.map_or(0, |v| v - b'0') + carry;
        out.push(b'0' + n % 10);
        carry = n / 10;
    }
    out.reverse();
    String::from_utf8(out).map_err(|_| "decimal encoding failed")
}
pub(super) fn subtract(a: &str, b: &str) -> Result<String, &'static str> {
    canonical(a)?;
    canonical(b)?;
    if cmp(a, b).is_lt() {
        return Err("negative raw difference");
    }
    let mut bb = b.bytes().rev();
    let mut borrow = 0i16;
    let mut out = vec![];
    for x in a.bytes().rev() {
        let mut n = i16::from(x - b'0') - borrow - i16::from(bb.next().map_or(0, |v| v - b'0'));
        borrow = if n < 0 {
            n += 10;
            1
        } else {
            0
        };
        out.push(b'0' + u8::try_from(n).map_err(|_| "decimal subtraction failed")?);
    }
    while out.len() > 1 && out.last() == Some(&b'0') {
        out.pop();
    }
    out.reverse();
    String::from_utf8(out).map_err(|_| "decimal encoding failed")
}
pub(super) struct Facts<'a> {
    pub expected: &'a str,
    pub finalized: &'a str,
    pub pending: &'a str,
    pub late: &'a str,
    pub wrong_asset: u64,
    pub conflicts: u64,
    pub source_holds: u64,
    pub expired: bool,
}
#[derive(Serialize, Debug, PartialEq, Eq)]
pub(super) struct Summary {
    pub state: &'static str,
    pub finalized_on_time_raw: String,
    pub pending_on_time_raw: String,
    pub late_observed_raw: String,
    pub remaining_raw: String,
    pub overpaid_raw: String,
    pub wrong_asset_movements: u64,
    pub conflicting_movements: u64,
    pub source_holds: u64,
    pub link_expired: bool,
    pub review_required: bool,
    pub financial_credit_created: bool,
    pub actual_deposit_verified: bool,
    pub merchant_invoice_settled: bool,
}
pub(super) fn classify(f: Facts<'_>) -> Result<Summary, &'static str> {
    for a in [f.expected, f.finalized, f.pending, f.late] {
        canonical(a)?;
    }
    if f.expected == "0" {
        return Err("positive expected amount required");
    }
    let comparison = cmp(f.finalized, f.expected);
    let over = if comparison.is_gt() {
        subtract(f.finalized, f.expected)?
    } else {
        "0".into()
    };
    let remaining = if comparison.is_lt() {
        subtract(f.expected, f.finalized)?
    } else {
        "0".into()
    };
    let state = if f.conflicts > 0 || f.source_holds > 0 {
        "review_fixture"
    } else if comparison.is_gt() {
        "overpaid_fixture"
    } else if comparison.is_eq() {
        "paid_fixture"
    } else if f.pending != "0" {
        "pending_finality_fixture"
    } else if f.late != "0" {
        "late_payment_fixture"
    } else if f.wrong_asset > 0 {
        "wrong_asset_fixture"
    } else if f.finalized != "0" {
        "partially_paid_fixture"
    } else if f.expired {
        "expired_fixture"
    } else {
        "awaiting_payment_fixture"
    };
    Ok(Summary {
        state,
        finalized_on_time_raw: f.finalized.into(),
        pending_on_time_raw: f.pending.into(),
        late_observed_raw: f.late.into(),
        remaining_raw: remaining,
        review_required: f.conflicts > 0
            || f.source_holds > 0
            || f.late != "0"
            || f.wrong_asset > 0
            || over != "0"
            || (f.expired && f.finalized != "0" && comparison.is_lt()),
        overpaid_raw: over,
        wrong_asset_movements: f.wrong_asset,
        conflicting_movements: f.conflicts,
        source_holds: f.source_holds,
        link_expired: f.expired,
        financial_credit_created: false,
        actual_deposit_verified: false,
        merchant_invoice_settled: false,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn f<'a>(finalized: &'a str, pending: &'a str, late: &'a str) -> Facts<'a> {
        Facts {
            expected: "1000000",
            finalized,
            pending,
            late,
            wrong_asset: 0,
            conflicts: 0,
            source_holds: 0,
            expired: false,
        }
    }
    #[test]
    fn exact_addition_and_difference_above_uint256() {
        let max = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
        let twice = add(max, max).unwrap_or_default();
        assert_eq!(
            twice,
            "231584178474632390847141970017375815706539969331281128078915168015826259279870"
        );
        assert_eq!(subtract(&twice, max).unwrap_or_default(), max);
        assert_eq!(
            add("9007199254740993", "2").unwrap_or_default(),
            "9007199254740995"
        );
        for bad in ["01", "1.0", "1e6", "-1", ""] {
            assert!(add(bad, "0").is_err());
        }
    }
    #[test]
    fn partial_exact_over_and_pending_finality_are_distinct() {
        assert_eq!(
            classify(f("0", "0", "0"))
                .unwrap_or_else(|e| panic!("{e}"))
                .state,
            "awaiting_payment_fixture"
        );
        let partial = classify(f("400000", "0", "0")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(partial.state, "partially_paid_fixture");
        assert_eq!(partial.remaining_raw, "600000");
        assert_eq!(
            classify(f("1000000", "0", "0"))
                .unwrap_or_else(|e| panic!("{e}"))
                .state,
            "paid_fixture"
        );
        let excess = classify(f("1000001", "0", "0")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(excess.state, "overpaid_fixture");
        assert_eq!(excess.overpaid_raw, "1");
        assert!(excess.review_required);
        assert_eq!(
            classify(f("1", "999999", "0"))
                .unwrap_or_else(|e| panic!("{e}"))
                .state,
            "pending_finality_fixture"
        );
    }
    #[test]
    fn expiry_does_not_erase_late_or_pending_funds() {
        let mut partial = f("400000", "0", "0");
        partial.expired = true;
        let retained = classify(partial).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(retained.state, "partially_paid_fixture");
        assert_eq!(retained.remaining_raw, "600000");
        assert!(retained.review_required);
        let mut facts = f("0", "0", "0");
        facts.expired = true;
        assert_eq!(
            classify(facts).unwrap_or_else(|e| panic!("{e}")).state,
            "expired_fixture"
        );
        let mut facts = f("0", "0", "1000000");
        facts.expired = true;
        let s = classify(facts).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.state, "late_payment_fixture");
        assert_eq!(s.remaining_raw, "1000000");
        assert!(s.review_required);
        let mut facts = f("0", "1000000", "0");
        facts.expired = true;
        let s = classify(facts).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.state, "pending_finality_fixture");
        assert!(s.link_expired);
    }
    #[test]
    fn wrong_assets_conflicts_and_source_holds_never_mark_paid() {
        assert!(same_token("base-mainnet", "0xAbCd", "0xabcd"));
        assert!(!same_token("solana-mainnet", "AbCd", "abcd"));
        let mut facts = f("0", "0", "0");
        facts.wrong_asset = 1;
        assert_eq!(
            classify(facts).unwrap_or_else(|e| panic!("{e}")).state,
            "wrong_asset_fixture"
        );
        for conflict in [true, false] {
            let mut facts = f("1000000", "0", "0");
            if conflict {
                facts.conflicts = 1
            } else {
                facts.source_holds = 1
            };
            let s = classify(facts).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(s.state, "review_fixture");
            assert!(s.review_required);
            assert!(
                !s.financial_credit_created
                    && !s.actual_deposit_verified
                    && !s.merchant_invoice_settled
            );
        }
    }
}
