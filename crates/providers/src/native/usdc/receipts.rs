//! Correlates a previously verified customer transaction with genuine RPC reads.
//! These are single-provider observations, never financial ledger postings.
use super::*;

pub struct UsdcObservation {
    asset: String,
    token_identifier: String,
    network: Network,
    transaction_id: String,
    sender: String,
    recipient: String,
    amount_raw: String,
    position: u64,
    block_hash: Option<String>,
    evidence_sha256: String,
    succeeded: bool,
    fee: Value,
}
impl UsdcObservation {
    pub fn document(&self) -> Value {
        json!({"network":self.network,"transaction_id":self.transaction_id,
            "asset":self.asset,"token_identifier":self.token_identifier,
            "decimals":DECIMALS,"sender":self.sender,"recipient":self.recipient,
            "amount_raw":self.amount_raw,"position":self.position,"block_hash":self.block_hash,
            "execution_outcome":if self.succeeded {"succeeded"} else {"failed"},
            "network_fee":self.fee,
            "evidence_sha256":self.evidence_sha256,"testnet":true,
            "finality":"single_provider_reported_finalized","independent_finality_certified":false,
            "ledger_credit_created":false,"billing_operation_created":false})
    }
}
fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key].as_str().ok_or("receipt field missing")
}
fn same_hex(value: &Value, key: &str, expected: &str, size: usize) -> Result<()> {
    if azums_base::hex(text(value, key)?, size)? != azums_base::hex(expected, size)? {
        return Err("receipt identity differs from original transaction");
    }
    Ok(())
}
fn address_topic(address: &str) -> Result<String> {
    Ok(format!(
        "0x{}{}",
        "00".repeat(12),
        hex(&evm_address(address)?)
    ))
}

