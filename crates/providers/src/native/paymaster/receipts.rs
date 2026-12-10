//! A bundle receipt is not a payment receipt. Correlate one authenticated
//! original UserOperation with the pinned EntryPoint event and its own token
//! effects, retaining failures and their actual paymaster charge separately.
use super::*;
use crate::alchemy::Alchemy;
mod bundle;

pub struct UserOperationObservation {
    document: Value,
}
impl UserOperationObservation {
    pub fn document(&self) -> Value {
        self.document.clone()
    }
}
fn text<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v[name].as_str().ok_or("operation receipt field missing")
}
fn same(v: &Value, name: &str, expected: &str, size: usize) -> Result<()> {
    if azums_base::hex(text(v, name)?, size)? != azums_base::hex(expected, size)? {
        return Err("operation receipt identity changed");
    }
    Ok(())
}
fn quantity(v: &Value) -> Result<u64> {
    usdc::quantity(v)
}
fn topics(log: &Value) -> Result<&Vec<Value>> {
    log["topics"]
        .as_array()
        .filter(|v| v.len() <= 4)
        .ok_or("bounded event topics required")
}
fn topic_is(log: &Value, expected: &str) -> bool {
    log["topics"][0]
        .as_str()
        .is_some_and(|v| v.eq_ignore_ascii_case(expected))
}
fn event(signature: &str) -> String {
    format!("0x{}", hex(&keccak(signature.as_bytes())))
}
fn word(bytes: &[u8]) -> Result<u64> {
    if bytes.len() != 32 || bytes[..24].iter().any(|v| *v != 0) {
        return Err("bounded exact event integer required");
    }
    Ok(u64::from_be_bytes(
        bytes[24..]
            .try_into()
            .map_err(|_| "event integer missing")?,
    ))
}
fn event_data(log: &Value, words: usize) -> Result<Vec<u8>> {
    let raw = text(log, "data")?;
    if !raw.starts_with("0x") || raw.len() != 2 + 64 * words {
        return Err("exact event data required");
    }
    unhex(raw)
}
fn indexed_address(v: &Value, expected: &str) -> Result<()> {
    let s = v.as_str().ok_or("event address missing")?;
    let expected = azums_base::hex(expected, 20)?;
    if azums_base::hex(s, 32)? != format!("0x{}{}", "00".repeat(12), &expected[2..]) {
        return Err("event indexed address differs from original");
    }
    Ok(())
}
struct Evidence {
    summary: Value,
    transaction: Value,
    receipt: Value,
    block: Value,
    finalized: Value,
    inclusion_code: Value,
    block_after: Value,
}
fn observe(original: &RetainedUserOperation, e: Evidence) -> Result<UserOperationObservation> {
    let op = &original.signed.operation;
    let summary = &e.summary;
    let receipt = &e.receipt;
    let tx = &e.transaction;
    let hash = original.hash();
    same(summary, "userOpHash", &hash, 32)?;
    same(summary, "entryPoint", ENTRY_POINT, 20)?;
    same(summary, "sender", &op.account, 20)?;
    same(summary, "paymaster", &op.paymaster, 20)?;
    if quantity(&summary["nonce"])? != exact(&op.nonce, u64::MAX, true)? {
        return Err("original operation nonce changed");
    }
    let transaction_hash = text(receipt, "transactionHash")?;
    azums_base::hex(transaction_hash, 32)?;
    same(&summary["receipt"], "transactionHash", transaction_hash, 32)?;
    same(tx, "hash", transaction_hash, 32)?;
    same(receipt, "to", ENTRY_POINT, 20)?;
    same(tx, "to", ENTRY_POINT, 20)?;
    same(receipt, "from", text(tx, "from")?, 20)?;
    evm_address(text(tx, "from")?)?;
    if quantity(&receipt["status"])? != 1
        || quantity(&tx["chainId"])? != CHAIN
        || quantity(&tx["value"])? != 0
    {
        return Err("successful original Base EntryPoint bundle required");
    }
    let bundle_items = bundle::decode(text(tx, "input")?, &original.signed)?;
    account::code(&e.inclusion_code, &original.entry_code_sha256)?;
    let position = quantity(&receipt["blockNumber"])?;
    let block_hash = text(receipt, "blockHash")?;
    same(tx, "blockHash", block_hash, 32)?;
    same(&e.block, "hash", block_hash, 32)?;
    same(&e.block_after, "hash", block_hash, 32)?;
    same(&summary["receipt"], "blockHash", block_hash, 32)?;
    let final_number = quantity(&e.finalized["number"])?;
    azums_base::hex(text(&e.finalized, "hash")?, 32)?;
    if position < original.owner_position()
        || quantity(&tx["blockNumber"])? != position
        || quantity(&e.block["number"])? != position
        || quantity(&e.block_after["number"])? != position
        || final_number < position
        || quantity(&summary["receipt"]["blockNumber"])? != position
    {
        return Err("original inclusion is not consistently finalized");
    }
    if final_number == position {
        same(&e.finalized, "hash", block_hash, 32)?;
    }
    let index = quantity(&receipt["transactionIndex"])?;
    if quantity(&tx["transactionIndex"])? != index
        || quantity(&summary["receipt"]["transactionIndex"])? != index
    {
        return Err("original bundle index changed");
    }
    let transactions = e.block["transactions"]
        .as_array()
        .filter(|v| v.len() <= 100000)
        .ok_or("bounded inclusion block required")?;
    let index_usize = usize::try_from(index).map_err(|_| "bundle index overflow")?;
    if transactions
        .get(index_usize)
        .and_then(Value::as_str)
        .is_none_or(|v| !v.eq_ignore_ascii_case(transaction_hash))
        || transactions
            .iter()
            .filter(|v| {
                v.as_str()
                    .is_some_and(|v| v.eq_ignore_ascii_case(transaction_hash))
            })
            .count()
            != 1
    {
        return Err("original bundle missing or repeated in inclusion block");
    }
    let logs = receipt["logs"]
        .as_array()
        .filter(|v| v.len() <= 4096)
        .ok_or("bounded full bundle logs required")?;
    let user_event =
        event("UserOperationEvent(bytes32,address,address,uint256,bool,uint256,uint256)");
    let before_event = event("BeforeExecution()");
    let deployed_event = event("AccountDeployed(bytes32,address,address,address)");
    let transfer_event = event("Transfer(address,address,uint256)");
    let prefund_event = event("UserOperationPrefundTooLow(bytes32,address,uint256)");
    let mut previous_index = None;
    let mut before = None;
    let mut boundary = None;
    let mut target = None;
    let mut seen = std::collections::BTreeSet::new();
    let mut event_count = 0;
    for (n, log) in logs.iter().enumerate() {
        same(log, "transactionHash", transaction_hash, 32)?;
        same(log, "blockHash", block_hash, 32)?;
        let log_index = quantity(&log["logIndex"])?;
        if quantity(&log["blockNumber"])? != position
            || quantity(&log["transactionIndex"])? != index
            || log["removed"] != false
            || previous_index.is_some_and(|v| v >= log_index)
        {
            return Err("removed, reordered, repeated or foreign bundle log");
        }
        previous_index = Some(log_index);
        azums_base::hex(text(log, "address")?, 20)?;
        for t in topics(log)? {
            azums_base::hex(t.as_str().ok_or("event topic missing")?, 32)?;
        }
        if !text(log, "address")?.eq_ignore_ascii_case(ENTRY_POINT) {
            continue;
        }
        if topic_is(log, &before_event) {
            if before.is_some() || topics(log)?.len() != 1 || text(log, "data")? != "0x" {
                return Err("exactly one original execution boundary required");
            }
            before = Some(n);
            boundary = Some(n);
        } else if topic_is(log, &deployed_event) {
            if topics(log)?
                .get(1)
                .and_then(Value::as_str)
                .is_some_and(|v| v.eq_ignore_ascii_case(&hash))
            {
                return Err("original operation excludes account deployment");
            }
        } else if topic_is(log, &user_event) {
            let t = topics(log)?;
            if before.is_none() || t.len() != 4 {
                return Err("operation event outside execution boundary");
            }
            let event_hash = azums_base::hex(t[1].as_str().ok_or("event hash missing")?, 32)?;
            if !seen.insert(event_hash.clone()) {
                return Err("repeated operation identity in bundle");
            }
            let item = bundle_items
                .get(event_count)
                .ok_or("extra operation event absent from bundle")?;
            let fields = event_data(log, 4)?;
            if event_hash != item.hash || fields[..32] != item.nonce {
                return Err("operation event does not match ordered bundle inventory");
            }
            indexed_address(&t[2], &item.sender)?;
            indexed_address(&t[3], &item.paymaster)?;
            event_count += 1;
            if event_hash.eq_ignore_ascii_case(&hash) {
                if target.is_some() {
                    return Err("repeated original operation event");
                }
                target = Some((boundary.ok_or("operation start boundary missing")?, n));
            }
            // Every authentic UserOperationEvent ends that operation, regardless
            // of its success. Other operations may use this very same account.
            boundary = Some(n);
        }
    }
    if event_count != bundle_items.len() {
        return Err("bundle operation event inventory incomplete");
    }
    let (start, end) = target.ok_or("original operation event not found")?;
    let event_log = &logs[end];
    let t = topics(event_log)?;
    indexed_address(&t[2], &op.account)?;
    indexed_address(&t[3], &op.paymaster)?;
    let words = event_data(event_log, 4)?;
    if word(&words[..32])? != exact(&op.nonce, u64::MAX, true)? {
        return Err("operation event nonce changed");
    }
    let succeeded = match word(&words[32..64])? {
        0 => false,
        1 => true,
        _ => return Err("noncanonical operation success word"),
    };
    let cost = word(&words[64..96])?;
    let gas = word(&words[96..])?;
    let prefund = exact(&op.fees.prefund_wei()?, 200_000_000_000_000_000, false)?;
    let fees = op.fees.values()?;
    let gas_price = fees[3].min(
        quantity(&e.block["baseFeePerGas"])?
            .checked_add(fees[4])
            .ok_or("operation gas price overflow")?,
    );
    let computed = u128::from(gas) * u128::from(gas_price);
    let mut capped = false;
    for log in &logs[start + 1..end] {
        if text(log, "address")?.eq_ignore_ascii_case(ENTRY_POINT) && topic_is(log, &prefund_event)
        {
            let t = topics(log)?;
            if capped
                || t.len() != 3
                || t[1].as_str().is_none_or(|v| !v.eq_ignore_ascii_case(&hash))
                || word(&event_data(log, 1)?)? != exact(&op.nonce, u64::MAX, true)?
            {
                return Err("original prefund failure event differs");
            }
            indexed_address(&t[2], &op.account)?;
            capped = true;
        }
    }
    if gas == 0
        || gas > 100_000_000
        || cost > prefund
        || if capped {
            succeeded || cost != prefund
        } else {
            u128::from(cost) != computed
        }
        || summary["success"].as_bool() != Some(succeeded)
        || quantity(&summary["actualGasCost"])? != cost
        || quantity(&summary["actualGasUsed"])? != gas
    {
        return Err("original operation outcome or paymaster charge disagrees");
    }
    let mut transfer_index = None;
    for log in &logs[start + 1..end] {
        if !text(log, "address")?.eq_ignore_ascii_case(crate::balances::BASE_USDC)
            || !topic_is(log, &transfer_event)
        {
            continue;
        }
        let token_topics = topics(log)?;
        if !succeeded || transfer_index.is_some() || token_topics.len() != 3 {
            return Err("unexpected USDC effect in original operation");
        }
        indexed_address(&token_topics[1], &op.account)?;
        indexed_address(&token_topics[2], &op.recipient)?;
        if word(&event_data(log, 1)?)? != exact(&op.amount_raw, 100_000_000, false)? {
            return Err("original USDC amount differs");
        }
        transfer_index = Some(quantity(&log["logIndex"])?);
    }
    if succeeded && transfer_index.is_none() {
        return Err("original successful operation has no exact USDC effect");
    }
    let evidence_sha256 = crate::digest(
        &serde_json::to_vec(&json!([
            original.document()?,
            e.summary,
            e.transaction,
            e.receipt,
            e.block,
            e.finalized,
            e.inclusion_code,
            e.block_after
        ]))
        .map_err(|_| "operation receipt evidence encoding failed")?,
    );
    Ok(UserOperationObservation {
        document: json!({
            "network":"base_sepolia","chain_id":CHAIN,"entry_point":ENTRY_POINT,
            "user_operation_hash":hash,"bundle_transaction_id":transaction_hash,
            "account":op.account,"owner":op.owner,"recipient":op.recipient,"nonce":op.nonce,
            "asset":"USDC","token_identifier":crate::balances::BASE_USDC,"decimals":6,
            "amount_raw":if succeeded {op.amount_raw.as_str()} else {"0"},
            "execution_outcome":if succeeded {"succeeded"} else {"failed"},
            "transfer_log_index":transfer_index.map(|v| v.to_string()),
            "user_operation_event_log_index":quantity(&event_log["logIndex"])?.to_string(),
            "position":position.to_string(),"block_hash":block_hash,
            "operation_start_log_index":quantity(&logs[start]["logIndex"])?.to_string(),
            "operation_event_log_index":quantity(&event_log["logIndex"])?.to_string(),
            "paymaster":op.paymaster,"actual_paymaster_cost_wei":cost.to_string(),"actual_operation_gas_used":gas.to_string(),
            "entry_point_paymaster_charge_verified":true,"provider_invoice_verified":false,
            "entry_point_cost_capped_to_prefund":capped,
            "network_fee_complete":false,"evidence_sha256":evidence_sha256,
            "testnet":true,"finality":"single_provider_reported_finalized",
            "independent_finality_certified":false,"fresh_owner_state":false,
            "financial_admission_verified":false,"ledger_credit_created":false,"billing_operation_created":false
        }),
    })
}
impl Alchemy {
    /// Read-only reconciliation of the retained original. A null lookup keeps
    /// it uncertain; no replacement nonce, signing or submission is attempted.
    pub async fn observe_base_user_operation(
        &self,
        original: &RetainedUserOperation,
    ) -> Result<Option<UserOperationObservation>> {
        let network = Network::BaseSepolia;
        self.verify_network(network).await?;
        let summary = self
            .rpc(
                network,
                "eth_getUserOperationReceipt",
                json!([original.hash()]),
            )
            .await?;
        if summary.is_null() {
            self.verify_network(network).await?;
            return Ok(None);
        }
        let hash = azums_base::hex(text(&summary["receipt"], "transactionHash")?, 32)?;
        let transaction = self
            .read(network, "eth_getTransactionByHash", json!([hash]))
            .await?;
        let receipt = self
            .read(network, "eth_getTransactionReceipt", json!([hash]))
            .await?;
        let number = text(&receipt, "blockNumber")?;
        quantity(&receipt["blockNumber"])?;
        let block = self
            .read(network, "eth_getBlockByNumber", json!([number, false]))
            .await?;
        let finalized = self
            .read(network, "eth_getBlockByNumber", json!(["finalized", false]))
            .await?;
        let inclusion_code = self
            .read(network, "eth_getCode", json!([ENTRY_POINT, number]))
            .await?;
        let block_after = self
            .read(network, "eth_getBlockByNumber", json!([number, false]))
            .await?;
        let observation = observe(
            original,
            Evidence {
                summary,
                transaction,
                receipt,
                block,
                finalized,
                inclusion_code,
                block_after,
            },
        )?;
        self.verify_network(network).await?;
        Ok(Some(observation))
    }
}
#[cfg(test)]
mod tests;
