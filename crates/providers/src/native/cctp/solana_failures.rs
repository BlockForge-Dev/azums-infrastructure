//! A failed finalized original consumes its fee, never a successful payment.
//! Expiry, missing transactions and provider timeouts remain uncertain.
use super::*;
use std::collections::BTreeMap;

fn tokens(value: &Value, count: usize) -> Result<BTreeMap<u64, Value>> {
    let rows = value
        .as_array()
        .filter(|v| v.len() <= count)
        .ok_or("complete failed CCTP token balances required")?;
    let mut result = BTreeMap::new();
    for row in rows {
        let index = row["accountIndex"]
            .as_u64()
            .filter(|v| *v < count as u64)
            .ok_or("failed CCTP token account index differs")?;
        let raw = row["uiTokenAmount"]["amount"]
            .as_str()
            .ok_or("failed CCTP token units missing")?;
        let units = raw
            .parse::<u64>()
            .map_err(|_| "failed CCTP token units overflow")?;
        if units.to_string() != raw
            || row["uiTokenAmount"]["decimals"] != 6
            || row["mint"] != crate::balances::SOL_USDC
            || row["programId"] != azums_solana::TOKEN_PROGRAM
        {
            return Err("failed CCTP token identity or exact units differ");
        }
        solana_public(
            row["owner"]
                .as_str()
                .ok_or("failed CCTP token owner missing")?,
        )?;
        let fact = json!({"owner":row["owner"],"raw":raw});
        if result.insert(index, fact).is_some() {
            return Err("repeated failed CCTP token account");
        }
    }
    Ok(result)
}

pub(super) fn failed(
    original: &VerifiedTransaction,
    keys: &[String],
    purpose: &str,
    status: &Value,
    transaction: &Value,
    finalized: u64,
) -> Result<FailedExecution> {
    if original.network() != Network::SolanaDevnet || !matches!(purpose, "burn" | "mint") {
        return Err("original native CCTP call required");
    }
    if transaction["version"] != "legacy" {
        return Err("exact legacy original transaction version required");
    }
    let encoded = transaction["transaction"]
        .as_array()
        .filter(|v| v.len() == 2 && v[1] == "base64")
        .ok_or("exact failed original bytes required")?;
    let raw = encoded[0]
        .as_str()
        .filter(|v| v.len() <= 1644)
        .ok_or("bounded failed original required")?;
    if BASE64
        .decode(raw.as_bytes())
        .map_err(|_| "failed original encoding invalid")?
        != original.bytes()
    {
        return Err("failed receipt differs from the original customer transaction");
    }
    let slot = transaction["slot"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= finalized)
        .ok_or("failed original is not finalized")?;
    let rows = status["value"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("one failed original status required")?;
    let meta = &transaction["meta"];
    let error = meta
        .get("err")
        .filter(|v| v.is_object())
        .ok_or("explicit failed transaction error required")?;
    if rows[0].get("err") != Some(error)
        || rows[0]["slot"] != slot
        || rows[0]["confirmationStatus"] != "finalized"
        || rows[0].get("confirmations") != Some(&Value::Null)
        || status["context"]["slot"].as_u64().is_none_or(|v| v < slot)
    {
        return Err("contradictory or incomplete failed original finality");
    }
    if meta
        .get("loadedAddresses")
        .is_some_and(|v| v["readonly"] != json!([]) || v["writable"] != json!([]))
    {
        return Err("unexpected loaded addresses in failed legacy original");
    }
    let fee = meta["fee"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("exact failed original fee required")?;
    let pre = meta["preBalances"]
        .as_array()
        .filter(|v| v.len() == keys.len())
        .ok_or("failed original native balances missing")?;
    let post = meta["postBalances"]
        .as_array()
        .filter(|v| v.len() == keys.len())
        .ok_or("failed original native balances missing")?;
    if keys.is_empty() {
        return Err("failed original account inventory missing");
    }
    for index in 0..keys.len() {
        let before = pre[index]
            .as_u64()
            .ok_or("exact failed original pre-balance required")?;
        let after = post[index]
            .as_u64()
            .ok_or("exact failed original post-balance required")?;
        if (if index == 0 {
            before.checked_sub(fee)
        } else {
            Some(before)
        }) != Some(after)
        {
            return Err("failed original contains an unexpected native effect");
        }
    }
    let before = tokens(&meta["preTokenBalances"], keys.len())?;
    let after = tokens(&meta["postTokenBalances"], keys.len())?;
    if before.is_empty() || before != after {
        return Err("failed original contains an asset effect or missing balances");
    }
    Ok(FailedExecution {
        document: json!({"network":"solana_devnet","transaction_id":original.id(),"purpose":purpose,"execution_outcome":"failed","asset":"USDC","decimals":6,"amount_raw":"0","successful_financial_operations":0,"position":slot,"network_fee":{"unit":"lamports","total_raw":fee.to_string(),"execution_raw":fee.to_string(),"complete":true},"rent_lamports_raw":"0","original_identity_consumed":true,"replacement_authorized":false,"error":error,"evidence_sha256":crate::digest(&serde_json::to_vec(&json!([status,transaction,finalized])).map_err(|_|"failed original evidence encoding failed")?),"independent_finality_certified":false}),
    })
}

pub(super) struct Read {
    pub status: Value,
    pub transaction: Value,
    pub finalized: u64,
}
impl Alchemy {
    pub(super) async fn read_cctp_solana_original(
        &self,
        signed: &VerifiedTransaction,
    ) -> Result<Read> {
        self.verify_network(Network::SolanaDevnet).await?;
        if signed.network() != Network::SolanaDevnet {
            return Err("Solana original required");
        }
        let transaction=self.read(Network::SolanaDevnet,"getTransaction",json!([signed.id(),{"encoding":"base64","commitment":"finalized","maxSupportedTransactionVersion":0}])).await?;
        let status = self
            .read(
                Network::SolanaDevnet,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        let finalized = self
            .read(
                Network::SolanaDevnet,
                "getSlot",
                json!([{"commitment":"finalized"}]),
            )
            .await?
            .as_u64()
            .ok_or("original finality unavailable")?;
        Ok(Read {
            status,
            transaction,
            finalized,
        })
    }
    pub(super) async fn stable_cctp_solana_status(
        &self,
        signed: &VerifiedTransaction,
        original: &Value,
    ) -> Result<()> {
        let after = self
            .read(
                Network::SolanaDevnet,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        if after["value"] != original["value"] {
            return Err("original CCTP finality changed during observation");
        }
        Ok(())
    }
}