impl BaseUsdcTransfer {
    pub(super) fn receipt(
        &self,
        signed: &VerifiedTransaction,
        tx: &Value,
        receipt: &Value,
        block: &Value,
        finalized: &Value,
    ) -> Result<UsdcObservation> {
        if signed.network() != Network::BaseSepolia {
            return Err("wrong signed transaction network");
        }
        same_hex(tx, "hash", signed.id(), 32)?;
        same_hex(receipt, "transactionHash", signed.id(), 32)?;
        same_hex(tx, "from", &self.sender, 20)?;
        same_hex(tx, "to", BASE_USDC, 20)?;
        same_hex(receipt, "from", &self.sender, 20)?;
        same_hex(receipt, "to", BASE_USDC, 20)?;
        let succeeded = match quantity(&receipt["status"])? {
            0 => false,
            1 => true,
            _ => return Err("invalid finalized execution status"),
        };
        if quantity(&tx["type"])? != 0
            || quantity(&tx["chainId"])? != CHAIN
            || quantity(&tx["nonce"])? != self.nonce
            || quantity(&tx["gas"])? != self.gas_limit
            || quantity(&tx["gasPrice"])? != integer(&self.gas_price_wei, 1_000_000_000_000)?
            || quantity(&tx["value"])? != 0
            || unhex(text(tx, "input")?)? != self.calldata()?
            || quantity(&receipt["gasUsed"])? > self.gas_limit
            || quantity(&receipt["gasUsed"])? == 0
            || quantity(&receipt["effectiveGasPrice"])? != quantity(&tx["gasPrice"])?
        {
            return Err("finalized receipt does not match exact USDC call");
        }
        let v = quantity(&tx["v"])?;
        let parity = v
            .checked_sub(CHAIN * 2 + 35)
            .filter(|n| *n <= 1)
            .ok_or("receipt signature chain mismatch")? as u8;
        let verified =
            self.verify_signature(&word(text(tx, "r")?)?, &word(text(tx, "s")?)?, parity)?;
        if verified.bytes() != signed.bytes() || verified.id() != signed.id() {
            return Err("receipt signature differs from original signed bytes");
        }
        let number = quantity(&receipt["blockNumber"])?;
        let block_hash = text(receipt, "blockHash")?;
        azums_base::hex(block_hash, 32)?;
        same_hex(tx, "blockHash", block_hash, 32)?;
        same_hex(block, "hash", block_hash, 32)?;
        if quantity(&tx["blockNumber"])? != number
            || quantity(&block["number"])? != number
            || quantity(&finalized["number"])? < number
        {
            return Err("receipt not included in reported finalized chain");
        }
        azums_base::hex(text(finalized, "hash")?, 32)?;
        if quantity(&finalized["number"])? == number {
            same_hex(finalized, "hash", block_hash, 32)?;
        }
        let index = quantity(&receipt["transactionIndex"])?;
        if quantity(&tx["transactionIndex"])? != index {
            return Err("receipt transaction index mismatch");
        }
        let transactions = block["transactions"]
            .as_array()
            .filter(|v| v.len() <= 100_000)
            .ok_or("bounded block transaction inventory required")?;
        let index = usize::try_from(index).map_err(|_| "transaction index overflow")?;
        if transactions
            .get(index)
            .and_then(Value::as_str)
            .is_none_or(|v| !v.eq_ignore_ascii_case(signed.id()))
            || transactions
                .iter()
                .filter(|v| {
                    v.as_str()
                        .is_some_and(|v| v.eq_ignore_ascii_case(signed.id()))
                })
                .count()
                != 1
        {
            return Err("original transaction missing or duplicated in inclusion block");
        }
        let transfer = format!("0x{}", hex(&keccak(b"Transfer(address,address,uint256)")));
        let topics = [
            transfer,
            address_topic(&self.sender)?,
            address_topic(&self.recipient)?,
        ];
        let data = format!("0x{:064x}", units(&self.amount_raw)?);
        let logs = receipt["logs"]
            .as_array()
            .filter(|v| v.len() <= 100)
            .ok_or("bounded receipt logs required")?;
        let mut positions = std::collections::BTreeSet::new();
        let mut matches = 0;
        if !succeeded && !logs.is_empty() {
            return Err("failed reverted execution cannot retain transfer logs");
        }
        for log in logs {
            same_hex(log, "transactionHash", signed.id(), 32)?;
            same_hex(log, "blockHash", block_hash, 32)?;
            if quantity(&log["blockNumber"])? != number
                || quantity(&log["transactionIndex"])? as usize != index
                || log.get("removed") != Some(&json!(false))
                || !positions.insert(quantity(&log["logIndex"])?)
            {
                return Err("removed, repeated or inconsistent receipt log");
            }
            let contract = azums_base::hex(text(log, "address")?, 20)?;
            if contract != BASE_USDC.to_ascii_lowercase() {
                continue;
            }
            let observed = log["topics"].as_array().ok_or("event topics missing")?;
            if observed
                .first()
                .and_then(Value::as_str)
                .is_none_or(|v| !v.eq_ignore_ascii_case(&topics[0]))
            {
                continue;
            }
            if observed.len() != 3
                || observed
                    .iter()
                    .zip(topics.iter())
                    .any(|(a, b)| a.as_str().is_none_or(|a| !a.eq_ignore_ascii_case(b)))
                || !text(log, "data")?.eq_ignore_ascii_case(&data)
            {
                return Err("USDC event sender recipient or exact amount mismatch");
            }
            matches += 1;
        }
        if succeeded && matches != 1 {
            return Err("exactly one matching native USDC event required");
        }
        Ok(UsdcObservation {
            asset: "USDC".into(),
            token_identifier: BASE_USDC.into(),
            network: Network::BaseSepolia,
            transaction_id: signed.id().into(),
            sender: self.sender.clone(),
            recipient: self.recipient.clone(),
            amount_raw: if succeeded {
                self.amount_raw.clone()
            } else {
                "0".into()
            },
            succeeded,
            // Execution gas alone is not the total OP Stack network fee.
            // Keep unverified L1/operator components explicitly incomplete.
            fee: json!({"unit":"wei","execution_raw":(u128::from(quantity(&receipt["gasUsed"])?) * u128::from(quantity(&receipt["effectiveGasPrice"])?)).to_string(),"total_raw":null,"complete":false}),
            position: number,
            block_hash: Some(block_hash.into()),
            evidence_sha256: crate::digest(
                &serde_json::to_vec(&json!([tx, receipt, block, finalized]))
                    .map_err(|_| "receipt evidence encoding failed")?,
            ),
        })
    }
}

