//! Bounded legacy SPL transfer decoding and RPC-shaped fixture consistency.
//! This module does not verify transaction signatures or certify live finality.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
pub const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
pub const GENESIS: &str = "5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d";
pub const VERSION: &str = "2026-11-12.1";
pub fn examples() -> Result<Value> {
    let pack: Value = serde_json::from_str(include_str!("../fixtures/certification.json"))
        .map_err(|_| "fixture_pack_invalid")?;
    let mut first = pack["stream_pages"][0].clone();
    let mut fork = first.clone();
    fork["mode"] = json!("reorg");
    let alternate=pack["cases"].as_array().ok_or("fixture_cases")?.iter().find(|v|v["name"]=="peer_blockhash_disagreement").ok_or("fixture_case_missing")?["page"]["blocks"][0]["secondary"]["block"]["result"]["blockhash"].clone();
    for peer in ["primary", "secondary"] {
        fork["blocks"][0][peer]["block"]["result"]["blockhash"] = alternate.clone();
    }
    let mut finalized = first.clone();
    finalized["mode"] = json!("finalize");
    finalized["blocks"][0]["commitment"] = json!("finalized");
    for peer in ["primary", "secondary"] {
        for status in finalized["blocks"][0][peer]["statuses"]["result"]["value"]
            .as_array_mut()
            .ok_or("fixture_statuses")?
        {
            status["confirmationStatus"] = json!("finalized");
            status["confirmations"] = Value::Null;
        }
    }
    first["mode"] = json!("stream");
    Ok(
        json!({"source_mode":"rpc_shaped_fixture","note":"Public synthetic identifiers/signatures; not transaction signatures or receiving addresses","stream":{"name":"Solana fixture watch","anchor_slot":pack["anchor_slot"],"anchor_hash":pack["anchor_hash"],"watch_token_accounts":pack["watch_token_accounts"]},"stream_page":first,"backfill_page":pack["backfill_page"],"reorg_page":fork,"finalize_page":finalized,"finalize_backfill_page":pack["finalize_page"],"live_ingestion":false}),
    )
}
type Result<T> = std::result::Result<T, &'static str>;
pub fn digest<T: Serialize>(v: &T) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).map_err(|_| "serialization_failed")?)
    ))
}
pub fn base58(value: &str, length: usize) -> Result<Vec<u8>> {
    if value.is_empty() || value.len() > 180 || length > 128 {
        return Err("invalid_base58_length");
    }
    let alphabet = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut bytes = vec![0_u8; length];
    for c in value.bytes() {
        let mut carry = alphabet
            .iter()
            .position(|v| *v == c)
            .ok_or("invalid_base58_character")? as u32;
        for b in bytes.iter_mut().rev() {
            carry += u32::from(*b) * 58;
            *b = (carry & 255) as u8;
            carry >>= 8;
        }
        if carry != 0 {
            return Err("base58_overflow");
        }
    }
    let leading = value.bytes().take_while(|v| *v == b'1').count();
    let numeric = bytes.iter().position(|v| *v != 0).map_or(0, |i| length - i);
    if leading + numeric != length {
        return Err("noncanonical_base58_length");
    }
    Ok(bytes)
}
pub fn address(v: &str) -> Result<()> {
    base58(v, 32).map(|_| ())
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or("missing_string_field")
}
fn number(v: &Value, key: &str) -> Result<u64> {
    v.get(key)
        .and_then(Value::as_u64)
        .filter(|v| *v <= i64::MAX as u64)
        .ok_or("invalid_integer_field")
}
fn array<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or("missing_array_field")
}
fn raw(v: &str) -> Result<u64> {
    if v.is_empty() || (v.len() > 1 && v.starts_with('0')) || !v.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("noncanonical_raw_units");
    }
    v.parse::<u64>().map_err(|_| "raw_units_overflow")
}
fn rpc(v: &Value) -> Result<&Value> {
    if text(v, "jsonrpc")? != "2.0"
        || v.get("id").is_none()
        || v.get("error").is_some_and(|v| !v.is_null())
    {
        return Err("invalid_rpc_envelope");
    }
    v.get("result")
        .filter(|v| !v.is_null())
        .ok_or("rpc_result_unavailable")
}
pub fn public_fixture(v: &Value) -> Result<()> {
    fn walk(v: &Value, depth: usize, nodes: &mut usize) -> Result<()> {
        *nodes += 1;
        if depth > 32 || *nodes > 50000 {
            return Err("fixture_structure_limit");
        }
        match v {
            Value::Object(o) => {
                for (k, v) in o {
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
                        return Err("private_material_field_rejected");
                    }
                    walk(v, depth + 1, nodes)?;
                }
            }
            Value::Array(a) => {
                for v in a {
                    walk(v, depth + 1, nodes)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    walk(v, 0, &mut 0)
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub genesis: Value,
    pub produced_slots: Value,
    pub block: Value,
    pub status_signatures: Vec<String>,
    pub statuses: Value,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub slot: u64,
    pub commitment: String,
    pub skipped_slots: Vec<u64>,
    pub primary: Peer,
    pub secondary: Peer,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub expected_revision: i64,
    pub mode: String,
    pub anchor_slot: u64,
    pub anchor_hash: String,
    pub blocks: Vec<Observation>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Transfer {
    pub event_key: String,
    pub signature: String,
    pub instruction_path: String,
    pub source_token_account: String,
    pub destination_token_account: String,
    pub sender_owner: String,
    pub recipient_owner: String,
    pub mint: String,
    pub asset_id: String,
    pub asset_version: String,
    pub amount_raw: String,
    pub decimals: u8,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Block {
    pub slot: u64,
    pub blockhash: String,
    pub parent_slot: u64,
    pub previous_blockhash: String,
    pub finality: String,
    pub transfers: Vec<Transfer>,
    pub failed_transactions: Vec<String>,
    pub content_digest: String,
}
#[derive(Clone)]
struct Balance {
    mint: String,
    owner: String,
    pre: Option<u64>,
    post: Option<u64>,
}
fn token(mint: &str) -> Result<azums_registry::Asset> {
    for id in ["USDC_SOL", "USDT_SOL"] {
        let a = azums_registry::asset(id, VERSION)?;
        if a.token_identifier == mint {
            return Ok(a);
        }
    }
    Err("unsupported_or_spoofed_mint")
}
fn balances(meta: &Value, keys: &[String]) -> Result<BTreeMap<String, Balance>> {
    let mut result: BTreeMap<String, Balance> = BTreeMap::new();
    for (field, pre) in [("preTokenBalances", true), ("postTokenBalances", false)] {
        let values = array(meta, field)?;
        if values.len() > 256 {
            return Err("token_balance_limit");
        }
        let mut seen = BTreeSet::new();
        for v in values {
            let index = number(v, "accountIndex")? as usize;
            let key = keys
                .get(index)
                .ok_or("token_balance_account_index")?
                .clone();
            if !seen.insert(key.clone()) {
                return Err("duplicate_token_balance");
            }
            let mint = text(v, "mint")?;
            address(mint)?;
            // Unknown mints are retained in the balance map; a transfer cannot
            // acquire a supported symbol by claiming a different parsed mint.
            let owner = text(v, "owner")?;
            address(owner)?;
            if text(v, "programId")? != TOKEN_PROGRAM {
                return Err("unsupported_token_program");
            }
            let amount = raw(text(&v["uiTokenAmount"], "amount")?)?;
            let decimals = number(&v["uiTokenAmount"], "decimals")?;
            if let Ok(a) = token(mint)
                && decimals != u64::from(a.decimals)
            {
                return Err("wrong_token_decimals");
            }
            let b = result.entry(key).or_insert(Balance {
                mint: mint.into(),
                owner: owner.into(),
                pre: None,
                post: None,
            });
            if b.mint != mint || b.owner != owner {
                return Err("token_owner_or_mint_changed");
            }
            if pre {
                b.pre = Some(amount);
            } else {
                b.post = Some(amount);
            }
        }
    }
    Ok(result)
}
fn instruction(
    v: &Value,
    path: &str,
    keys: &[String],
    balances: &BTreeMap<String, Balance>,
    sig: &str,
) -> Result<Option<Transfer>> {
    let program = if let Some(id) = v.get("programId").and_then(Value::as_str) {
        id
    } else {
        keys.get(number(v, "programIdIndex")? as usize)
            .ok_or("program_index_invalid")?
    };
    if program != TOKEN_PROGRAM {
        if v.get("program").and_then(Value::as_str) == Some("spl-token") {
            return Err("spoofed_token_program");
        }
        return Ok(None);
    }
    let (source, destination, mint, amount, decimals) = if let Some(p) = v.get("parsed") {
        let kind = text(p, "type")?;
        if !["transfer", "transferChecked"].contains(&kind) {
            return Ok(None);
        }
        let info = &p["info"];
        let source = text(info, "source")?.to_string();
        let destination = text(info, "destination")?.to_string();
        address(text(info, "authority")?)?;
        if kind == "transferChecked" {
            (
                source,
                destination,
                Some(text(info, "mint")?.to_string()),
                raw(text(&info["tokenAmount"], "amount")?)?,
                Some(number(&info["tokenAmount"], "decimals")?),
            )
        } else {
            (source, destination, None, raw(text(info, "amount")?)?, None)
        }
    } else {
        let data = text(v, "data")?;
        // Encoded SPL Transfer and TransferChecked are exactly 9 and 10 bytes.
        let decoded = base58(data, 9)
            .or_else(|_| base58(data, 10))
            .or_else(|_| base58(data, 1));
        let bytes = match decoded {
            Ok(b) => b,
            Err(_) => return Err("unsupported_or_malformed_token_encoding"),
        };
        let opcode = bytes[0];
        if opcode != 3 && opcode != 12 {
            return Ok(None);
        }
        let expected = if opcode == 3 { 9 } else { 10 };
        if bytes.len() != expected {
            return Err("invalid_transfer_payload_length");
        }
        let accounts = array(v, "accounts")?;
        let at = |i: usize| -> Result<String> {
            let index = accounts
                .get(i)
                .and_then(Value::as_u64)
                .ok_or("instruction_account_index")? as usize;
            keys.get(index).cloned().ok_or("instruction_account_index")
        };
        if accounts.len() < if opcode == 3 { 3 } else { 4 } {
            return Err("transfer_account_count");
        }
        let amount = u64::from_le_bytes(
            bytes[1..9]
                .try_into()
                .map_err(|_| "transfer_amount_encoding")?,
        );
        if opcode == 3 {
            (at(0)?, at(1)?, None, amount, None)
        } else {
            (
                at(0)?,
                at(2)?,
                Some(at(1)?),
                amount,
                Some(u64::from(bytes[9])),
            )
        }
    };
    address(&source)?;
    address(&destination)?;
    if source == destination || amount == 0 {
        return Err("self_or_zero_transfer");
    }
    let from = balances
        .get(&source)
        .ok_or("source_token_metadata_missing")?;
    let to = balances
        .get(&destination)
        .ok_or("destination_token_metadata_missing")?;
    if from.mint != to.mint || mint.as_ref().is_some_and(|m| m != &from.mint) {
        return Err("transfer_mint_mismatch");
    }
    let asset = token(&from.mint)?;
    if decimals.is_some_and(|d| d != u64::from(asset.decimals)) {
        return Err("wrong_instruction_decimals");
    }
    Ok(Some(Transfer {
        event_key: format!(
            "{:x}",
            Sha256::digest(format!("solana-spl-v1|{sig}|{path}"))
        ),
        signature: sig.into(),
        instruction_path: path.into(),
        source_token_account: source,
        destination_token_account: destination,
        sender_owner: from.owner.clone(),
        recipient_owner: to.owner.clone(),
        mint: from.mint.clone(),
        asset_id: asset.asset_id,
        asset_version: asset.asset_version,
        amount_raw: amount.to_string(),
        decimals: asset.decimals,
    }))
}
fn transaction(v: &Value) -> Result<(String, Vec<Transfer>, Value)> {
    if v.get("version")
        .is_none_or(|v| !(v == "legacy" || v.as_u64() == Some(0)))
    {
        return Err("unsupported_transaction_version");
    }
    let tx = &v["transaction"];
    let signatures = array(tx, "signatures")?;
    if signatures.is_empty() || signatures.len() > 64 {
        return Err("signature_count");
    }
    for s in signatures {
        base58(s.as_str().ok_or("invalid_signature")?, 64)?;
    }
    let signature = signatures[0]
        .as_str()
        .ok_or("invalid_signature")?
        .to_string();
    let meta = v
        .get("meta")
        .filter(|v| v.is_object())
        .ok_or("transaction_metadata_missing")?;
    let error = meta.get("err").ok_or("transaction_result_missing")?.clone();
    if !error.is_null() {
        return Ok((signature, vec![], error));
    }
    let message = &tx["message"];
    address(text(message, "recentBlockhash")?)?;
    let entries = array(message, "accountKeys")?;
    if entries.len() > 256 {
        return Err("account_key_limit");
    }
    let parsed = entries.first().is_some_and(Value::is_object);
    let mut keys = vec![];
    for k in entries {
        let key = if parsed {
            text(k, "pubkey")?
        } else {
            k.as_str().ok_or("account_key_type")?
        };
        address(key)?;
        keys.push(key.into());
    }
    if !parsed && let Some(loaded) = meta.get("loadedAddresses").filter(|v| !v.is_null()) {
        for field in ["writable", "readonly"] {
            for key in array(loaded, field)? {
                let key = key.as_str().ok_or("loaded_address_type")?;
                address(key)?;
                keys.push(key.into());
            }
        }
    }
    if keys.len() > 256 || keys.iter().collect::<BTreeSet<_>>().len() != keys.len() {
        return Err("duplicate_or_excess_account_keys");
    }
    let balances = balances(meta, &keys)?;
    let outer = array(message, "instructions")?;
    if outer.len() > 128 {
        return Err("instruction_limit");
    }
    let mut result = vec![];
    for (i, v) in outer.iter().enumerate() {
        if let Some(event) = instruction(v, &format!("outer:{i}"), &keys, &balances, &signature)? {
            result.push(event);
        }
    }
    let empty = vec![];
    let inner = match meta.get("innerInstructions") {
        Some(Value::Null) => &empty,
        Some(Value::Array(a)) => a,
        _ => return Err("inner_instruction_metadata_missing"),
    };
    let mut seen = BTreeSet::new();
    let mut count = outer.len();
    for group in inner {
        let parent = number(group, "index")? as usize;
        if parent >= outer.len() || !seen.insert(parent) {
            return Err("inner_instruction_parent");
        }
        for (i, v) in array(group, "instructions")?.iter().enumerate() {
            count += 1;
            if count > 256 {
                return Err("instruction_limit");
            }
            if let Some(event) = instruction(
                v,
                &format!("inner:{parent}:{i}"),
                &keys,
                &balances,
                &signature,
            )? {
                result.push(event);
            }
        }
    }
    let mut net: BTreeMap<String, i128> = BTreeMap::new();
    for event in &result {
        let amount = i128::from(raw(&event.amount_raw)?);
        *net.entry(event.source_token_account.clone()).or_default() -= amount;
        *net.entry(event.destination_token_account.clone())
            .or_default() += amount;
    }
    for (key, b) in &balances {
        if token(&b.mint).is_ok() {
            let delta = i128::from(b.post.unwrap_or(0)) - i128::from(b.pre.unwrap_or(0));
            if delta != *net.get(key).unwrap_or(&0) {
                return Err("unexplained_token_balance_delta");
            }
        }
    }
    result.sort_by(|a, b| a.instruction_path.cmp(&b.instruction_path));
    Ok((signature, result, error))
}
fn peer(v: &Peer, slot: u64, commitment: &str) -> Result<Block> {
    if rpc(&v.genesis)?.as_str() != Some(GENESIS) {
        return Err("wrong_solana_genesis");
    }
    let block = rpc(&v.block)?;
    let blockhash = text(block, "blockhash")?;
    let previous = text(block, "previousBlockhash")?;
    address(blockhash)?;
    address(previous)?;
    let parent = number(block, "parentSlot")?;
    if parent >= slot {
        return Err("invalid_parent_slot");
    }
    if rpc(&v.produced_slots)? != &json!([slot]) {
        return Err("produced_slot_range_disagreement");
    }
    let transactions = array(block, "transactions")?;
    if transactions.len() > 64 || v.status_signatures.len() != transactions.len() {
        return Err("transaction_or_status_count");
    }
    let statuses = rpc(&v.statuses)?;
    if number(&statuses["context"], "slot")? < slot {
        return Err("stale_status_context");
    }
    let statuses = array(statuses, "value")?;
    if statuses.len() != transactions.len() {
        return Err("signature_status_count");
    }
    let mut transfers = vec![];
    let mut failed = vec![];
    let mut seen = BTreeSet::new();
    for (i, tx) in transactions.iter().enumerate() {
        let (sig, events, err) = transaction(tx)?;
        if !seen.insert(sig.clone()) || sig != v.status_signatures[i] {
            return Err("duplicate_or_wrong_signature_identity");
        }
        let status = &statuses[i];
        if number(status, "slot")? != slot
            || text(status, "confirmationStatus")? != commitment
            || status.get("err") != Some(&err)
        {
            return Err("signature_status_disagreement");
        }
        if commitment == "finalized" && status.get("confirmations") != Some(&Value::Null) {
            return Err("finalized_status_requires_rooted_confirmation");
        }
        if err.is_null() {
            transfers.extend(events);
        } else {
            failed.push(sig);
        }
    }
    let content_digest = digest(
        &json!({"slot":slot,"blockhash":blockhash,"parent_slot":parent,"previous_blockhash":previous,"transfers":transfers,"failed_transactions":failed}),
    )?;
    Ok(Block {
        slot,
        blockhash: blockhash.into(),
        parent_slot: parent,
        previous_blockhash: previous.into(),
        finality: format!("{commitment}_fixture"),
        transfers,
        failed_transactions: failed,
        content_digest,
    })
}
impl Observation {
    pub fn parse(&self) -> Result<Block> {
        if self.slot > i64::MAX as u64
            || self.skipped_slots.len() > 256
            || !["confirmed", "finalized"].contains(&self.commitment.as_str())
        {
            return Err("invalid_fixture_commitment_or_slot");
        }
        let a = peer(&self.primary, self.slot, &self.commitment)?;
        let b = peer(&self.secondary, self.slot, &self.commitment)?;
        if a != b {
            return Err("fixture_peer_disagreement");
        }
        if self.slot - a.parent_slot > 257
            || self.skipped_slots != (a.parent_slot + 1..self.slot).collect::<Vec<_>>()
        {
            return Err("skipped_slot_coverage_mismatch");
        }
        Ok(a)
    }
}
impl Page {
    pub fn parse(&self) -> Result<Vec<Block>> {
        if self.expected_revision < 0
            || !["stream", "backfill", "reorg", "finalize"].contains(&self.mode.as_str())
            || self.blocks.is_empty()
            || self.blocks.len() > 8
            || self.anchor_slot > i64::MAX as u64
        {
            return Err("invalid_fixture_page");
        }
        address(&self.anchor_hash)?;
        public_fixture(&serde_json::to_value(self).map_err(|_| "invalid_fixture_page")?)?;
        self.blocks.iter().map(Observation::parse).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn base58_lengths_and_boundaries() {
        assert_eq!(base58(&"1".repeat(32), 32).ok(), Some(vec![0; 32]));
        assert!(base58(&"1".repeat(33), 32).is_err());
        assert!(base58("0OIl", 32).is_err());
        assert!(address(TOKEN_PROGRAM).is_ok());
        assert!(address(GENESIS).is_ok());
        assert!(base58(&"z".repeat(180), 32).is_err());
    }
    #[test]
    fn private_and_bounded_inputs() {
        assert!(public_fixture(&json!({"result":{"private_key":"rejected"}})).is_err());
        assert!(raw("01").is_err());
        assert!(raw("18446744073709551616").is_err());
        assert_eq!(raw("18446744073709551615").ok(), Some(u64::MAX));
    }
    #[test]
    fn instruction_keys_are_signature_and_path_bound() {
        let a = format!("{:x}", Sha256::digest("solana-spl-v1|signature|outer:0"));
        let b = format!("{:x}", Sha256::digest("solana-spl-v1|signature|inner:0:0"));
        assert_ne!(a, b);
    }
    #[test]
    fn independent_python_spl_oracle_matches_all_formats() -> Result<()> {
        let pack: Value = serde_json::from_str(include_str!("../fixtures/certification.json"))
            .map_err(|_| "fixture_pack")?;
        let page: Page =
            serde_json::from_value(pack["backfill_page"].clone()).map_err(|_| "fixture_page")?;
        let mut actual: Vec<Transfer> = page
            .parse()?
            .into_iter()
            .flat_map(|b| b.transfers)
            .collect();
        let mut expected: Vec<Transfer> =
            serde_json::from_value(pack["expected_transfers"].clone())
                .map_err(|_| "fixture_oracle")?;
        actual.sort_by(|a, b| a.event_key.cmp(&b.event_key));
        expected.sort_by(|a, b| a.event_key.cmp(&b.event_key));
        assert_eq!(actual, expected);
        assert_eq!(actual.len(), 100);
        Ok(())
    }
    #[test]
    fn negative_fixture_matrix_and_historical_expiry() -> Result<()> {
        let pack: Value = serde_json::from_str(include_str!("../fixtures/certification.json"))
            .map_err(|_| "fixture_pack")?;
        for case in pack["cases"].as_array().ok_or("fixture_cases")? {
            let page: Page =
                serde_json::from_value(case["page"].clone()).map_err(|_| "fixture_page")?;
            let result = page.parse();
            assert_eq!(
                result.is_ok(),
                case["valid"].as_bool().ok_or("fixture_expectation")?,
                "{}",
                case["name"]
            );
            if let Ok(blocks) = result {
                assert_eq!(
                    blocks.iter().map(|b| b.transfers.len()).sum::<usize>(),
                    case["event_count"].as_u64().ok_or("fixture_count")? as usize
                );
            }
        }
        Ok(())
    }
}
