//! Logical item outcomes. A batch never signs or submits a combined transaction.
use serde::Serialize;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bucket {
    Successful,
    Failed,
    Denied,
    Unknown,
    Pending,
}
pub(super) fn bucket(state: Option<&str>) -> Result<Bucket, &'static str> {
    match state {
        None => Ok(Bucket::Denied),
        Some("chain_finalized_fixture") => Ok(Bucket::Successful),
        Some("failed_confirmed_fixture" | "expired_fixture" | "fee_required_fixture") => {
            Ok(Bucket::Failed)
        }
        Some("unknown_outcome" | "action_required_fixture" | "dispatching_fixture") => {
            Ok(Bucket::Unknown)
        }
        Some(
            "received_fixture"
            | "awaiting_customer_approval"
            | "queued_fixture"
            | "submitted_fixture"
            | "chain_confirmed_fixture",
        ) => Ok(Bucket::Pending),
        _ => Err("unknown payout state cannot establish a batch outcome"),
    }
}
pub(super) fn safe_reprepare(
    state: Option<&str>,
    dispatches: i32,
    signed: bool,
    held: bool,
) -> bool {
    state.is_none() || state == Some("expired_fixture") && dispatches == 0 && !signed && !held
}
#[derive(Default, Debug, Serialize)]
pub(super) struct Counts {
    pub total: u64,
    pub successful: u64,
    pub failed: u64,
    pub denied: u64,
    pub unknown: u64,
    pub pending: u64,
}
impl Counts {
    pub fn include(&mut self, b: Bucket) {
        self.total += 1;
        match b {
            Bucket::Successful => self.successful += 1,
            Bucket::Failed => self.failed += 1,
            Bucket::Denied => self.denied += 1,
            Bucket::Unknown => self.unknown += 1,
            Bucket::Pending => self.pending += 1,
        };
    }
    pub fn state(&self) -> &'static str {
        if self.unknown > 0 {
            "action_required_fixture"
        } else if self.successful == self.total && self.total > 0 {
            "all_successful_fixture"
        } else if self.successful > 0 {
            "partial_success_fixture"
        } else if self.pending > 0 {
            "pending_fixture"
        } else if self.denied == self.total {
            "all_denied_fixture"
        } else {
            "failed_fixture"
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn five_outcomes_partition_logical_items_without_overlap() -> Result<(), &'static str> {
        let mut c = Counts::default();
        for state in [
            Some("chain_finalized_fixture"),
            Some("failed_confirmed_fixture"),
            None,
            Some("unknown_outcome"),
            Some("submitted_fixture"),
        ] {
            c.include(bucket(state)?);
        }
        assert_eq!(c.total, 5);
        assert_eq!(
            (c.successful, c.failed, c.denied, c.unknown, c.pending),
            (1, 1, 1, 1, 1)
        );
        assert_eq!(c.state(), "action_required_fixture");
        Ok(())
    }
    #[test]
    fn signatures_dispatch_and_uncertainty_never_become_retry_permission() {
        for state in [
            "chain_finalized_fixture",
            "failed_confirmed_fixture",
            "unknown_outcome",
            "action_required_fixture",
            "dispatching_fixture",
            "queued_fixture",
            "received_fixture",
            "fee_required_fixture",
        ] {
            assert!(!safe_reprepare(Some(state), 0, false, false));
        }
        assert!(!safe_reprepare(Some("expired_fixture"), 1, false, false));
        assert!(!safe_reprepare(Some("expired_fixture"), 0, true, false));
        assert!(!safe_reprepare(Some("expired_fixture"), 0, false, true));
        assert!(safe_reprepare(Some("expired_fixture"), 0, false, false));
        assert!(safe_reprepare(None, 0, false, false));
    }
    #[test]
    fn pending_and_partial_success_never_claim_whole_batch_success() -> Result<(), &'static str> {
        let mut c = Counts::default();
        c.include(bucket(Some("chain_finalized_fixture"))?);
        assert_eq!(c.state(), "all_successful_fixture");
        c.include(bucket(Some("received_fixture"))?);
        assert_eq!(c.state(), "partial_success_fixture");
        c.include(bucket(Some("action_required_fixture"))?);
        assert_eq!(c.state(), "action_required_fixture");
        Ok(())
    }
    #[test]
    fn unrecognized_states_fail_closed() {
        for state in ["paid", "finalized", "succeeded", "", "chain_confirmed"] {
            assert!(bucket(Some(state)).is_err());
        }
    }
}
