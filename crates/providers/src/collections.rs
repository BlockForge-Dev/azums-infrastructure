//! Genuine testnet receiving proofs. No ledger credit, signing or broadcasting.
use crate::native::solana_asset::SolanaAsset;
use crate::{
    Network, Result,
    alchemy::Alchemy,
    balances::{BASE_USDC, SOL_USDC},
    digest, native,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const TRANSFER: &str = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceivingAccount {
    pub network: Network,
    pub owner: String,
    pub address: String,
    pub token_identifier: String,
    pub decimals: u8,
    pub position: u64,
}
#[derive(Clone, Serialize)]
pub struct Deposit {
    pub network: Network,
    pub transaction_id: String,
    pub event_index: String,
    pub sender: String,
    pub recipient: String,
    pub token_identifier: String,
    pub amount_raw: String,
    pub decimals: u8,
    pub position: u64,
    pub block_hash: Option<String>,
    pub block_time: u64,
    pub evidence_sha256: String,
}
fn units(v: &Value) -> Result<u64> {
    let s = v.as_str().ok_or("raw units missing")?;
    let n = s.parse::<u64>().map_err(|_| "raw units overflow")?;
    if n.to_string() != s {
        return Err("canonical raw units required");
    }
    Ok(n)
}
fn quantity(v: &Value) -> Result<u64> {
    let s = v
        .as_str()
        .and_then(|v| v.strip_prefix("0x"))
        .filter(|v| !v.is_empty() && v.len() <= 16 && (v.len() == 1 || !v.starts_with('0')))
        .ok_or("bounded RPC quantity missing")?;
    u64::from_str_radix(s, 16).map_err(|_| "RPC quantity overflow")
}
fn hex_amount(v: &Value) -> Result<String> {
    let s = v
        .as_str()
        .and_then(|v| v.strip_prefix("0x"))
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("ABI amount word required")?;
    // Full uint256, without floating point or a u64 truncation.
    let mut digits = vec![0u8];
    for c in s.bytes() {
        let mut carry = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => return Err("hex amount invalid"),
        } as u16;
        for d in &mut digits {
            carry += u16::from(*d) * 16;
            *d = (carry % 10) as u8;
            carry /= 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    Ok(digits.iter().rev().map(|d| char::from(b'0' + d)).collect())
}
fn topic(v: &Value) -> Result<String> {
    let s = v.as_str().ok_or("address topic missing")?;
    let b = native::unhex(s)?;
    if b.len() != 32 || b[..12] != [0; 12] {
        return Err("canonical address topic required");
    }
    let address = format!("0x{}", native::hex(&b[12..]));
    native::evm_address(&address)?;
    Ok(address)
}
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn hash(value: &Value) -> Result<String> {
    Ok(digest(
        &serde_json::to_vec(value).map_err(|_| "evidence encoding failed")?,
    ))
}

pub fn base_deposits(
    account: &ReceivingAccount,
    id: &str,
    receipt: &Value,
    block: &Value,
    finalized: &Value,
) -> Result<Vec<Deposit>> {
    if account.network != Network::BaseSepolia
        || account.token_identifier != BASE_USDC
        || account.decimals != 6
    {
        return Err("exact Base Sepolia USDC account required");
    }
    azums_base::hex(id, 32)?;
    native::evm_address(&account.owner)?;
    if !same(&account.address, &account.owner)
        || !same(receipt["transactionHash"].as_str().unwrap_or(""), id)
        || quantity(&receipt["status"])? != 1
    {
        return Err("successful original receipt required");
    }
    let position = quantity(&receipt["blockNumber"])?;
    let block_hash = receipt["blockHash"]
        .as_str()
        .ok_or("block identity missing")?;
    azums_base::hex(block_hash, 32)?;
    if position <= account.position
        || quantity(&block["number"])? != position
        || quantity(&finalized["number"])? < position
        || !same(block["hash"].as_str().unwrap_or(""), block_hash)
    {
        return Err("receipt is not in the retained finalized range");
    }
    let block_time = quantity(&block["timestamp"])?;
    let transaction_index = quantity(&receipt["transactionIndex"])?;
    if block["transactions"]
        .as_array()
        .and_then(|v| v.get(transaction_index as usize))
        .and_then(Value::as_str)
        .is_none_or(|v| !same(v, id))
    {
        return Err("original transaction is not at its canonical block position");
    }
    if block_time == 0 {
        return Err("block time missing");
    }
    let logs = receipt["logs"]
        .as_array()
        .filter(|v| v.len() <= 1000)
        .ok_or("bounded receipt logs required")?;
    let mut seen = std::collections::BTreeSet::new();
    let mut result = Vec::new();
    for log in logs {
        if !same(log["address"].as_str().unwrap_or(""), BASE_USDC) {
            continue;
        }
        let Some(topics) = log["topics"].as_array() else {
            return Err("log topics missing");
        };
        if topics.first().and_then(Value::as_str) != Some(TRANSFER) {
            continue;
        }
        if topics.len() != 3 {
            return Err("canonical transfer log required");
        }
        let recipient = topic(&topics[2])?;
        if !same(&recipient, &account.address) {
            continue;
        }
        if log["removed"] != false
            || !same(log["transactionHash"].as_str().unwrap_or(""), id)
            || !same(log["blockHash"].as_str().unwrap_or(""), block_hash)
            || quantity(&log["blockNumber"])? != position
            || quantity(&log["transactionIndex"])? != transaction_index
        {
            return Err("transfer log identity mismatch");
        }
        let index = quantity(&log["logIndex"])?;
        if !seen.insert(index) {
            return Err("duplicate transfer log");
        }
        let amount = hex_amount(&log["data"])?;
        if amount == "0" {
            continue;
        }
        result.push(Deposit {
            network: account.network,
            transaction_id: id.to_ascii_lowercase(),
            event_index: index.to_string(),
            sender: topic(&topics[1])?,
            recipient,
            token_identifier: BASE_USDC.into(),
            amount_raw: amount,
            decimals: 6,
            position,
            block_hash: Some(block_hash.to_ascii_lowercase()),
            block_time,
            evidence_sha256: hash(&json!({"receipt":receipt,"block":block,"finalized":finalized}))?,
        });
    }
    if result.is_empty() {
        return Err("no matching finalized USDC deposit");
    };
    Ok(result)
}
pub fn solana_deposits(
    account: &ReceivingAccount,
    id: &str,
    tx: &Value,
    status: &Value,
) -> Result<Vec<Deposit>> {
    let asset = if account.token_identifier == SOL_USDC {
        SolanaAsset::Usdc
    } else if account.token_identifier == SolanaAsset::LocalUsdt.mint() {
        SolanaAsset::LocalUsdt
    } else {
        return Err("unsupported exact receiving token");
    };
    asset.validate()?;
    if account.network != Network::SolanaDevnet || account.decimals != 6 {
        return Err("exact Solana Devnet USDC account required");
    }
    azums_solana::base58(id, 64)?;
    native::solana_public(&account.address)?;
    native::solana_public(&account.owner)?;
    let position = tx["slot"]
        .as_u64()
        .filter(|p| *p > account.position)
        .ok_or("deposit predates receiving activation")?;
    if status["confirmationStatus"] != "finalized"
        || status.get("err") != Some(&Value::Null)
        || status["slot"].as_u64() != Some(position)
        || tx["meta"].get("err") != Some(&Value::Null)
        || tx["transaction"]["signatures"][0].as_str() != Some(id)
    {
        return Err("matching successful finalized signature required");
    }
    let block_time = tx["blockTime"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("confirmed block time required")?;
    let keys = tx["transaction"]["message"]["accountKeys"]
        .as_array()
        .filter(|v| v.len() <= 256)
        .ok_or("bounded account keys required")?;
    let index = keys
        .iter()
        .position(|k| k.as_str().or_else(|| k["pubkey"].as_str()) == Some(account.address.as_str()))
        .ok_or("receiving token account missing")?;
    let balance = |name: &str| -> Result<u64> {
        let rows = tx["meta"][name]
            .as_array()
            .ok_or("token balances missing")?;
        let matches: Vec<_> = rows
            .iter()
            .filter(|b| b["accountIndex"].as_u64() == Some(index as u64))
            .collect();
        if matches.len() != 1 {
            return Err("one retained token balance required");
        };
        let b = matches[0];
        if b["mint"] != account.token_identifier
            || b["owner"] != account.owner
            || b["uiTokenAmount"]["decimals"] != 6
        {
            return Err("receiving owner mint or decimals mismatch");
        };
        units(&b["uiTokenAmount"]["amount"])
    };
    let before = balance("preTokenBalances")?;
    let after = balance("postTokenBalances")?;
    let delta = after
        .checked_sub(before)
        .filter(|n| *n > 0)
        .ok_or("positive incoming delta required")?;
    let outer = tx["transaction"]["message"]["instructions"]
        .as_array()
        .filter(|v| v.len() <= 256)
        .ok_or("bounded instructions required")?;
    let mut instructions: Vec<(String, &Value)> = outer
        .iter()
        .enumerate()
        .map(|(i, v)| (format!("o{i}"), v))
        .collect();
    let inner = tx["meta"]["innerInstructions"]
        .as_array()
        .filter(|v| v.len() <= 256)
        .ok_or("inner instructions required")?;
    let mut groups = std::collections::BTreeSet::new();
    for group in inner {
        let parent = group["index"]
            .as_u64()
            .filter(|v| *v < outer.len() as u64)
            .ok_or("inner parent index invalid")?;
        if !groups.insert(parent) {
            return Err("duplicate inner instruction group");
        };
        for (i, v) in group["instructions"]
            .as_array()
            .filter(|v| v.len() <= 256)
            .ok_or("bounded inner instructions required")?
            .iter()
            .enumerate()
        {
            instructions.push((format!("i{parent}.{i}"), v));
        }
    }
    let mut total = 0u64;
    let mut result = Vec::new();
    for (index, instruction) in instructions {
        if instruction["programId"] != azums_solana::TOKEN_PROGRAM {
            continue;
        }
        let info = &instruction["parsed"]["info"];
        let kind = instruction["parsed"]["type"].as_str().unwrap_or("");
        if !matches!(kind, "transfer" | "transferChecked") {
            continue;
        }
        if info["source"] == account.address {
            return Err("mixed outgoing token effects require review");
        }
        if info["destination"] != account.address {
            continue;
        }
        let amount = if kind == "transferChecked" {
            if info["mint"] != account.token_identifier || info["tokenAmount"]["decimals"] != 6 {
                return Err("transfer token mismatch");
            };
            units(&info["tokenAmount"]["amount"])?
        } else {
            units(&info["amount"])?
        };
        if amount == 0 {
            continue;
        };
        total = total
            .checked_add(amount)
            .ok_or("incoming amount overflow")?;
        let source = info["source"]
            .as_str()
            .ok_or("source token account missing")?;
        native::solana_public(source)?;
        result.push(Deposit {
            network: account.network,
            transaction_id: id.into(),
            event_index: index,
            sender: source.into(),
            recipient: account.address.clone(),
            token_identifier: account.token_identifier.clone(),
            amount_raw: amount.to_string(),
            decimals: 6,
            position,
            block_hash: None,
            block_time,
            evidence_sha256: hash(&json!({"transaction":tx,"signature_status":status}))?,
        });
    }
    if total != delta || result.is_empty() {
        return Err("parsed transfers do not reconcile to the token delta");
    };
    Ok(result)
}
impl Alchemy {
    pub async fn receiving_account(
        &self,
        network: Network,
        owner: &str,
        token_account: Option<&str>,
    ) -> Result<ReceivingAccount> {
        self.receiving_token_account(network, SolanaAsset::Usdc, owner, token_account)
            .await
    }
    pub async fn receiving_token_account(
        &self,
        network: Network,
        asset: SolanaAsset,
        owner: &str,
        token_account: Option<&str>,
    ) -> Result<ReceivingAccount> {
        asset.validate()?;
        if asset.local_only() && (!self.is_local_lab() || network != Network::SolanaDevnet) {
            return Err("test receiving token requires isolated Solana transport");
        }
        self.verify_network(network).await?;
        match network {
            Network::BaseSepolia => {
                native::evm_address(owner)?;
                if token_account.is_some() {
                    return Err("Base receiving address is the bound customer account");
                };
                let block = self
                    .read(network, "eth_getBlockByNumber", json!(["finalized", false]))
                    .await?;
                Ok(ReceivingAccount {
                    network,
                    owner: owner.to_ascii_lowercase(),
                    address: owner.to_ascii_lowercase(),
                    token_identifier: BASE_USDC.into(),
                    decimals: 6,
                    position: quantity(&block["number"])?,
                })
            }
            Network::SolanaDevnet => {
                native::solana_public(owner)?;
                let address =
                    token_account.ok_or("select an existing customer USDC token account")?;
                native::solana_public(address)?;
                let r = self
                    .read(
                        network,
                        "getAccountInfo",
                        json!([address,{"encoding":"jsonParsed","commitment":"finalized"}]),
                    )
                    .await?;
                let a = &r["value"];
                let info = &a["data"]["parsed"]["info"];
                if a["owner"] != azums_solana::TOKEN_PROGRAM
                    || a["executable"] != false
                    || a["data"]["parsed"]["type"] != "account"
                    || info["owner"] != owner
                    || info["mint"] != asset.mint()
                    || info["state"] != "initialized"
                    || info["tokenAmount"]["decimals"] != 6
                    || info.get("delegate").is_some_and(|v| !v.is_null())
                    || info
                        .get("closeAuthority")
                        .is_some_and(|v| !v.is_null() && v.as_str() != Some(owner))
                {
                    return Err("existing customer-owned undelegated USDC token account required");
                }
                Ok(ReceivingAccount {
                    network,
                    owner: owner.into(),
                    address: address.into(),
                    token_identifier: asset.mint(),
                    decimals: 6,
                    position: r["context"]["slot"]
                        .as_u64()
                        .filter(|n| *n > 0)
                        .ok_or("finalized account position missing")?,
                })
            }
        }
    }
    pub async fn deposit(&self, account: &ReceivingAccount, id: &str) -> Result<Vec<Deposit>> {
        if account.token_identifier == SolanaAsset::LocalUsdt.mint() && !self.is_local_lab() {
            return Err("local deposit proof cannot use a real provider");
        }
        self.verify_network(account.network).await?;
        match account.network {
            Network::BaseSepolia => {
                azums_base::hex(id, 32)?;
                let receipt = self
                    .read(account.network, "eth_getTransactionReceipt", json!([id]))
                    .await?;
                let number = receipt["blockNumber"]
                    .as_str()
                    .ok_or("transaction receipt not yet available")?;
                let (block, finalized) = tokio::try_join!(
                    self.read(
                        account.network,
                        "eth_getBlockByNumber",
                        json!([number, false])
                    ),
                    self.read(
                        account.network,
                        "eth_getBlockByNumber",
                        json!(["finalized", false])
                    )
                )?;
                base_deposits(account, id, &receipt, &block, &finalized)
            }
            Network::SolanaDevnet => {
                azums_solana::base58(id, 64)?;
                let(tx,status)=tokio::try_join!(self.read(account.network,"getTransaction",json!([id,{"encoding":"jsonParsed","commitment":"finalized","maxSupportedTransactionVersion":0}])),self.read(account.network,"getSignatureStatuses",json!([[id],{"searchTransactionHistory":true}])))?;
                solana_deposits(account, id, &tx, &status["value"][0])
            }
        }
    }
}

#[cfg(test)]
mod tests;