fn token_balance(values: &Value, index: u64, owner: &str, mint: &str) -> Result<u64> {
    let values = values
        .as_array()
        .filter(|v| v.len() == 2)
        .ok_or("two exact token balance records required")?;
    let mut entries = values
        .iter()
        .filter(|v| v["accountIndex"].as_u64() == Some(index));
    let entry = entries.next().ok_or("token account balance missing")?;
    if entries.next().is_some()
        || entry["mint"] != mint
        || entry["owner"] != owner
        || entry["programId"] != azums_solana::TOKEN_PROGRAM
        || entry["uiTokenAmount"]["decimals"].as_u64() != Some(6)
    {
        return Err("token balance identity, mint or precision mismatch");
    }
    let raw = entry["uiTokenAmount"]["amount"]
        .as_str()
        .ok_or("exact token balance required")?;
    let amount = raw.parse::<u64>().map_err(|_| "token balance overflow")?;
    if amount.to_string() != raw {
        return Err("canonical token balance required");
    }
    Ok(amount)
}
impl SolanaUsdcTransfer {
    pub(super) fn receipt(
        &self,
        signed: &VerifiedTransaction,
        status: &Value,
        transaction: &Value,
        finalized_slot: u64,
    ) -> Result<UsdcObservation> {
        if signed.network() != Network::SolanaDevnet {
            return Err("receipt requires original verified customer transaction");
        }
        let bytes = signed.bytes();
        let original = if self.fee_payer.is_some() {
            if bytes.len() < 129 || bytes[0] != 2 {
                return Err("two original Solana signatures required");
            }
            self.verify_sponsored_signatures(&bytes[65..129], &bytes[1..65])?
        } else {
            if bytes.len() < 65 || bytes[0] != 1 {
                return Err("one original Solana signature required");
            }
            self.verify_signature(&bytes[1..65])?
        };
        if original.bytes() != bytes {
            return Err("receipt differs from exact original signatures and message");
        }
        let observed = transaction["transaction"]
            .as_array()
            .filter(|v| v.len() == 2)
            .ok_or("native transaction encoding missing")?;
        if observed[1] != "base64"
            || BASE64
                .decode(
                    observed[0]
                        .as_str()
                        .ok_or("native bytes missing")?
                        .as_bytes(),
                )
                .map_err(|_| "native transaction encoding invalid")?
                != signed.bytes()
            || transaction["version"] != "legacy"
        {
            return Err("observed native transaction differs from original signed bytes");
        }
        let slot = transaction["slot"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("transaction slot missing")?;
        let value = status["value"]
            .as_array()
            .filter(|v| v.len() == 1)
            .and_then(|v| v.first())
            .ok_or("original signature status missing")?;
        if value["slot"].as_u64() != Some(slot)
            || value["confirmationStatus"] != "finalized"
            || value.get("confirmations") != Some(&Value::Null)
            || status["context"]["slot"].as_u64().is_none_or(|v| v < slot)
            || finalized_slot < slot
            || self.source.slot > slot
            || self.destination.slot > slot
        {
            return Err("original signature not reported finalized consistently");
        }
        let meta = &transaction["meta"];
        let error = meta.get("err").ok_or("native execution evidence missing")?;
        if value.get("err") != Some(error)
            || !(error.is_null() || error.is_object() || error.is_string())
        {
            return Err("native execution evidence contradicts original signature status");
        }
        let succeeded = error.is_null();
        for name in ["readonly", "writable"] {
            if meta
                .get("loadedAddresses")
                .is_some_and(|v| v[name] != json!([]))
            {
                return Err("unexpected loaded accounts for legacy transaction");
            }
        }
        let amount = if succeeded {
            units(&self.amount_raw)?
        } else {
            0
        };
        let offset = u64::from(self.fee_payer.is_some());
        let before = token_balance(
            &meta["preTokenBalances"],
            1 + offset,
            &self.source.owner,
            &self.asset.mint(),
        )?;
        let after = token_balance(
            &meta["postTokenBalances"],
            1 + offset,
            &self.source.owner,
            &self.asset.mint(),
        )?;
        let destination_before = token_balance(
            &meta["preTokenBalances"],
            2 + offset,
            &self.destination.owner,
            &self.asset.mint(),
        )?;
        let destination_after = token_balance(
            &meta["postTokenBalances"],
            2 + offset,
            &self.destination.owner,
            &self.asset.mint(),
        )?;
        if before.checked_sub(amount) != Some(after)
            || destination_before.checked_add(amount) != Some(destination_after)
        {
            return Err("native token deltas differ from exact authorized transfer");
        }
        let fee = meta["fee"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("exact native network fee required")?;
        let account_count = 5 + usize::from(self.fee_payer.is_some());
        let pre = meta["preBalances"]
            .as_array()
            .filter(|v| v.len() == account_count)
            .ok_or("native pre balances missing")?;
        let post = meta["postBalances"]
            .as_array()
            .filter(|v| v.len() == account_count)
            .ok_or("native post balances missing")?;
        for index in 0..account_count {
            let a = pre[index].as_u64().ok_or("native raw balance missing")?;
            let b = post[index].as_u64().ok_or("native raw balance missing")?;
            if a.checked_sub(if index == 0 { fee } else { 0 }) != Some(b) {
                return Err("unexpected native value movement");
            }
        }
        let mut fee_document = json!({"unit":"lamports","execution_raw":fee.to_string(),"total_raw":fee.to_string(),"complete":true});
        if let Some(payer) = &self.fee_payer {
            fee_document["fee_payer"] = json!(payer);
            fee_document["sponsored"] = json!(true);
        }
        Ok(UsdcObservation {
            asset: self.asset.symbol().into(),
            token_identifier: self.asset.mint(),
            network: Network::SolanaDevnet,
            transaction_id: signed.id().into(),
            sender: self.source.owner.clone(),
            recipient: self.destination.owner.clone(),
            amount_raw: if succeeded {
                self.amount_raw.clone()
            } else {
                "0".into()
            },
            succeeded,
            fee: fee_document,
            position: slot,
            block_hash: None,
            evidence_sha256: crate::digest(
                &serde_json::to_vec(&json!([status, transaction, finalized_slot]))
                    .map_err(|_| "receipt evidence encoding failed")?,
            ),
        })
    }
}

impl Alchemy {
    pub async fn observe_base_usdc(
        &self,
        plan: &BaseUsdcTransfer,
        signed: &VerifiedTransaction,
    ) -> Result<UsdcObservation> {
        let network = Network::BaseSepolia;
        if signed.network() != network {
            return Err("wrong signed transaction network");
        }
        self.verify_network(network).await?;
        let tx = self
            .read(network, "eth_getTransactionByHash", json!([signed.id()]))
            .await?;
        let receipt = self
            .read(network, "eth_getTransactionReceipt", json!([signed.id()]))
            .await?;
        let block_number = text(&receipt, "blockNumber")?;
        quantity(&receipt["blockNumber"])?;
        let block = self
            .read(
                network,
                "eth_getBlockByNumber",
                json!([block_number, false]),
            )
            .await?;
        let finalized = self
            .read(network, "eth_getBlockByNumber", json!(["finalized", false]))
            .await?;
        let result = plan.receipt(signed, &tx, &receipt, &block, &finalized)?;
        let after = self
            .read(
                network,
                "eth_getBlockByNumber",
                json!([block_number, false]),
            )
            .await?;
        same_hex(&after, "hash", text(&block, "hash")?, 32)?;
        Ok(result)
    }
    pub async fn observe_solana_usdc(
        &self,
        plan: &SolanaUsdcTransfer,
        signed: &VerifiedTransaction,
    ) -> Result<UsdcObservation> {
        if signed.is_local_only() && !self.is_local_lab() {
            return Err("local proof cannot be observed through a real provider");
        }
        let network = Network::SolanaDevnet;
        if signed.network() != network {
            return Err("wrong signed transaction network");
        }
        self.verify_network(network).await?;
        let transaction = self.read(network,"getTransaction",json!([signed.id(),{"encoding":"base64","commitment":"finalized","maxSupportedTransactionVersion":0}])).await?;
        let status = self
            .read(
                network,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        let slot = self
            .read(network, "getSlot", json!([{"commitment":"finalized"}]))
            .await?
            .as_u64()
            .ok_or("finalized slot missing")?;
        let result = plan.receipt(signed, &status, &transaction, slot)?;
        let after = self
            .read(
                network,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        if after["value"] != status["value"] {
            return Err("signature observation changed during reconciliation");
        }
        Ok(result)
    }
}
