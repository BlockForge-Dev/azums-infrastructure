//! Genuine read-only Base preparation; no signing, approval or broadcasting.
use super::base::{address_word, exact_units};
use super::*;
use crate::native::usdc::BaseFeeQuote;

/// A fresh network-verified preparation, never deserialized from customer JSON.
pub struct PreparedBaseCall {
    call: BaseCctpCall,
    fee_quote: BaseFeeQuote,
    balances: Value,
    observed_at: u64,
}
impl PreparedBaseCall {
    pub fn original_call(&self) -> &BaseCctpCall {
        &self.call
    }
    pub fn fee_quote(&self) -> &BaseFeeQuote {
        &self.fee_quote
    }
    pub fn balances(&self) -> &Value {
        &self.balances
    }
    pub fn validate(&self, now: u64) -> Result<()> {
        if now < self.observed_at || now - self.observed_at > 60 {
            return Err("Base CCTP preparation expired");
        }
        self.fee_quote.validate_cctp(&self.call, now)
    }
    pub fn document(&self) -> Result<Value> {
        let mut doc = self.call.document()?;
        doc["fee_quote"] = self.fee_quote.document()?;
        doc["observed_at_epoch"] = json!(self.observed_at);
        doc["financial_admission_authorized"] = json!(false);
        Ok(doc)
    }
}
fn ge(left: &str, right: &str) -> Result<bool> {
    crate::balances::add_raw(left, "0")?;
    crate::balances::add_raw(right, "0")?;
    Ok(left.len() > right.len() || left.len() == right.len() && left >= right)
}
fn asset<'a>(balances: &'a Value, symbol: &str) -> Result<&'a str> {
    let assets = balances["assets"]
        .as_array()
        .ok_or("CCTP source balances missing")?;
    let rows: Vec<_> = assets.iter().filter(|a| a["symbol"] == symbol).collect();
    if rows.len() != 1 {
        return Err("one exact CCTP source asset balance required");
    }
    rows[0]["raw"]
        .as_str()
        .ok_or("CCTP source integer balance missing")
}
fn placeholder_fees() -> BaseCctpFees {
    BaseCctpFees {
        nonce: 0,
        gas_price_wei: "1".into(),
        gas_limit: 21000,
    }
}
impl Alchemy {
    async fn cctp_word(&self, contract: &str, signature: &str, arguments: &[u8]) -> Result<Value> {
        let data = [
            keccak(signature.as_bytes())[..4].to_vec(),
            arguments.to_vec(),
        ]
        .concat();
        self.read(
            Network::BaseSepolia,
            "eth_call",
            json!([{"to":contract,"data":format!("0x{}",hex(&data))},"finalized"]),
        )
        .await
    }
    async fn prepare_base_cctp_call(
        &self,
        mut call: BaseCctpCall,
        principal: &str,
        observed_at: u64,
    ) -> Result<PreparedBaseCall> {
        self.verify_network(Network::BaseSepolia).await?;
        let sender = call.sender_address();
        let sender_code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([sender, "finalized"]),
            )
            .await?;
        if !unhex(
            sender_code
                .as_str()
                .ok_or("CCTP source code identity missing")?,
        )?
        .is_empty()
        {
            return Err("customer EOA required; smart-account CCTP is a separate workflow");
        }
        if word32(
            &self
                .cctp_word(crate::balances::BASE_USDC, "decimals()", &[])
                .await?,
        )? != 6
        {
            return Err("official CCTP USDC decimals differ");
        }
        let nonce = quantity(
            &self
                .read(
                    Network::BaseSepolia,
                    "eth_getTransactionCount",
                    json!([sender, "pending"]),
                )
                .await?,
        )?;
        let price = quantity(
            &self
                .read(Network::BaseSepolia, "eth_gasPrice", json!([]))
                .await?,
        )?;
        let data = format!("0x{}", hex(&call.calldata()?));
        let gas = quantity(
            &self
                .read(
                    Network::BaseSepolia,
                    "eth_estimateGas",
                    json!([{"from":sender,"to":call.target(),"value":"0x0","data":data}]),
                )
                .await?,
        )?;
        let limit = gas
            .checked_add(gas.div_ceil(5))
            .ok_or("CCTP gas estimate overflow")?
            .max(21000);
        call = call.with_fee_terms(BaseCctpFees {
            nonce,
            gas_price_wei: price.to_string(),
            gas_limit: limit,
        })?;
        call.unsigned()?;
        let fee_quote = self.quote_base_cctp_fees(&call).await?;
        let balances = self
            .wallet_balances(Network::BaseSepolia, call.sender_address())
            .await?;
        if !ge(asset(&balances, "USDC")?, principal)?
            || !ge(asset(&balances, "ETH")?, fee_quote.total())?
        {
            return Err("genuine source balances do not cover CCTP principal and fee estimate");
        }
        let prepared = PreparedBaseCall {
            call,
            fee_quote,
            balances,
            observed_at,
        };
        prepared.validate(epoch()?)?;
        Ok(prepared)
    }
    /// Exact finite allowance/revocation. A successful approval is not payment.
    pub async fn prepare_base_cctp_approval(
        &self,
        sender: &str,
        amount_raw: &str,
    ) -> Result<PreparedBaseCall> {
        let observed_at = epoch()?;
        let call = BaseCctpCall::approval(sender, amount_raw, placeholder_fees())?;
        self.prepare_base_cctp_call(call, "0", observed_at).await
    }
    /// An approval must actually be finalized before a burn can be estimated.
    /// No guessed gas limit or assumed allowance can produce a ready burn.
    pub async fn prepare_base_cctp_burn(&self, intent: &BaseCctpBurn) -> Result<PreparedBaseCall> {
        let observed_at = epoch()?;
        let mut burn = intent.clone();
        burn.fees = placeholder_fees();
        let call = burn.call()?;
        self.verify_network(Network::BaseSepolia).await?;
        let allowance_args = [address_word(&burn.sender)?, address_word(BASE_MESSENGER)?].concat();
        let allowance = rpc_word(
            &self
                .cctp_word(
                    crate::balances::BASE_USDC,
                    "allowance(address,address)",
                    &allowance_args,
                )
                .await?,
        )?;
        let amount = exact_units(&burn.amount_raw, false)?;
        if !ge(
            &azums_base::raw_from_hex(&format!("0x{}", hex(&allowance)))?,
            &amount.to_string(),
        )? {
            return Err("finalized USDC allowance is required before preparing a burn");
        }
        let minimum = rpc_word(
            &self
                .cctp_word(
                    BASE_MESSENGER,
                    "getMinFeeAmount(uint256)",
                    &super::base::uint_word(amount),
                )
                .await?,
        )?;
        if !ge(
            &burn.max_protocol_fee_raw,
            &azums_base::raw_from_hex(&format!("0x{}", hex(&minimum)))?,
        )? {
            return Err("approved maximum CCTP protocol fee is below the current minimum");
        }
        self.prepare_base_cctp_call(call, &burn.amount_raw, observed_at)
            .await
    }
    pub async fn prepare_base_cctp_mint(
        &self,
        sender: &str,
        verified: &VerifiedAttestation,
    ) -> Result<PreparedBaseCall> {
        let observed_at = epoch()?;
        evm_address(sender)?;
        if verified.message.destination != Network::BaseSepolia {
            return Err("verified Base destination required");
        }
        let destination = self.base_cctp_attesters().await?;
        let bound = BoundMessage {
            message: verified.message.clone(),
            emitted_sha256: verified.emitted_sha256.clone(),
        };
        destination.verify(&bound, &verified.attestation, epoch()?)?;
        let nonce = self
            .cctp_word(
                BASE_TRANSMITTER,
                "usedNonces(bytes32)",
                &verified.message.raw[12..44],
            )
            .await?;
        if word32(&nonce)? != 0 {
            return Err("CCTP destination nonce is consumed; reconcile its original mint");
        }
        let call = BaseCctpCall::mint(sender, verified, placeholder_fees())?;
        self.prepare_base_cctp_call(call, "0", observed_at).await
    }
}

