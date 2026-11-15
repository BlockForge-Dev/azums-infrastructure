//! Conservative fee liability, separate from customer principal and actual SOL balances.
pub(super) fn liability(fee: u64, rent: u64) -> Option<u64> {
    fee.checked_add(rent)
}
pub(super) fn terminal(state: &str, signed: bool, dispatched: bool) -> Option<&'static str> {
    match (state, signed, dispatched) {
        ("expired_fixture", false, false) => Some("released"),
        ("chain_finalized_fixture" | "failed_confirmed_fixture", _, true) => Some("spent_fixture"),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn liability_uses_checked_native_units() {
        assert_eq!(liability(5000, 0), Some(5000));
        assert_eq!(liability(u64::MAX, 1), None);
    }
    #[test]
    fn failed_token_execution_still_costs_the_sponsor_fee() {
        assert_eq!(
            terminal("failed_confirmed_fixture", true, true),
            Some("spent_fixture")
        );
    }
    #[test]
    fn unknown_and_signed_expiry_never_recycle_liability() {
        for s in [
            "unknown_outcome",
            "dispatching_fixture",
            "action_required_fixture",
            "submitted_fixture",
            "expired_fixture",
        ] {
            assert_eq!(terminal(s, true, true), None);
        }
        assert_eq!(terminal("expired_fixture", true, false), None);
    }
    #[test]
    fn only_unsigned_no_dispatch_expiry_releases_fee_budget() {
        assert_eq!(terminal("expired_fixture", false, false), Some("released"));
        assert_eq!(
            terminal("chain_finalized_fixture", true, true),
            Some("spent_fixture")
        );
        assert_eq!(terminal("chain_finalized_fixture", true, false), None);
    }
}
