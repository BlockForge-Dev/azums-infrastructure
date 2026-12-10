//! Bounded, non-queued financial request admission. Not financial authority.
use super::*;
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Default)]
struct Counts {
    total: [usize; 2],
    tenants: BTreeMap<(Uuid, bool), usize>,
}
pub(crate) struct Limiter(Mutex<Counts>);
impl Limiter {
    fn new() -> Self {
        Self(Mutex::new(Counts::default()))
    }
    pub(crate) fn enter(&self, org: Uuid, recovery: bool) -> Result<Guard<'_>> {
        let mut counts = self.0.lock().map_err(|_| internal())?;
        let lane = usize::from(recovery);
        let limit = if recovery { 32 } else { 64 };
        let tenant = *counts.tenants.get(&(org, recovery)).unwrap_or(&0);
        if tenant >= 8 || counts.total[lane] >= limit {
            return Err(Error(
                StatusCode::TOO_MANY_REQUESTS,
                "workspace request capacity reached; retry the original request later",
            ));
        }
        counts.total[lane] += 1;
        counts.tenants.insert((org, recovery), tenant + 1);
        Ok(Guard {
            limiter: self,
            org,
            recovery,
        })
    }
}
pub(crate) struct Guard<'a> {
    limiter: &'a Limiter,
    org: Uuid,
    recovery: bool,
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if let Ok(mut counts) = self.limiter.0.lock() {
            counts.total[usize::from(self.recovery)] -= 1;
            if let Some(n) = counts.tenants.get_mut(&(self.org, self.recovery)) {
                *n -= 1;
                if *n == 0 {
                    counts.tenants.remove(&(self.org, self.recovery));
                }
            }
        }
    }
}
pub(crate) fn recovery(method: &Method, path: &str) -> bool {
    method == Method::GET
        || matches!(
            path.rsplit('/').next(),
            Some("reconcile" | "observe" | "signing-reconcile")
        )
}
pub(crate) fn enter(org: Uuid, method: &Method, path: &str) -> Result<Guard<'static>> {
    static LIMITER: std::sync::OnceLock<Limiter> = std::sync::OnceLock::new();
    LIMITER
        .get_or_init(Limiter::new)
        .enter(org, recovery(method, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noisy_tenant_cannot_take_other_tenants_or_recovery_capacity() {
        let limiter = Limiter::new();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let mut holds = Vec::new();
        for _ in 0..8 {
            holds.push(
                limiter
                    .enter(a, false)
                    .unwrap_or_else(|_| panic!("available")),
            );
        }
        assert!(matches!(
            limiter.enter(a, false),
            Err(Error(StatusCode::TOO_MANY_REQUESTS, _))
        ));
        assert!(limiter.enter(b, false).is_ok());
        assert!(limiter.enter(a, true).is_ok());
        drop(holds);
        assert!(limiter.enter(a, false).is_ok());
        assert!(
            limiter
                .0
                .lock()
                .unwrap_or_else(|_| panic!("counts"))
                .tenants
                .is_empty()
        );
    }
    #[test]
    fn registry_and_total_work_stay_bounded_and_cancellation_releases_capacity() {
        let limiter = Limiter::new();
        let mut held = Vec::new();
        for _ in 0..64 {
            held.push(
                limiter
                    .enter(Uuid::new_v4(), false)
                    .unwrap_or_else(|_| panic!("available")),
            );
        }
        assert!(limiter.enter(Uuid::new_v4(), false).is_err());
        assert!(limiter.enter(Uuid::new_v4(), true).is_ok());
        drop(held);
        let counts = limiter.0.lock().unwrap_or_else(|_| panic!("counts"));
        assert_eq!(counts.total, [0, 0]);
        assert!(counts.tenants.is_empty());
    }
}
