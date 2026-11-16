//! Case closure is administrative and cannot turn uncertainty into financial fact.
pub(super) fn classification(state: &str, proven: bool) -> &'static str {
    if proven {
        "AUTHORITATIVE_LOCAL_FIXTURE_RESULT"
    } else if matches!(
        state,
        "unknown_outcome"
            | "UNKNOWN"
            | "unknown"
            | "MINT_DISPATCHING"
            | "dispatching_fixture"
            | "IN_TRANSIT"
            | "SOURCE_UNKNOWN"
    ) {
        "UNKNOWN_OR_IN_TRANSIT"
    } else {
        "ACTION_REQUIRED_OR_PENDING"
    }
}
pub(super) fn can_resolve(state: &str, proven: bool) -> bool {
    proven
        && !matches!(
            state,
            "unknown_outcome"
                | "UNKNOWN"
                | "unknown"
                | "IN_TRANSIT"
                | "SOURCE_UNKNOWN"
                | "MINT_DISPATCHING"
                | "dispatching_fixture"
        )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_cannot_be_closed_even_with_a_proposed_positive_flag() {
        for s in [
            "UNKNOWN",
            "unknown_outcome",
            "unknown",
            "IN_TRANSIT",
            "SOURCE_UNKNOWN",
            "MINT_DISPATCHING",
            "dispatching_fixture",
        ] {
            assert!(!can_resolve(s, true));
        }
    }
    #[test]
    fn terminal_names_alone_are_not_evidence() {
        for s in [
            "chain_finalized_fixture",
            "failed_confirmed_fixture",
            "ISSUED",
            "delivered",
            "settled",
        ] {
            assert!(!can_resolve(s, false));
            assert!(can_resolve(s, true));
        }
    }
    #[test]
    fn pending_is_not_confirmed_failure() {
        assert_eq!(
            classification("pending", false),
            "ACTION_REQUIRED_OR_PENDING"
        );
        assert_eq!(
            classification("unknown_outcome", false),
            "UNKNOWN_OR_IN_TRANSIT"
        );
    }
}
