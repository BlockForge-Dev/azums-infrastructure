//! Company fee-key primitive for Devnet only. Atomic admission stays in Rust/PostgreSQL.
//! No customer key, reusable provider permission, budget default or activation here.
use super::*;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::{io::Read, path::Path};
use uuid::Uuid;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganizationAllowance {
    pub organization_id: Uuid,
    pub daily_limit_lamports: String,
    pub per_transfer_limit_lamports: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanyApproval {
    pub approval_id: Uuid,
    pub issued_at_epoch: u64,
    pub expires_at_epoch: u64,
    pub fee_payer: String,
    pub global_daily_limit_lamports: String,
    pub organizations: Vec<OrganizationAllowance>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateSettings {
    purpose: String,
    environment: String,
    network: Network,
    seed_hex: String,
    approval: CompanyApproval,
}
/// Intentionally no Debug, Serialize, Clone or key-export method.
pub struct CompanyFeeSigner {
    key: Ed25519KeyPair,
    approval: CompanyApproval,
}
pub fn lamports(raw: &str) -> Result<u64> {
    let value = raw
        .parse::<u64>()
        .map_err(|_| "exact bounded lamports required")?;
    if value.to_string() != raw {
        return Err("canonical unsigned lamports required");
    }
    Ok(value)
}
impl CompanyApproval {
    pub fn validate(&self, now: u64) -> Result<()> {
        if self.approval_id.is_nil()
            || self.issued_at_epoch > now
            || self.expires_at_epoch <= now
            || self.expires_at_epoch.saturating_sub(self.issued_at_epoch) > 86400
            || self.organizations.is_empty()
            || self.organizations.len() > 100
        {
            return Err("finite current company fee approval required");
        }
        solana_public(&self.fee_payer)?;
        let global = lamports(&self.global_daily_limit_lamports)?;
        if global == 0 || global > 1_000_000_000 {
            return Err("explicit bounded Devnet company budget required");
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut total = 0u64;
        for org in &self.organizations {
            let daily = lamports(&org.daily_limit_lamports)?;
            let per = lamports(&org.per_transfer_limit_lamports)?;
            if org.organization_id.is_nil()
                || !seen.insert(org.organization_id)
                || per == 0
                || per > 1_000_000
                || per > daily
                || daily > global
            {
                return Err("distinct approved organization and bounded fee allocation required");
            }
            total = total
                .checked_add(daily)
                .ok_or("company allocation overflow")?;
        }
        if total > global {
            return Err("company allocations exceed global approval");
        }
        Ok(())
    }
    pub fn allowance(&self, org: Uuid) -> Result<&OrganizationAllowance> {
        self.organizations
            .iter()
            .find(|v| v.organization_id == org)
            .ok_or("organization has no company fee allocation")
    }
    /// Semantic public approval digest, matching the immutable stored document.
    pub fn digest(&self) -> Result<String> {
        Ok(crate::digest(
            &serde_json::to_vec(&self.document()?).map_err(|_| "approval encoding failed")?,
        ))
    }
    pub fn document(&self) -> Result<serde_json::Value> {
        let mut canonical = self.clone();
        canonical.organizations.sort_by_key(|v| v.organization_id);
        serde_json::to_value(canonical).map_err(|_| "approval encoding failed")
    }
}
impl CompanyFeeSigner {
    pub fn load(environment: &str, path: &Path, now: u64) -> Result<Self> {
        crate::test_environment(environment)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "private company fee configuration unavailable")?
            .take(32769)
            .read_to_end(&mut bytes)
            .map_err(|_| "private company fee configuration unavailable")?;
        if bytes.len() > 32768 {
            return Err("bounded private company fee configuration required");
        }
        Self::parse(&bytes, now)
    }
    fn parse(bytes: &[u8], now: u64) -> Result<Self> {
        let config: PrivateSettings = serde_json::from_slice(bytes)
            .map_err(|_| "invalid private company fee configuration")?;
        if config.purpose != "AZUMS_SOLANA_DEVNET_COMPANY_FEES_V1"
            || config.environment != "staging"
            || config.network != Network::SolanaDevnet
            || config.seed_hex.len() != 64
        {
            return Err("purpose-bound Devnet company fee key required");
        }
        config.approval.validate(now)?;
        let seed = unhex(&config.seed_hex)?;
        let key = Ed25519KeyPair::from_seed_unchecked(&seed)
            .map_err(|_| "valid separate company fee key required")?;
        if base58(key.public_key().as_ref()) != config.approval.fee_payer {
            return Err("company approval differs from its fee key");
        }
        Ok(Self {
            key,
            approval: config.approval,
        })
    }
    pub fn approval(&self) -> &CompanyApproval {
        &self.approval
    }
    /// Caller MUST reserve/check global and tenant budgets in the canonical
    /// financial transaction. This primitive never asserts database admission.
    /// It only signs the fixed two-signer SPL transfer after customer proof.
    pub fn sign_exact_after_admission(
        &self,
        org: Uuid,
        plan: &usdc::SolanaUsdcTransfer,
        customer: &[u8],
        reserved_lamports: &str,
        now: u64,
    ) -> Result<Vec<u8>> {
        self.approval.validate(now)?;
        let allowed = self.approval.allowance(org)?;
        let fee = lamports(reserved_lamports)?;
        if fee == 0
            || fee > lamports(&allowed.per_transfer_limit_lamports)?
            || plan.fee_payer() != Some(self.approval.fee_payer.as_str())
        {
            return Err("exact approved company fee intent required");
        }
        plan.verify_customer_signature(customer)?;
        Ok(self.key.sign(&plan.message()?).as_ref().to_vec())
    }
}
#[cfg(test)]
mod tests;
