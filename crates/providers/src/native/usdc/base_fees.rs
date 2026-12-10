//! Base L1/operator fee evidence through the fixed OP GasPriceOracle.
//! Quotes are estimates. Legacy EOA transactions cannot cap future L1 charges.
//! Reference: optimism/contracts-bedrock/src/L2/GasPriceOracle.sol (1.6.0).
use super::*;
use crate::balances::add_raw;
pub const ORACLE: &str = "0x420000000000000000000000000000000000000F";
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseFeeQuote {
    unsigned_sha256: String,
    block_number: u64,
    block_hash: String,
    quoted_at_epoch: u64,
    execution_raw: String,
    l1_estimate_raw: String,
    operator_estimate_raw: String,
    total_estimate_raw: String,
    oracle_code_sha256: String,
    estimate_only: bool,
    onchain_total_cap_enforced: bool,
}
/// Constructed only after the original native outcome and block-bound oracle read.
pub struct BaseFeeObservation(Value);
impl BaseFeeObservation {
    pub fn document(&self) -> Value {
        self.0.clone()
    }
}
fn epoch() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "fee quote clock unavailable")?
        .as_secs())
}
fn abi(signature: &str, argument: u64) -> String {
    format!(
        "0x{}{:064x}",
        hex(&keccak(signature.as_bytes())[..4]),
        argument
    )
}
fn abi_word(value: &Value) -> Result<String> {
    let value = value.as_str().ok_or("fee oracle result missing")?;
    if crate::native::unhex(value)?.len() != 32 {
        return Err("one bounded oracle uint256 required");
    }
    azums_base::raw_from_hex(value)
}
fn rpc_units(value: &Value) -> Result<String> {
    let raw = value.as_str().ok_or("exact fee receipt quantity missing")?;
    let digits = raw
        .strip_prefix("0x")
        .ok_or("fee receipt quantity prefix missing")?;
    if digits.is_empty()
        || digits.len() > 64
        || digits.len() > 1 && digits.starts_with('0')
        || !digits.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("canonical bounded fee receipt quantity required");
    }
    azums_base::raw_from_hex(raw)
}
fn execution_fields(gas_price_wei: &str, gas_limit: u64) -> Result<String> {
    let price = gas_price_wei
        .parse::<u128>()
        .map_err(|_| "exact signed gas price required")?;
    Ok(price
        .checked_mul(u128::from(gas_limit))
        .ok_or("execution fee overflow")?
        .to_string())
}
impl BaseFeeQuote {
    pub fn total(&self) -> &str {
        &self.total_estimate_raw
    }
    pub fn validate(&self, plan: &BaseUsdcTransfer, now: u64) -> Result<()> {
        self.validate_original(&plan.unsigned()?, &plan.gas_price_wei, plan.gas_limit, now)
    }
    pub fn validate_cctp(&self, plan: &crate::native::cctp::BaseCctpCall, now: u64) -> Result<()> {
        let fees = plan.fee_terms();
        self.validate_original(&plan.unsigned()?, &fees.gas_price_wei, fees.gas_limit, now)
    }
    pub fn validate_retained_cctp(
        &self,
        original: &crate::native::cctp::RetainedBaseCall,
        now: u64,
    ) -> Result<()> {
        use crate::native::cctp::RetainedBaseCall;
        let fees = match original {
            RetainedBaseCall::Approval { fees, .. } | RetainedBaseCall::Mint { fees, .. } => fees,
            RetainedBaseCall::Burn(burn) => &burn.fees,
        };
        self.validate_original(
            &original.unsigned()?,
            &fees.gas_price_wei,
            fees.gas_limit,
            now,
        )
    }
    fn validate_original(
        &self,
        unsigned: &[u8],
        gas_price: &str,
        gas_limit: u64,
        now: u64,
    ) -> Result<()> {
        if self.unsigned_sha256 != crate::digest(unsigned)
            || self.quoted_at_epoch > now
            || now.saturating_sub(self.quoted_at_epoch) > 60
            || !self.estimate_only
            || self.onchain_total_cap_enforced
            || self.execution_raw != execution_fields(gas_price, gas_limit)?
            || add_raw(
                &add_raw(&self.execution_raw, &self.l1_estimate_raw)?,
                &self.operator_estimate_raw,
            )? != self.total_estimate_raw
            || self.oracle_code_sha256.len() != 64
        {
            return Err("fresh exact Base fee estimate required");
        }
        azums_base::hex(&self.block_hash, 32)?;
        crate::native::unhex(&self.oracle_code_sha256)?;
        Ok(())
    }
    pub fn document(&self) -> Result<Value> {
        serde_json::to_value(self).map_err(|_| "fee quote encoding failed")
    }
}
impl Alchemy {
    /// Independent read of the original native transaction before fee enrichment.
    /// This returns evidence only; persistence and billing authorization are separate.
    pub async fn observe_base_usdc_fee(
        &self,
        plan: &BaseUsdcTransfer,
        signed: &VerifiedTransaction,
    ) -> Result<BaseFeeObservation> {
        let observed = self.observe_base_usdc(plan, signed).await?.document();
        self.enrich_base_original_fee(signed, &plan.gas_price_wei, plan.gas_limit, observed)
            .await
    }
    pub async fn observe_base_cctp_fee(
        &self,
        plan: &crate::native::cctp::BaseCctpCall,
        signed: &VerifiedTransaction,
    ) -> Result<BaseFeeObservation> {
        let observed = self
            .observe_base_cctp_original(plan, signed)
            .await?
            .fee_context()?;
        let fees = plan.fee_terms();
        self.enrich_base_original_fee(signed, &fees.gas_price_wei, fees.gas_limit, observed)
            .await
    }
    async fn enrich_base_original_fee(
        &self,
        signed: &VerifiedTransaction,
        gas_price_wei: &str,
        gas_limit: u64,
        observed: Value,
    ) -> Result<BaseFeeObservation> {
        let receipt = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionReceipt",
                json!([signed.id()]),
            )
            .await?;
        let block_hash = text(&observed, "block_hash")?;
        if !text(&receipt, "transactionHash")?.eq_ignore_ascii_case(signed.id())
            || !text(&receipt, "blockHash")?.eq_ignore_ascii_case(block_hash)
            || observed["position"] != quantity(&receipt["blockNumber"])?
            || match observed["execution_outcome"].as_str() {
                Some("succeeded") => quantity(&receipt["status"])? != 1,
                Some("failed") => quantity(&receipt["status"])? != 0,
                _ => true,
            }
        {
            return Err("fee receipt differs from original native outcome");
        }
        let gas = quantity(&receipt["gasUsed"])?;
        let price = quantity(&receipt["effectiveGasPrice"])?;
        let status = quantity(&receipt["status"])?;
        if price.to_string() != gas_price_wei
            || observed["position"] != quantity(&receipt["blockNumber"])?
            || status
                != if observed["execution_outcome"] == "succeeded" {
                    1
                } else {
                    0
                }
        {
            return Err("fee receipt economic context changed");
        }
        if price.to_string() != gas_price_wei || gas > gas_limit {
            return Err("fee receipt differs from the original gas authorization");
        }
        let execution = u128::from(gas)
            .checked_mul(u128::from(price))
            .ok_or("execution fee overflow")?
            .to_string();
        if observed["network_fee"]["execution_raw"] != execution {
            return Err("execution fee changed during enrichment");
        }
        let fees = self
            .complete_base_fee(&receipt, block_hash, &execution)
            .await?;
        let block_number = quantity(&receipt["blockNumber"])?;
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([format!("0x{block_number:x}"), false]),
            )
            .await?;
        same_hash(&after, block_hash)?;
        Ok(BaseFeeObservation(
            json!({"network":"base_sepolia","transaction_id":signed.id(),"block_hash":block_hash,"block_number":block_number,"network_fee":fees,"evidence_sha256":crate::digest(json!({"receipt":receipt,"native_outcome":observed,"fee":fees}).to_string().as_bytes()),"independent_finality_certified":false,"billing_collection_authorized":false}),
        ))
    }
    async fn fee_oracle_code(&self, block: &Value) -> Result<String> {
        let code = self
            .read(Network::BaseSepolia, "eth_getCode", json!([ORACLE, block]))
            .await?;
        let bytes = unhex(code.as_str().ok_or("fee oracle code missing")?)?;
        if bytes.is_empty() || bytes.len() > 65536 {
            return Err("bounded deployed fee oracle required");
        }
        Ok(crate::digest(&bytes))
    }
    async fn fee_call(&self, signature: &str, argument: u64, block: &Value) -> Result<String> {
        let value = self
            .read(
                Network::BaseSepolia,
                "eth_call",
                json!([{"to":ORACLE,"data":abi(signature,argument)},block]),
            )
            .await?;
        abi_word(&value)
    }
    pub async fn quote_base_usdc_fees(&self, plan: &BaseUsdcTransfer) -> Result<BaseFeeQuote> {
        self.quote_base_original_fees(&plan.unsigned()?, &plan.gas_price_wei, plan.gas_limit)
            .await
    }
    pub async fn quote_base_cctp_fees(
        &self,
        plan: &crate::native::cctp::BaseCctpCall,
    ) -> Result<BaseFeeQuote> {
        let fees = plan.fee_terms();
        self.quote_base_original_fees(&plan.unsigned()?, &fees.gas_price_wei, fees.gas_limit)
            .await
    }
    async fn quote_base_original_fees(
        &self,
        unsigned: &[u8],
        gas_price: &str,
        gas_limit: u64,
    ) -> Result<BaseFeeQuote> {
        let observed_at = epoch()?;
        self.verify_network(Network::BaseSepolia).await?;
        self.verify_network(Network::BaseSepolia).await?;
        let head = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!(["latest", false]),
            )
            .await?;
        let number = quantity(&head["number"])?;
        let hash = text(&head, "hash")?.to_owned();
        azums_base::hex(&hash, 32)?;
        let block = json!({"blockHash":hash,"requireCanonical":true});
        let code = self.fee_oracle_code(&block).await?;
        let l1 = self
            .fee_call(
                "getL1FeeUpperBound(uint256)",
                u64::try_from(unsigned.len()).map_err(|_| "bounded unsigned size required")?,
                &block,
            )
            .await?;
        let operator = self
            .fee_call("getOperatorFee(uint256)", gas_limit, &block)
            .await?;
        let execution = execution_fields(gas_price, gas_limit)?;
        let total = add_raw(&add_raw(&execution, &l1)?, &operator)?;
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([head["number"], false]),
            )
            .await?;
        same_hash(&after, &hash)?;
        let result = BaseFeeQuote {
            unsigned_sha256: crate::digest(unsigned),
            block_number: number,
            block_hash: hash,
            quoted_at_epoch: observed_at,
            execution_raw: execution,
            l1_estimate_raw: l1,
            operator_estimate_raw: operator,
            total_estimate_raw: total,
            oracle_code_sha256: code,
            estimate_only: true,
            onchain_total_cap_enforced: false,
        };
        result.validate_original(unsigned, gas_price, gas_limit, epoch()?)?;
        Ok(result)
    }
    /// Called only after native receipt/signature/finalized-block validation.
    /// Missing L1 data or unknown refund semantics remain explicitly incomplete.
    pub(super) async fn complete_base_fee(
        &self,
        receipt: &Value,
        block_hash: &str,
        execution_raw: &str,
    ) -> Result<Value> {
        let l1 = rpc_units(&receipt["l1Fee"])?;
        if receipt
            .get("opGasRefund")
            .is_some_and(|v| !v.is_null() && v.as_str() != Some("0x0"))
        {
            return Err("fee refund semantics require review");
        }
        let block = json!({"blockHash":block_hash,"requireCanonical":true});
        let code = self.fee_oracle_code(&block).await?;
        let operator = self
            .fee_call(
                "getOperatorFee(uint256)",
                quantity(&receipt["gasUsed"])?,
                &block,
            )
            .await?;
        let total = add_raw(&add_raw(execution_raw, &l1)?, &operator)?;
        Ok(
            json!({"unit":"wei","execution_raw":execution_raw,"l1_raw":l1,"operator_raw":operator,"total_raw":total,"complete":true,"basis":"provider_receipt_and_block_bound_gas_price_oracle","oracle_code_sha256":code}),
        )
    }
}
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key].as_str().ok_or("fee block field missing")
}
fn same_hash(value: &Value, expected: &str) -> Result<()> {
    if !text(value, "hash")?.eq_ignore_ascii_case(expected) {
        return Err("fee block observation changed");
    }
    Ok(())
}
#[cfg(test)]
mod tests;
