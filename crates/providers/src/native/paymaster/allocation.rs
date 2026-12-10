//! Finite operator budgets, separate from provider coverage and customer authority.
use super::*;
use std::{collections::BTreeSet, io::Read, path::Path};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TenantGasAllocation {
    pub organization_id: Uuid,
    pub daily_limit_wei: String,
    pub per_operation_limit_wei: String,
    pub daily_quote_requests: u32,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GasAllocation {
    pub purpose: String,
    pub environment: String,
    pub approval_id: Uuid,
    pub provider_approval_id: Uuid,
    pub provider_approval_sha256: String,
    pub paymaster: String,
    pub paymaster_profile: String,
    pub paymaster_code_sha256: String,
    pub issued_at_epoch: u64,
    pub expires_at_epoch: u64,
    pub global_daily_limit_wei: String,
    pub global_daily_quote_requests: u32,
    pub allocations: Vec<TenantGasAllocation>,
}
impl GasAllocation {
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        crate::test_environment(environment)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "Base gas allocation unavailable")?
            .take(131073)
            .read_to_end(&mut bytes)
            .map_err(|_| "Base gas allocation unreadable")?;
        if bytes.len() > 131072 {
            return Err("Base gas allocation exceeds bound");
        }
        let approval: Self =
            serde_json::from_slice(&bytes).map_err(|_| "invalid Base gas allocation")?;
        approval.validate(account::clock()?)?;
        Ok(approval)
    }
    pub fn validate(&self, now: u64) -> Result<()> {
        if self.purpose != "azums_base_testnet_paymaster_allocation"
            || self.environment != "staging"
            || self.approval_id.is_nil()
            || self.provider_approval_id.is_nil()
            || self.issued_at_epoch > now
            || self.expires_at_epoch <= now
            || self.expires_at_epoch.saturating_sub(self.issued_at_epoch) > 86400
            || self.allocations.is_empty()
            || self.allocations.len() > 1000
            || !(1..=10000).contains(&self.global_daily_quote_requests)
            || self.provider_approval_sha256.len() != 64
            || self.paymaster_profile != "alchemy_v07_company_native_only"
            || self.paymaster_code_sha256.len() != 64
            || self.paymaster_code_sha256.bytes().all(|v| v == b'0')
            || !self
                .paymaster_code_sha256
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
            || !self
                .provider_approval_sha256
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        {
            return Err("finite explicit staging Base gas allocation required");
        }
        evm_address(&self.paymaster)?;
        let global = exact(
            &self.global_daily_limit_wei,
            1_000_000_000_000_000_000,
            false,
        )?;
        let mut tenants = BTreeSet::new();
        for tenant in &self.allocations {
            let daily = exact(&tenant.daily_limit_wei, global, false)?;
            exact(
                &tenant.per_operation_limit_wei,
                daily.min(200_000_000_000_000_000),
                false,
            )?;
            if tenant.organization_id.is_nil()
                || !tenants.insert(tenant.organization_id)
                || tenant.daily_quote_requests == 0
                || tenant.daily_quote_requests > self.global_daily_quote_requests
            {
                return Err("unique bounded tenant Base gas allocation required");
            }
        }
        Ok(())
    }
    pub fn tenant(&self, org: Uuid, now: u64) -> Result<&TenantGasAllocation> {
        self.validate(now)?;
        self.allocations
            .iter()
            .find(|a| a.organization_id == org)
            .ok_or("workspace has no approved Base gas allocation")
    }
    pub fn document(&self) -> Result<String> {
        serde_json::to_string(self).map_err(|_| "Base allocation encoding failed")
    }
    pub fn digest(&self) -> Result<String> {
        Ok(crate::digest(self.document()?.as_bytes()))
    }
    /// A reviewed company-paid profile, not authorization to charge the
    /// customer's tokens. Extended ERC-20 charge payloads are excluded.
    pub fn validate_company_operation(
        &self,
        operation: &SponsoredUsdcOperation,
        now: u64,
    ) -> Result<()> {
        self.validate(now)?;
        operation.validate()?;
        let data = unhex(&operation.paymaster_data_hex)?;
        if !operation.paymaster.eq_ignore_ascii_case(&self.paymaster)
            || data.len() != 97
            || !matches!(data[96], 27 | 28)
            || data[32..64].iter().all(|v| *v == 0)
            || data[64..96].iter().all(|v| *v == 0)
        {
            return Err("reviewed company-only Alchemy paymaster payload required");
        }
        Ok(())
    }
}

mod observe;
pub use observe::ReviewedCompanyPaymaster;

#[cfg(test)]
pub(super) mod tests;
