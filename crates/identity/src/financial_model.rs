//! Exact UTC authorization windows; native balances and costs are not certified.
pub(super) fn expiry(now: i64, template: i64, policy: i64, ttl: i64) -> Option<i64> {
    let day_end = (now.div_euclid(86400) + 1).checked_mul(86400)?;
    let end = template.min(policy).min(now.checked_add(ttl)?).min(day_end);
    (end > now && (1..=300).contains(&ttl)).then_some(end)
}
pub(super) fn terminal(state: &str, signed: bool, dispatched: bool) -> Option<&'static str> {
    match (state, signed, dispatched) {
        ("expired_fixture", false, false) => Some("released"),
        ("chain_finalized_fixture", _, true) => Some("spent_fixture"),
        ("failed_confirmed_fixture", _, true) => Some("released"),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approvals_cannot_cross_the_budget_day_or_policy_deadline() {
        assert_eq!(expiry(86399, 86700, 90000, 300), Some(86400));
        assert_eq!(expiry(86400, 87000, 86410, 300), Some(86410));
        assert_eq!(expiry(10, 15, 40, 300), Some(15));
    }
    #[test]
    fn invalid_expired_and_overflowing_ttls_fail_closed() {
        for ttl in [0, -1, 301, i64::MAX] {
            assert_eq!(expiry(10, 30, 40, ttl), None);
        }
        assert_eq!(expiry(10, 10, 40, 5), None);
        assert_eq!(expiry(10, 30, 10, 5), None);
    }
    #[test]
    fn uncertain_or_signed_expiry_never_releases_budget() {
        for state in [
            "unknown_outcome",
            "action_required_fixture",
            "dispatching_fixture",
            "submitted_fixture",
            "chain_confirmed_fixture",
        ] {
            assert_eq!(terminal(state, true, true), None);
        }
        assert_eq!(terminal("expired_fixture", true, false), None);
        assert_eq!(terminal("expired_fixture", false, true), None);
    }
    #[test]
    fn only_canonical_terminal_evidence_changes_fixture_principal() {
        assert_eq!(terminal("expired_fixture", false, false), Some("released"));
        assert_eq!(
            terminal("chain_finalized_fixture", true, true),
            Some("spent_fixture")
        );
        assert_eq!(
            terminal("failed_confirmed_fixture", true, true),
            Some("released")
        );
        assert_eq!(terminal("chain_finalized_fixture", true, false), None);
    }
}
