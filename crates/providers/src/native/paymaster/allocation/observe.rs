//! Read a reviewed paymaster at the same finalized snapshot as its customer
//! account. A code pin is evidence of the reviewed profile, not a provider bill.
use super::*;
use crate::alchemy::Alchemy;
pub struct ReviewedCompanyPaymaster(Value);
impl ReviewedCompanyPaymaster {
    pub fn document(&self) -> Value {
        self.0.clone()
    }
}
fn observe(
    allocation: &GasAllocation,
    owner: &Value,
    code: &Value,
    after: &Value,
    now: u64,
) -> Result<ReviewedCompanyPaymaster> {
    allocation.validate(now)?;
    let epoch = owner["observed_at_epoch"]
        .as_u64()
        .ok_or("owner snapshot time missing")?;
    let position = owner["position"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("owner snapshot position missing")?;
    let code = code.as_str().ok_or("paymaster code unavailable")?;
    let bytes = unhex(code)?;
    if epoch > now
        || now.saturating_sub(epoch) > 60
        || owner["network"] != "base_sepolia"
        || owner["ownership_verified"] != true
        || bytes.is_empty()
        || bytes.len() > 24576
        || crate::digest(&bytes) != allocation.paymaster_code_sha256
        || after["hash"] != owner["block_hash"]
        || usdc::quantity(&after["number"])? != position
    {
        return Err("fresh exact reviewed company paymaster code required");
    }
    Ok(ReviewedCompanyPaymaster(
        json!({"network":"base_sepolia","paymaster":allocation.paymaster,"profile":allocation.paymaster_profile,
        "code_sha256":allocation.paymaster_code_sha256,"position":position,"block_hash":owner["block_hash"],"observed_at_epoch":now,
        "basis":"operator_reviewed_company_native_only_code_at_owner_snapshot","provider_invoice_verified":false,"financial_authorization_granted":false}),
    ))
}
impl Alchemy {
    pub async fn observe_company_paymaster(
        &self,
        allocation: &GasAllocation,
        owned: &OwnedLightAccount,
    ) -> Result<ReviewedCompanyPaymaster> {
        let owner = owned.document();
        allocation.validate(account::clock()?)?;
        let position = owner["position"]
            .as_u64()
            .ok_or("owner snapshot position missing")?;
        let tag = format!("0x{position:x}");
        let code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([allocation.paymaster, tag]),
            )
            .await?;
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([tag, false]),
            )
            .await?;
        observe(allocation, &owner, &code, &after, account::clock()?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_reorg_empty_changed_and_unreviewed_paymaster_code_cannot_become_company_gas_approval()
    {
        let mut allocation = super::super::tests::allocation();
        allocation.paymaster_code_sha256 = crate::digest(&[0x60, 0x00]);
        let owner = json!({"network":"base_sepolia","position":100,"block_hash":format!("0x{}","11".repeat(32)),"observed_at_epoch":1500,"ownership_verified":true});
        let block = json!({"number":"0x64","hash":owner["block_hash"]});
        assert!(observe(&allocation, &owner, &json!("0x6000"), &block, 1560).is_ok());
        assert!(observe(&allocation, &owner, &json!("0x6000"), &block, 1561).is_err());
        for code in [json!("0x"), json!("0x6001"), json!(null)] {
            assert!(observe(&allocation, &owner, &code, &block, 1500).is_err());
        }
        let mut changed = block.clone();
        changed["hash"] = json!(format!("0x{}", "22".repeat(32)));
        assert!(observe(&allocation, &owner, &json!("0x6000"), &changed, 1500).is_err());
        allocation.paymaster_profile = "erc20_customer_charge".into();
        assert!(observe(&allocation, &owner, &json!("0x6000"), &block, 1500).is_err());
    }
}
