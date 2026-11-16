//! Exact fixture currency arithmetic. Never token principal or an approved tariff.
use serde::{Deserialize, Serialize};
pub(super) const METERS: [&str; 9] = [
    "wallet",
    "destination",
    "deposit",
    "checkout",
    "payout",
    "sweep",
    "sponsorship",
    "crosschain",
    "evidence",
];
pub(super) const LIMIT: u128 = 1_000_000_000_000_000_000_000_000;
pub(super) fn amount(s: &str) -> Option<u128> {
    let n = s.parse::<u128>().ok()?;
    (n <= LIMIT && n.to_string() == s).then_some(n)
}
pub(super) fn round(n: u128, d: u128) -> Option<u128> {
    if d == 0 {
        return None;
    }
    n.checked_add(d / 2)?.checked_div(d).filter(|n| *n <= LIMIT)
}
pub(super) fn prorate(base: u128, durations: &[u128], month: u128) -> Option<u128> {
    let elapsed = durations.iter().try_fold(0u128, |a, n| a.checked_add(*n))?;
    if elapsed > month {
        return None;
    }
    round(base.checked_mul(elapsed)?, month)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Policy {
    pub price_version: String,
    pub tax_version: String,
    pub base_minor: String,
    pub quota: i64,
    pub allowance: i64,
    pub discount_bps: u16,
    pub tax_bps: u16,
    pub rates: std::collections::BTreeMap<String, String>,
    pub currency: String,
    pub commercial_approval: bool,
}
pub(super) fn policy(price: &str, tax: &str) -> Option<Policy> {
    let (base, quota, allowance, discount, rates) = match price {
        "sandbox_free_v1" => (0, 100000, 100000, 0, [0; 9]),
        "fixture_standard_v1" => (9900, 10, 2, 500, [0, 0, 0, 15, 25, 30, 5, 50, 0]),
        "fixture_standard_v2" => (14900, 1000, 5, 1000, [0, 0, 0, 20, 40, 45, 7, 70, 0]),
        _ => return None,
    };
    let tax_bps = match tax {
        "fixture_tax_zero_v1" => 0,
        "fixture_tax_750_v1" => 750,
        _ => return None,
    };
    Some(Policy {
        price_version: price.into(),
        tax_version: tax.into(),
        base_minor: base.to_string(),
        quota,
        allowance,
        discount_bps: discount,
        tax_bps,
        rates: METERS
            .iter()
            .zip(rates)
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        currency: "USD".into(),
        commercial_approval: false,
    })
}
pub(super) fn line(gross: u128, discount_bps: u16, tax_bps: u16) -> Option<(u128, u128, u128)> {
    if discount_bps > 10000 || tax_bps > 10000 || gross > LIMIT {
        return None;
    }
    let discount = round(gross.checked_mul(u128::from(discount_bps))?, 10000)?;
    let net = gross.checked_sub(discount)?;
    let tax = round(net.checked_mul(u128::from(tax_bps))?, 10000)?;
    Some((discount, tax, net.checked_add(tax).filter(|n| *n <= LIMIT)?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_half_minor_unit_and_tax_discount_order() {
        assert_eq!(line(101, 500, 750), Some((5, 7, 103)));
        assert_eq!(round(1, 2), Some(1));
        assert_eq!(round(1, 3), Some(0));
    }
    #[test]
    fn rejects_noncanonical_and_overflowing_money() {
        for s in ["01", "-1", "1.0", "1e3", " 1", "1000000000000000000000001"] {
            assert!(amount(s).is_none());
        }
        assert!(round(u128::MAX, 2).is_none());
        assert!(line(LIMIT, 0, 10000).is_none());
    }
    #[test]
    fn immutable_price_versions_and_free_sandbox() {
        let a = policy("fixture_standard_v1", "fixture_tax_zero_v1")
            .unwrap_or_else(|| panic!("fixture"));
        let b = policy("fixture_standard_v2", "fixture_tax_750_v1")
            .unwrap_or_else(|| panic!("fixture"));
        assert_eq!(a.rates["payout"], "25");
        assert_eq!(b.rates["payout"], "40");
        assert!(!a.commercial_approval);
        assert_eq!(
            policy("sandbox_free_v1", "fixture_tax_zero_v1")
                .unwrap_or_else(|| panic!("free"))
                .base_minor,
            "0"
        );
    }
    #[test]
    fn cumulative_proration_does_not_reset_on_early_close() {
        assert_eq!(prorate(9900, &vec![100; 10000], 2592000000), Some(4));
        let fee = 9900;
        let duration = 2592000000;
        assert_eq!(round(fee * 1234567, duration), Some(5));
        assert_eq!(round(fee * 2345678, duration), Some(9));
        assert_eq!(round(9900 * 1296000000, duration), Some(4950));
        assert_eq!(round(14900 * 1296000000, duration), Some(7450));
        assert_eq!(line(4950, 500, 750), Some((248, 353, 5055)));
        assert_eq!(line(7450, 1000, 750), Some((745, 503, 7208)));
        assert_eq!(round(fee * duration, duration), Some(fee));
    }
}
