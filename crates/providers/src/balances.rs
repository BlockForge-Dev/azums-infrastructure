//! Genuine testnet balance observations, never ledger credit or spend authority.
use crate::{Network, Result, alchemy::Alchemy};
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub const SOL_USDC: &str = "4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU";
pub const BASE_USDC: &str = "0x036CbD53842c5426634e7929541eC2318f3dCF7e";
const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
pub fn decimal(raw: &str, decimals: u8) -> Result<String> {
    const MAX: &str =
        "115792089237316195423570985008687907853269984665640564039457584007913129639935";
    if raw.is_empty()
        || raw.len() > MAX.len()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || raw.len() > 1 && raw.starts_with('0')
        || raw.len() == MAX.len() && raw > MAX
        || decimals > 18
    {
        return Err("canonical bounded raw balance required");
    }
    let padded = format!("{:0>width$}", raw, width = usize::from(decimals) + 1);
    let (whole, fraction) = padded.split_at(padded.len() - usize::from(decimals));
    let fraction = fraction.trim_end_matches('0');
    Ok(if fraction.is_empty() {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    })
}
fn amount(symbol: &str, raw: &str, decimals: u8, token: Option<&str>) -> Result<Value> {
    Ok(
        json!({"symbol":symbol,"raw":raw,"decimals":decimals,"decimal":decimal(raw,decimals)?,"token_identifier":token,"spendable_raw":Value::Null}),
    )
}
impl Alchemy {
    pub async fn wallet_balances(&self, network: Network, address: &str) -> Result<Value> {
        let identity = self.verify_network(network).await?;
        match network {
            Network::SolanaDevnet => {
                crate::native::solana_public(address)?;
                let native = self
                    .read(
                        network,
                        "getBalance",
                        json!([address,{"commitment":"finalized"}]),
                    )
                    .await?;
                let raw = native["value"]
                    .as_u64()
                    .ok_or("Solana native balance missing")?
                    .to_string();
                let slot = native["context"]["slot"]
                    .as_u64()
                    .ok_or("native observation slot missing")?;
                let token=self.read(network,"getTokenAccountsByOwner",json!([address,{"mint":SOL_USDC},{"encoding":"jsonParsed","commitment":"finalized","minContextSlot":slot}])).await?;
                if token["context"]["slot"].as_u64().is_none_or(|v| v < slot) {
                    return Err("token observation precedes native observation");
                }
                let accounts = token["value"]
                    .as_array()
                    .filter(|v| v.len() <= 100)
                    .ok_or("bounded token account observations required")?;
                let mut total = 0_u64;
                let mut keys = BTreeSet::new();
                let mut frozen = false;
                for a in accounts {
                    let id = a["pubkey"]
                        .as_str()
                        .ok_or("token account identity missing")?;
                    if !keys.insert(id)
                        || a["account"]["owner"] != TOKEN_PROGRAM
                        || a["account"]["data"]["parsed"]["type"] != "account"
                    {
                        return Err("invalid or duplicate token account");
                    }
                    let info = &a["account"]["data"]["parsed"]["info"];
                    if info["owner"] != address
                        || info["mint"] != SOL_USDC
                        || info["tokenAmount"]["decimals"].as_u64() != Some(6)
                    {
                        return Err("token owner mint or decimals mismatch");
                    }
                    let amount = info["tokenAmount"]["amount"]
                        .as_str()
                        .ok_or("exact token units missing")?;
                    let n = amount
                        .parse::<u64>()
                        .map_err(|_| "invalid exact Solana token units")?;
                    if n.to_string() != amount {
                        return Err("noncanonical token units");
                    }
                    total = total
                        .checked_add(n)
                        .ok_or("aggregate token units overflow")?;
                    frozen |= info["state"] == "frozen";
                }
                Ok(
                    json!({"provider":"alchemy","network":network,"address":address,"network_identity":identity,"assets":[amount("SOL",&raw,9,None)?,amount("USDC",&total.to_string(),6,Some(SOL_USDC))?],"native_context":native["context"],"token_context":token["context"],"token_account_count":accounts.len(),"frozen_token_account_observed":frozen,"atomic_snapshot":false,"finality":"single_provider_reported_finalized","ledger_credit_created":false,"testnet":true}),
                )
            }
            Network::BaseSepolia => {
                crate::native::evm_address(address)?;
                let block = self
                    .read(network, "eth_getBlockByNumber", json!(["finalized", false]))
                    .await?;
                let number = block["number"]
                    .as_str()
                    .ok_or("finalized block number missing")?;
                let hash = block["hash"]
                    .as_str()
                    .ok_or("finalized block hash missing")?;
                azums_base::hex(hash, 32)?;
                let native = self
                    .read(network, "eth_getBalance", json!([address, number]))
                    .await?;
                let native =
                    azums_base::raw_from_hex(native.as_str().ok_or("native balance missing")?)?;
                let decimals = self
                    .read(
                        network,
                        "eth_call",
                        json!([{"to":BASE_USDC,"data":"0x313ce567"},number]),
                    )
                    .await?;
                if azums_base::raw_from_hex(decimals.as_str().ok_or("token decimals missing")?)?
                    != "6"
                {
                    return Err("USDC decimals mismatch");
                }
                let data = format!("0x70a08231{:0>64}", &address[2..]);
                let token = self
                    .read(
                        network,
                        "eth_call",
                        json!([{"to":BASE_USDC,"data":data},number]),
                    )
                    .await?;
                let token = azums_base::raw_from_hex(token.as_str().ok_or("token units missing")?)?;
                let after = self
                    .read(network, "eth_getBlockByNumber", json!([number, false]))
                    .await?;
                if after["hash"] != hash {
                    return Err("balance observation block changed");
                }
                Ok(
                    json!({"provider":"alchemy","network":network,"address":address,"network_identity":identity,"assets":[amount("ETH",&native,18,None)?,amount("USDC",&token,6,Some(BASE_USDC))?],"block_number":number,"block_hash":hash,"atomic_snapshot":true,"finality":"single_provider_reported_finalized","ledger_credit_created":false,"testnet":true}),
                )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_token_native_and_uint256_boundaries() {
        assert_eq!(decimal("1000001", 6).ok().as_deref(), Some("1.000001"));
        assert_eq!(
            decimal("900719925474099312345678", 18).ok().as_deref(),
            Some("900719.925474099312345678")
        );
        assert_eq!(
            azums_base::raw_from_hex(
                "0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
            )
            .ok()
            .as_deref(),
            Some("115792089237316195423570985008687907853269984665640564039457584007913129639935")
        );
        for v in [
            "01",
            "1e6",
            "-1",
            "0.1",
            "115792089237316195423570985008687907853269984665640564039457584007913129639936",
        ] {
            assert!(decimal(v, 6).is_err());
        }
    }
}
