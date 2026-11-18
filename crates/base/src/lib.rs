//! Bounded RPC-shaped Base USDC fixture consistency; no live consensus/receipt proofs.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
type Result<T> = std::result::Result<T, &'static str>;
pub const CHAIN: &str = "0x2105";
pub const TRANSFER_TOPIC: &str =
    "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
pub fn digest<T: Serialize>(value: &T) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).map_err(|_| "serialization_failed")?)
    ))
}
fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v.get(k)
        .and_then(Value::as_str)
        .ok_or("missing_string_field")
}
fn array<'a>(v: &'a Value, k: &str) -> Result<&'a Vec<Value>> {
    v.get(k)
        .and_then(Value::as_array)
        .ok_or("missing_array_field")
}
fn rpc(v: &Value) -> Result<&Value> {
    if v["jsonrpc"] != "2.0"
        || v.get("id").is_none()
        || v.get("error").is_some_and(|x| !x.is_null())
    {
        return Err("invalid_rpc_envelope");
    }
    v.get("result")
        .filter(|x| !x.is_null())
        .ok_or("missing_rpc_result")
}
pub fn hex(v: &str, bytes: usize) -> Result<String> {
    if v.len() != 2 + bytes * 2
        || !v.starts_with("0x")
        || !v[2..].bytes().all(|x| x.is_ascii_hexdigit())
    {
        return Err("invalid_hex_data");
    }
    Ok(v.to_ascii_lowercase())
}
pub fn address(v: &str) -> Result<()> {
    let v = hex(v, 20)?;
    if v[2..].bytes().all(|b| b == b'0') {
        return Err("zero_watch_address");
    }
    Ok(())
}
fn quantity(v: &str) -> Result<u64> {
    if !v.starts_with("0x")
        || v.len() < 3
        || v.len() > 18
        || v.len() > 3 && v.as_bytes()[2] == b'0'
        || !v[2..].bytes().all(|x| x.is_ascii_hexdigit())
    {
        return Err("invalid_hex_quantity");
    }
    u64::from_str_radix(&v[2..], 16).map_err(|_| "quantity_overflow")
}
fn number(v: &Value, k: &str) -> Result<u64> {
    quantity(text(v, k)?).and_then(|n| {
        if n <= i64::MAX as u64 {
            Ok(n)
        } else {
            Err("block_number_overflow")
        }
    })
}
fn decimal(data: &str) -> Result<String> {
    let h = hex(data, 32)?;
    let mut digits = vec![0_u32];
    for pair in h.as_bytes()[2..].chunks_exact(2) {
        let s = std::str::from_utf8(pair).map_err(|_| "invalid_hex_data")?;
        let mut carry = u32::from(u8::from_str_radix(s, 16).map_err(|_| "invalid_hex_data")?);
        for d in &mut digits {
            let n = *d * 256 + carry;
            *d = n % 10;
            carry = n / 10
        }
        while carry > 0 {
            digits.push(carry % 10);
            carry /= 10
        }
    }
    Ok(digits
        .iter()
        .rev()
        .map(|n| char::from(b'0' + *n as u8))
        .collect())
}
/// Exact uint256 conversion for genuine RPC quantities and ABI words.
/// This reuses the same arithmetic as retained Base observation validation.
pub fn raw_from_hex(value: &str) -> Result<String> {
    let h = value.strip_prefix("0x").ok_or("invalid_hex_data")?;
    if h.is_empty() || h.len() > 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid_hex_data");
    }
    decimal(&format!("0x{h:0>64}"))
}
pub fn public_fixture(v: &Value) -> Result<()> {
    fn walk(v: &Value, depth: usize, count: &mut usize) -> Result<()> {
        *count += 1;
        if depth > 32 || *count > 60000 {
            return Err("fixture_structure_limit");
        }
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    let k = k.to_ascii_lowercase().replace('_', "");
                    if [
                        "privatekey",
                        "secretkey",
                        "mnemonic",
                        "seed",
                        "password",
                        "authorization",
                    ]
                    .contains(&k.as_str())
                    {
                        return Err("private_material_forbidden");
                    }
                    walk(v, depth + 1, count)?
                }
            }
            Value::Array(a) => {
                for v in a {
                    walk(v, depth + 1, count)?
                }
            }
            _ => {}
        }
        Ok(())
    }
    walk(v, 0, &mut 0)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub chain_id: Value,
    pub block: Value,
    pub receipts: Vec<Value>,
    pub logs: Value,
    pub level_tag: String,
    pub level_block: Value,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub finality: String,
    pub primary: Peer,
    pub secondary: Peer,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub expected_revision: i64,
    pub mode: String,
    pub anchor_block: u64,
    pub anchor_hash: String,
    pub blocks: Vec<Observation>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Transfer {
    pub event_key: String,
    pub transaction_hash: String,
    pub receipt_log_index: u64,
    pub log_index: u64,
    pub sender: String,
    pub recipient: String,
    pub contract: String,
    pub asset_id: String,
    pub asset_version: String,
    pub amount_raw: String,
    pub decimals: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Transaction {
    pub transaction_hash: String,
    pub sender: String,
    pub nonce: String,
    pub to: Option<String>,
    pub receipt_success: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Block {
    pub number: u64,
    pub blockhash: String,
    pub parent_number: u64,
    pub parent_hash: String,
    pub finality: String,
    pub transfers: Vec<Transfer>,
    pub transactions: Vec<Transaction>,
    pub ignored_zero_transfers: u64,
    pub content_digest: String,
}
pub fn rank(s: &str) -> u8 {
    match s {
        "unsafe_fixture" => 0,
        "safe_fixture" => 1,
        "finalized_fixture" => 2,
        _ => 0,
    }
}
fn nullable_address(v: &Value) -> Result<Option<String>> {
    if v.is_null() {
        Ok(None)
    } else {
        Ok(Some(hex(v.as_str().ok_or("invalid_transaction_to")?, 20)?))
    }
}
fn log_binding(log: &Value, hash: &str, number: u64, tx: &str, index: usize) -> Result<u64> {
    if hex(text(log, "blockHash")?, 32)? != hash
        || self::number(log, "blockNumber")? != number
        || hex(text(log, "transactionHash")?, 32)? != tx
        || quantity(text(log, "transactionIndex")?)? != index as u64
        || log.get("removed") != Some(&json!(false))
    {
        return Err("log_inclusion_mismatch");
    }
    quantity(text(log, "logIndex")?)
}
fn transfer(
    log: &Value,
    ordinal: usize,
    asset: &azums_registry::Asset,
) -> Result<Option<Transfer>> {
    let contract = hex(text(log, "address")?, 20)?;
    if !contract.eq_ignore_ascii_case(&asset.token_identifier) {
        return Ok(None);
    }
    let topics = array(log, "topics")?;
    let first = topics
        .first()
        .and_then(Value::as_str)
        .ok_or("missing_event_topic")?;
    if hex(first, 32)? != TRANSFER_TOPIC {
        return Ok(None);
    }
    if topics.len() != 3 {
        return Err("invalid_transfer_topics");
    }
    let owner = |i: usize| -> Result<String> {
        let v = hex(topics[i].as_str().ok_or("invalid_address_topic")?, 32)?;
        if v[2..26].bytes().any(|b| b != b'0') {
            return Err("noncanonical_address_topic");
        }
        Ok(format!("0x{}", &v[26..]))
    };
    let sender = owner(1)?;
    let recipient = owner(2)?;
    let amount = decimal(text(log, "data")?)?;
    if amount == "0" {
        return Ok(None);
    }
    let transaction_hash = hex(text(log, "transactionHash")?, 32)?;
    let event_key = digest(&json!([CHAIN, transaction_hash, ordinal]))?;
    Ok(Some(Transfer {
        event_key,
        transaction_hash,
        receipt_log_index: ordinal as u64,
        log_index: quantity(text(log, "logIndex")?)?,
        sender,
        recipient,
        contract,
        asset_id: asset.asset_id.clone(),
        asset_version: asset.asset_version.clone(),
        amount_raw: amount,
        decimals: asset.decimals,
    }))
}
fn peer(p: &Peer, finality: &str) -> Result<Block> {
    if rpc(&p.chain_id)?.as_str().map(quantity).transpose()? != Some(8453) {
        return Err("wrong_chain_id");
    }
    let tag = match finality {
        "unsafe" => "latest",
        "safe" => "safe",
        "finalized" => "finalized",
        _ => return Err("invalid_fixture_finality"),
    };
    if p.level_tag != tag {
        return Err("wrong_finality_tag");
    }
    let b = rpc(&p.block)?;
    let number = number(b, "number")?;
    if number == 0 {
        return Err("genesis_block_not_supported");
    }
    let hash = hex(text(b, "hash")?, 32)?;
    let parent = hex(text(b, "parentHash")?, 32)?;
    if hash == parent {
        return Err("self_parent_hash");
    }
    let level = rpc(&p.level_block)?;
    if self::number(level, "number")? != number
        || hex(text(level, "hash")?, 32)? != hash
        || hex(text(level, "parentHash")?, 32)? != parent
    {
        return Err("finality_head_mismatch");
    }
    let txs = array(b, "transactions")?;
    if txs.len() > 64 || p.receipts.len() != txs.len() {
        return Err("receipt_count_mismatch");
    }
    let asset = azums_registry::asset("USDC_BASE", "2026-11-12.1")?;
    let mut transfers = vec![];
    let mut transactions = vec![];
    let mut expected_logs = vec![];
    let mut hashes = BTreeSet::new();
    let mut nonces = BTreeSet::new();
    let mut prior_log = None;
    let mut ignored = 0;
    for (index, tx) in txs.iter().enumerate() {
        let txhash = hex(text(tx, "hash")?, 32)?;
        let sender = hex(text(tx, "from")?, 20)?;
        let nonce = quantity(text(tx, "nonce")?)?.to_string();
        let to = nullable_address(&tx["to"])?;
        if !hashes.insert(txhash.clone()) || !nonces.insert((sender.clone(), nonce.clone())) {
            return Err("duplicate_transaction_or_nonce");
        }
        if quantity(text(tx, "chainId")?)? != 8453
            || hex(text(tx, "blockHash")?, 32)? != hash
            || self::number(tx, "blockNumber")? != number
            || quantity(text(tx, "transactionIndex")?)? != index as u64
        {
            return Err("transaction_inclusion_mismatch");
        }
        let receipt = rpc(&p.receipts[index])?;
        let status = quantity(text(receipt, "status")?)?;
        if status > 1
            || hex(text(receipt, "transactionHash")?, 32)? != txhash
            || hex(text(receipt, "blockHash")?, 32)? != hash
            || self::number(receipt, "blockNumber")? != number
            || quantity(text(receipt, "transactionIndex")?)? != index as u64
            || hex(text(receipt, "from")?, 20)? != sender
            || nullable_address(&receipt["to"])? != to
        {
            return Err("receipt_inclusion_mismatch");
        }
        let logs = array(receipt, "logs")?;
        if logs.len() > 64 || status == 0 && !logs.is_empty() {
            return Err("failed_receipt_has_logs_or_log_limit");
        }
        for (ordinal, log) in logs.iter().enumerate() {
            let li = log_binding(log, &hash, number, &txhash, index)?;
            if prior_log.is_some_and(|p| li <= p) {
                return Err("duplicate_or_unordered_log_index");
            }
            prior_log = Some(li);
            if hex(text(log, "address")?, 20)?.eq_ignore_ascii_case(&asset.token_identifier) {
                let event = transfer(log, ordinal, &asset)?;
                if let Some(event) = event {
                    transfers.push(event)
                } else if log["topics"][0]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(TRANSFER_TOPIC))
                {
                    ignored += 1
                }
                expected_logs.push(log.clone())
            }
        }
        transactions.push(Transaction {
            transaction_hash: txhash,
            sender,
            nonce,
            to,
            receipt_success: status == 1,
        });
    }
    let observed = rpc(&p.logs)?.as_array().ok_or("missing_filtered_logs")?;
    if observed != &expected_logs {
        return Err("receipt_filtered_log_disagreement");
    }
    let content_digest = digest(
        &json!({"number":number,"blockhash":hash,"parent_hash":parent,"transfers":transfers,"transactions":transactions,"usdc_logs":expected_logs}),
    )?;
    Ok(Block {
        number,
        blockhash: hash,
        parent_number: number - 1,
        parent_hash: parent,
        finality: format!("{finality}_fixture"),
        transfers,
        transactions,
        ignored_zero_transfers: ignored,
        content_digest,
    })
}
impl Page {
    pub fn validate(&self) -> Result<()> {
        if self.expected_revision < 0
            || self.anchor_block > i64::MAX as u64
            || !["stream", "backfill", "reorg", "promote"].contains(&self.mode.as_str())
            || self.blocks.is_empty()
            || self.blocks.len() > 8
        {
            return Err("invalid_fixture_page");
        }
        hex(&self.anchor_hash, 32)?;
        public_fixture(&serde_json::to_value(self).map_err(|_| "invalid_fixture_page")?)
    }
    pub fn parse(&self) -> Result<Vec<Block>> {
        self.validate()?;
        self.blocks
            .iter()
            .map(|o| {
                let a = peer(&o.primary, &o.finality)?;
                let b = peer(&o.secondary, &o.finality)?;
                if a != b {
                    return Err("fixture_peer_disagreement");
                }
                Ok(a)
            })
            .collect()
    }
}
pub fn examples() -> Result<Value> {
    let p: Value = serde_json::from_str(include_str!("../fixtures/certification.json"))
        .map_err(|_| "invalid_fixture_pack")?;
    Ok(
        json!({"source_mode":"rpc_shaped_fixture","stream":{"name":"Base USDC fixture watch","anchor_block":p["anchor_block"],"anchor_hash":p["anchor_hash"],"watch_addresses":p["watch_addresses"]},"stream_page":p["stream_pages"][0],"backfill_page":p["backfill_page"],"reorg_page":p["reorg_page"],"safe_page":p["safe_page"],"finalize_page":p["finalize_page"],"safe_backfill_page":p["safe_backfill_page"],"finalize_backfill_page":p["finalize_backfill_page"],"safe_reorg_page":p["safe_reorg_page"],"finalize_reorg_page":p["finalize_reorg_page"],"live_ingestion":false}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pack() -> Value {
        serde_json::from_str(include_str!("../fixtures/certification.json")).unwrap_or_default()
    }
    #[test]
    fn uint256_and_hex_boundaries() {
        assert_eq!(
            decimal(&format!("0x{}", "ff".repeat(32))).ok().as_deref(),
            Some("115792089237316195423570985008687907853269984665640564039457584007913129639935")
        );
        assert!(quantity("0x01").is_err());
        assert!(quantity("0x").is_err());
        assert!(hex("0x00", 32).is_err());
        assert!(address(&format!("0x{}", "00".repeat(20))).is_err());
    }
    #[test]
    fn independent_python_oracle() {
        let p = pack();
        let page: Page = serde_json::from_value(p["backfill_page"].clone())
            .unwrap_or_else(|_| panic!("fixture"));
        let decoded = page.parse().unwrap_or_else(|e| panic!("{e}"));
        let events: Vec<_> = decoded.iter().flat_map(|b| b.transfers.clone()).collect();
        assert_eq!(
            serde_json::to_value(events).ok(),
            Some(p["expected_transfers"].clone())
        );
        assert_eq!(decoded.len(), 8);
    }
    #[test]
    fn independent_negative_matrix() {
        for case in pack()["cases"].as_array().into_iter().flatten() {
            let p: Page =
                serde_json::from_value(case["page"].clone()).unwrap_or_else(|_| panic!("fixture"));
            assert_eq!(p.parse().is_ok(), case["valid"] == true, "{}", case["name"]);
        }
    }
    #[test]
    fn distinct_finality_and_zero_events() {
        let p = pack();
        for (name, level) in [
            ("stream_pages", "unsafe_fixture"),
            ("safe_page", "safe_fixture"),
            ("finalize_page", "finalized_fixture"),
        ] {
            let v = if name == "stream_pages" {
                p[name][0].clone()
            } else {
                p[name].clone()
            };
            let page: Page = serde_json::from_value(v).unwrap_or_else(|_| panic!("fixture"));
            assert!(
                page.parse()
                    .is_ok_and(|b| b.iter().all(|b| b.finality == level))
            );
        }
    }
    #[test]
    fn private_depth_and_page_bounds() {
        assert!(public_fixture(&json!({"private_key":"forbidden"})).is_err());
        let mut p: Page = serde_json::from_value(pack()["backfill_page"].clone())
            .unwrap_or_else(|_| panic!("fixture"));
        p.blocks.extend(p.blocks.clone());
        assert!(p.validate().is_err());
    }
}
