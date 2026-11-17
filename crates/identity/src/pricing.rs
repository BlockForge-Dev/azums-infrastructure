//! Founder proposal in exact USD minor units. Publication does not authorize charges.
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PricingPlan {
    pub id: String,
    pub name: String,
    pub monthly_minor: Option<String>,
    pub annual_minor: Option<String>,
    pub monthly_completed_operations: Option<u64>,
    pub monthly_active_wallets: Option<u64>,
    pub team_seats: Option<u16>,
    pub testnet_only: bool,
    pub operation_overage_minor: Option<String>,
    pub active_wallet_overage_minor: Option<String>,
    pub cctp_surcharge_minor: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PricingCatalog {
    pub version: String,
    pub status: String,
    pub currency: String,
    pub minor_units: u8,
    pub production_purchases_enabled: bool,
    pub founder_approved: bool,
    pub cost_validated: bool,
    pub provider_approved: bool,
    pub plans: Vec<PricingPlan>,
    pub terms: serde_json::Value,
}
pub fn catalog() -> Result<PricingCatalog, &'static str> {
    let catalog: PricingCatalog =
        serde_json::from_str(include_str!("../config/pricing-proposed-v1.json"))
            .map_err(|_| "invalid proposed pricing configuration")?;
    if catalog.status != "proposed"
        || catalog.currency != "USD"
        || catalog.minor_units != 2
        || catalog.production_purchases_enabled
        || catalog.founder_approved
        || catalog.cost_validated
        || catalog.provider_approved
    {
        return Err("production pricing remains unapproved");
    }
    let mut ids = std::collections::BTreeSet::new();
    for p in &catalog.plans {
        if !ids.insert(&p.id) {
            return Err("duplicate pricing plan");
        }
        for raw in [
            &p.monthly_minor,
            &p.annual_minor,
            &p.operation_overage_minor,
            &p.active_wallet_overage_minor,
            &p.cctp_surcharge_minor,
        ]
        .into_iter()
        .flatten()
        {
            let n = raw
                .parse::<u64>()
                .map_err(|_| "exact bounded USD cents required")?;
            if n.to_string() != *raw {
                return Err("canonical USD cents required");
            }
        }
    }
    Ok(catalog)
}
/// A completed CCTP workflow is already in the operation count, plus its surcharge.
/// Usage estimates never authorize collection; internal legs cannot be separate units.
pub fn estimated_additional_minor(
    plan: &PricingPlan,
    completed_operations: u64,
    active_wallets: u64,
    cctp_workflows: u64,
) -> Result<u64, &'static str> {
    if cctp_workflows > completed_operations {
        return Err("CCTP workflows must be included in completed operations");
    }
    let rate = |v: &Option<String>| {
        v.as_ref()
            .ok_or("no usage tariff for this plan")?
            .parse::<u64>()
            .map_err(|_| "invalid tariff")
    };
    let units = [
        (
            completed_operations.saturating_sub(
                plan.monthly_completed_operations
                    .ok_or("operation allowance unavailable")?,
            ),
            rate(&plan.operation_overage_minor)?,
        ),
        (
            active_wallets.saturating_sub(
                plan.monthly_active_wallets
                    .ok_or("wallet allowance unavailable")?,
            ),
            rate(&plan.active_wallet_overage_minor)?,
        ),
        (cctp_workflows, rate(&plan.cctp_surcharge_minor)?),
    ];
    units.into_iter().try_fold(0u64, |sum, (units, price)| {
        sum.checked_add(units.checked_mul(price).ok_or("usage estimate overflow")?)
            .ok_or("usage estimate overflow")
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workflow_is_one_operation_plus_surcharge_and_overflow_fails_closed() {
        let c = catalog().unwrap_or_else(|_| panic!("catalog invalid"));
        let p = c
            .plans
            .iter()
            .find(|p| p.id == "launch")
            .unwrap_or_else(|| panic!("launch missing"));
        assert_eq!(estimated_additional_minor(p, 500, 1000, 1), Ok(35));
        assert_eq!(estimated_additional_minor(p, 501, 1001, 1), Ok(47));
        assert!(estimated_additional_minor(p, 0, 0, 1).is_err());
        assert!(estimated_additional_minor(p, u64::MAX, u64::MAX, 0).is_err());
        assert!(!c.production_purchases_enabled);
    }
}