impl Alchemy {
    /// Recheck only the customer's frozen mint bytes. A fresh observation never
    /// changes its nonce, gas fields, message, attestation or customer signature.
    pub async fn prepare_original_base_cctp_mint(
        &self,
        original: &RetainedBaseCall,
        source: &SourceBurn,
    ) -> Result<PreparedBaseCall> {
        let observed_at = epoch()?;
        let destination = self.base_cctp_attesters().await?;
        let verified = original.verify_original_mint_attestation(source, &destination, epoch()?)?;
        let call = original.original_call()?;
        let sender = call.sender_address();
        let code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([sender, "finalized"]),
            )
            .await?;
        if !unhex(
            code.as_str()
                .ok_or("original mint caller code identity missing")?,
        )?
        .is_empty()
        {
            return Err("original mint requires its exact customer EOA");
        }
        let nonce = quantity(
            &self
                .read(
                    Network::BaseSepolia,
                    "eth_getTransactionCount",
                    json!([sender, "pending"]),
                )
                .await?,
        )?;
        if nonce != call.fee_terms().nonce {
            return Err("original mint nonce changed; reconcile the signed original");
        }
        if word32(
            &self
                .cctp_word(
                    BASE_TRANSMITTER,
                    "usedNonces(bytes32)",
                    &verified.message()[12..44],
                )
                .await?,
        )? != 0
        {
            return Err("original attested nonce is already consumed; reconcile its mint");
        }
        let gas_price = call
            .fee_terms()
            .gas_price_wei
            .parse::<u128>()
            .map_err(|_| "bounded original gas price required")?;
        let estimated=quantity(&self.read(Network::BaseSepolia,"eth_estimateGas",json!([{"from":sender,"to":call.target(),"value":"0x0","data":format!("0x{}",hex(&call.calldata()?)),"gas":format!("0x{:x}",call.fee_terms().gas_limit),"gasPrice":format!("0x{gas_price:x}"),"nonce":format!("0x{nonce:x}")}])).await?)?;
        if estimated < 21000 || estimated > call.fee_terms().gas_limit {
            return Err("original mint gas limit no longer covers execution");
        }
        let fee_quote = self.quote_base_cctp_fees(&call).await?;
        let balances = self.wallet_balances(Network::BaseSepolia, sender).await?;
        // An incoming mint consumes ETH, not an existing customer USDC balance.
        if !ge(asset(&balances, "ETH")?, fee_quote.total())? {
            return Err("customer ETH does not cover the original mint fee estimate");
        }
        let prepared = PreparedBaseCall {
            call,
            fee_quote,
            balances,
            observed_at,
        };
        prepared.validate(epoch()?)?;
        if prepared.original_call().unsigned()? != original.unsigned()? {
            return Err("original mint bytes changed during preparation");
        }
        original.verify_original_mint_attestation(source, &destination, epoch()?)?;
        Ok(prepared)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparation_balances_use_exact_uint256_and_do_not_accept_ambiguous_assets() {
        assert_eq!(
            ge("900719925474099312345678", "900719925474099312345679"),
            Ok(false)
        );
        assert_eq!(
            ge("900719925474099312345679", "900719925474099312345678"),
            Ok(true)
        );
        assert!(ge("01", "1").is_err());
        assert!(ge("1e6", "1").is_err());
        let value = json!({"assets":[{"symbol":"USDC","raw":"1000001"},{"symbol":"ETH","raw":"99999999999999999999999999"}]});
        assert_eq!(asset(&value, "USDC"), Ok("1000001"));
        let duplicate = json!({"assets":[{"symbol":"USDC","raw":"1"},{"symbol":"USDC","raw":"2"}]});
        assert!(asset(&duplicate, "USDC").is_err());
    }
}
