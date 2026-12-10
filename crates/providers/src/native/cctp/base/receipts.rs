//! Original signed-call inclusion and emitted burn, never a destination credit.
use super::*;

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key].as_str().ok_or("CCTP receipt field missing")
}
fn hex_equal(value: &str, expected: &str, size: usize) -> Result<()> {
    if azums_base::hex(value, size)? != azums_base::hex(expected, size)? {
        return Err("CCTP receipt identity differs");
    }
    Ok(())
}
fn scalar(value: &str) -> Result<String> {
    let raw = value
        .strip_prefix("0x")
        .filter(|v| !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("bounded CCTP signature scalar required")?;
    Ok(format!("{raw:0>64}"))
}
fn event_bytes(data: &str) -> Result<Vec<u8>> {
    let data = unhex(data)?;
    if data.len() != 448
        || uint64_word(&data[..32])? != 32
        || uint64_word(&data[32..64])? != 376
        || !zero(&data[440..])
    {
        return Err("one exact hook-free MessageSent ABI event required");
    }
    Ok(data[64..440].to_vec())
}
fn transfer(log: &Value) -> Result<(Vec<u8>, Vec<u8>, u64)> {
    let topics = log["topics"]
        .as_array()
        .filter(|v| v.len() == 3)
        .ok_or("exact USDC burn event topics required")?;
    let from = unhex(topics[1].as_str().ok_or("burn sender topic missing")?)?;
    let to = unhex(topics[2].as_str().ok_or("burn recipient topic missing")?)?;
    if from.len() != 32 || to.len() != 32 || !zero(&from[..12]) || !zero(&to[..12]) {
        return Err("canonical burn event addresses required");
    }
    Ok((
        from[12..].to_vec(),
        to[12..].to_vec(),
        uint64_word(&unhex(string(log, "data")?)?)?,
    ))
}
impl BaseCctpCall {
    fn approval_receipt(
        &self,
        signed: &VerifiedTransaction,
        tx: &Value,
        receipt: &Value,
        block: &Value,
        finalized: &Value,
    ) -> Result<ApprovalObservation> {
        let Purpose::Approval { amount } = &self.purpose else {
            return Err("an original allowance call is required");
        };
        let logs = self.included(signed, tx, receipt, block, finalized)?;
        if quantity(&receipt["status"])? != 1 {
            return Err("successful original approval required");
        }
        let expected = [
            format!("0x{}", hex(&keccak(b"Approval(address,address,uint256)"))),
            format!("0x{}", hex(&address_word(&self.sender)?)),
            format!("0x{}", hex(&address_word(BASE_MESSENGER)?)),
        ];
        if logs.len() != 1
            || !string(&logs[0], "address")?.eq_ignore_ascii_case(crate::balances::BASE_USDC)
            || logs[0]["topics"].as_array().is_none_or(|v| {
                v.len() != 3
                    || v.iter()
                        .zip(expected.iter())
                        .any(|(a, b)| a.as_str().is_none_or(|v| !v.eq_ignore_ascii_case(b)))
            })
            || unhex(string(&logs[0], "data")?)? != uint_word(*amount)
        {
            return Err("exact finite USDC allowance event required");
        }
        Ok(ApprovalObservation {
            document: json!({"network":"base_sepolia","transaction_id":signed.id(),"owner":self.sender,"spender":BASE_MESSENGER,"token_identifier":crate::balances::BASE_USDC,"approved_amount_raw":amount.to_string(),"decimals":6,"approval_verified":true,"successful_financial_operations":0,"source_burn_verified":false,"destination_mint_verified":false,"block_number":receipt["blockNumber"],"block_hash":receipt["blockHash"],"execution_fee_wei_raw":(u128::from(quantity(&receipt["gasUsed"])?) * u128::from(quantity(&receipt["effectiveGasPrice"])?)).to_string(),"total_network_fee_complete":false,"evidence_sha256":crate::digest(&serde_json::to_vec(&json!([tx,receipt,block,finalized])).map_err(|_|"CCTP approval evidence encoding failed")?),"independent_finality_certified":false}),
        })
    }
    fn failed_receipt(
        &self,
        signed: &VerifiedTransaction,
        tx: &Value,
        receipt: &Value,
        block: &Value,
        finalized: &Value,
    ) -> Result<FailedExecution> {
        self.included(signed, tx, receipt, block, finalized)?;
        if quantity(&receipt["status"])? != 0 {
            return Err("a finalized failed original is required");
        }
        Ok(FailedExecution {
            document: json!({"network":"base_sepolia","transaction_id":signed.id(),"purpose":match self.purpose{Purpose::Approval{..}=>"approval",Purpose::Burn(_)=>"burn",Purpose::Mint{..}=>"mint"},"execution_outcome":"failed","asset":"USDC","decimals":6,"amount_raw":"0","successful_financial_operations":0,"position":receipt["blockNumber"],"block_hash":receipt["blockHash"],"execution_fee_wei_raw":(u128::from(quantity(&receipt["gasUsed"])?) * u128::from(quantity(&receipt["effectiveGasPrice"])?)).to_string(),"total_network_fee_complete":false,"original_nonce_consumed":true,"replacement_authorized":false,"evidence_sha256":crate::digest(&serde_json::to_vec(&json!([tx,receipt,block,finalized])).map_err(|_|"CCTP failed evidence encoding failed")?),"independent_finality_certified":false}),
        })
    }
    fn mint_receipt(
        &self,
        signed: &VerifiedTransaction,
        tx: &Value,
        receipt: &Value,
        block: &Value,
        finalized: &Value,
        used_nonce: &Value,
    ) -> Result<DestinationMint> {
        let Purpose::Mint { message, .. } = &self.purpose else {
            return Err("only the original receiveMessage call can prove a destination mint");
        };
        if word32(used_nonce)? != 1 {
            return Err("original CCTP destination nonce was not consumed");
        }
        let logs = self.included(signed, tx, receipt, block, finalized)?;
        if quantity(&receipt["status"])? != 1 {
            return Err("successful original CCTP mint required");
        }
        let net = exact_units(&message.net_amount_raw()?, false)?;
        let fee = uint64_word(&message.raw[312..344])?;
        let recipient = &message.raw[196..216];
        let received_topic = format!(
            "0x{}",
            hex(&keccak(
                b"MessageReceived(address,uint32,bytes32,bytes32,uint32,bytes)"
            ))
        );
        let withdrawn_topic = format!(
            "0x{}",
            hex(&keccak(b"MintAndWithdraw(address,uint256,address,uint256)"))
        );
        let transfer_topic = format!("0x{}", hex(&keccak(b"Transfer(address,address,uint256)")));
        let mut received = None;
        let mut withdrawn = None;
        let mut mints = Vec::new();
        for log in logs {
            let topics = log["topics"]
                .as_array()
                .filter(|v| !v.is_empty() && v.len() <= 4)
                .ok_or("bounded CCTP mint topics required")?;
            let first = topics[0]
                .as_str()
                .ok_or("CCTP mint event signature missing")?;
            let contract = string(log, "address")?;
            if contract.eq_ignore_ascii_case(BASE_TRANSMITTER)
                && first.eq_ignore_ascii_case(&received_topic)
            {
                let expected = [
                    received_topic.clone(),
                    format!("0x{}", hex(&address_word(&self.sender)?)),
                    format!("0x{}", hex(&message.raw[12..44])),
                    format!(
                        "0x{}",
                        hex(&uint_word(u64::from(be_u32(&message.raw, 144)?)))
                    ),
                ];
                let data = [
                    uint_word(u64::from(domain(message.source))),
                    message.raw[44..76].to_vec(),
                    uint_word(96),
                    dynamic_bytes(&message.raw[148..]),
                ]
                .concat();
                if topics.len() != expected.len()
                    || topics
                        .iter()
                        .zip(expected.iter())
                        .any(|(a, b)| a.as_str().is_none_or(|v| !v.eq_ignore_ascii_case(b)))
                    || unhex(string(log, "data")?)? != data
                    || received.replace(quantity(&log["logIndex"])?).is_some()
                {
                    return Err(
                        "destination MessageReceived differs from original CCTP nonce and body",
                    );
                }
            }
            if contract.eq_ignore_ascii_case(BASE_MESSENGER)
                && first.eq_ignore_ascii_case(&withdrawn_topic)
            {
                let expected = [
                    withdrawn_topic.clone(),
                    format!("0x{}", hex(&message.raw[184..216])),
                    format!("0x{}", hex(&address_word(crate::balances::BASE_USDC)?)),
                ];
                if topics.len() != expected.len()
                    || topics
                        .iter()
                        .zip(expected.iter())
                        .any(|(a, b)| a.as_str().is_none_or(|v| !v.eq_ignore_ascii_case(b)))
                    || unhex(string(log, "data")?)? != [uint_word(net), uint_word(fee)].concat()
                    || withdrawn.replace(quantity(&log["logIndex"])?).is_some()
                {
                    return Err(
                        "destination withdrawal recipient, token, net amount or fee differs",
                    );
                }
            }
            if contract.eq_ignore_ascii_case(crate::balances::BASE_USDC)
                && first.eq_ignore_ascii_case(&transfer_topic)
            {
                mints.push((transfer(log)?, quantity(&log["logIndex"])?));
            }
        }
        let withdrawn = withdrawn.ok_or("one exact CCTP withdrawal event required")?;
        let received = received.ok_or("one exact CCTP received event required")?;
        if withdrawn >= received || mints.len() != if fee == 0 { 1 } else { 2 } {
            return Err("exact destination CCTP mint effects and event ordering required");
        }
        mints.sort_by_key(|v| v.1);
        let ((from, to, amount), index) = &mints[0];
        if !zero(from) || to.as_slice() != recipient || *amount != net || *index >= withdrawn {
            return Err("CCTP destination recipient did not receive the exact net USDC mint");
        }
        if fee > 0 {
            let ((from, to, amount), index) = &mints[1];
            if !zero(from) || zero(to) || *amount != fee || *index >= withdrawn {
                return Err("CCTP protocol fee mint differs from the attested fee");
            }
        }
        Ok(DestinationMint {
            message: message.clone(),
            transaction_id: signed.id().into(),
            evidence: json!({"network":"base_sepolia","block_number":receipt["blockNumber"],"block_hash":receipt["blockHash"],"nonce_consumed":true,"signed_transaction_sha256":crate::digest(signed.bytes()),"receipt_and_nonce_sha256":crate::digest(&serde_json::to_vec(&json!([tx,receipt,block,finalized,used_nonce])).map_err(|_|"CCTP mint evidence encoding failed")?),"execution_fee_wei_raw":(u128::from(quantity(&receipt["gasUsed"])?) * u128::from(quantity(&receipt["effectiveGasPrice"])?)).to_string(),"total_network_fee_complete":false,"basis":"single_provider_reported_finalized_exact_original_mint_and_nonce"}),
        })
    }
    fn included<'a>(
        &self,
        signed: &VerifiedTransaction,
        tx: &Value,
        receipt: &'a Value,
        block: &Value,
        finalized: &Value,
    ) -> Result<&'a Vec<Value>> {
        if signed.network() != Network::BaseSepolia {
            return Err("CCTP signed call belongs to another network");
        }
        for value in [tx, receipt] {
            hex_equal(
                string(value, "transactionHash").or_else(|_| string(value, "hash"))?,
                signed.id(),
                32,
            )?;
        }
        for (key, expected) in [("from", self.sender.as_str()), ("to", self.target())] {
            hex_equal(string(tx, key)?, expected, 20)?;
        }
        if quantity(&tx["nonce"])? != self.fees.nonce
            || quantity(&tx["gas"])? != self.fees.gas_limit
            || quantity(&tx["gasPrice"])? != integer(&self.fees.gas_price_wei, 1_000_000_000_000)?
            || quantity(&tx["value"])? != 0
            || quantity(&tx["chainId"])? != CHAIN
            || quantity(&tx["type"])? != 0
            || unhex(string(tx, "input")?)? != self.calldata()?
        {
            return Err("CCTP mined transaction differs from original customer call");
        }
        let v = quantity(&tx["v"])?;
        let recovery = v
            .checked_sub(CHAIN * 2 + 35)
            .filter(|v| *v <= 1)
            .ok_or("CCTP transaction signature chain differs")? as u8;
        let verified = self.verify_signature(
            &scalar(string(tx, "r")?)?,
            &scalar(string(tx, "s")?)?,
            recovery,
        )?;
        if verified.bytes() != signed.bytes() || verified.id() != signed.id() {
            return Err("CCTP receipt signature differs from original bytes");
        }
        let number = quantity(&receipt["blockNumber"])?;
        let hash = string(receipt, "blockHash")?;
        if number == 0
            || quantity(&tx["blockNumber"])? != number
            || quantity(&block["number"])? != number
            || quantity(&finalized["number"])? < number
            || quantity(&receipt["status"])? > 1
            || quantity(&receipt["gasUsed"])? == 0
            || quantity(&receipt["gasUsed"])? > self.fees.gas_limit
            || quantity(&receipt["effectiveGasPrice"])?
                != integer(&self.fees.gas_price_wei, 1_000_000_000_000)?
        {
            return Err("CCTP exact original finalized inclusion required");
        }
        for value in [tx, block] {
            hex_equal(
                string(value, "blockHash").or_else(|_| string(value, "hash"))?,
                hash,
                32,
            )?;
        }
        azums_base::hex(string(finalized, "hash")?, 32)?;
        if quantity(&finalized["number"])? == number {
            hex_equal(string(finalized, "hash")?, hash, 32)?;
        }
        let index = quantity(&receipt["transactionIndex"])?;
        if quantity(&tx["transactionIndex"])? != index {
            return Err("CCTP inclusion index differs");
        }
        let transactions = block["transactions"]
            .as_array()
            .filter(|v| v.len() <= 100_000)
            .ok_or("bounded CCTP inclusion inventory required")?;
        if transactions
            .get(index as usize)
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
            return Err("original CCTP transaction missing or duplicated in inclusion block");
        }
        let logs = receipt["logs"]
            .as_array()
            .filter(|v| v.len() <= 100)
            .ok_or("bounded CCTP receipt logs required")?;
        if quantity(&receipt["status"])? == 0 && !logs.is_empty() {
            return Err("reverted CCTP execution cannot retain token or protocol events");
        }
        let mut positions = BTreeSet::new();
        for log in logs {
            hex_equal(string(log, "transactionHash")?, signed.id(), 32)?;
            hex_equal(string(log, "blockHash")?, hash, 32)?;
            if quantity(&log["blockNumber"])? != number
                || quantity(&log["transactionIndex"])? != index
                || log["removed"] != false
                || !positions.insert(quantity(&log["logIndex"])?)
            {
                return Err("removed, repeated or inconsistent CCTP receipt event");
            }
            azums_base::hex(string(log, "address")?, 20)?;
        }
        Ok(logs)
    }
    fn burn_receipt(
        &self,
        signed: &VerifiedTransaction,
        tx: &Value,
        receipt: &Value,
        block: &Value,
        finalized: &Value,
    ) -> Result<SourceBurn> {
        let Purpose::Burn(burn) = &self.purpose else {
            return Err("a CCTP approval or mint is not a source burn");
        };
        let logs = self.included(signed, tx, receipt, block, finalized)?;
        if quantity(&receipt["status"])? != 1 {
            return Err("successful original CCTP burn required");
        }
        let message_topic = format!("0x{}", hex(&keccak(b"MessageSent(bytes)")));
        let transfer_topic = format!("0x{}", hex(&keccak(b"Transfer(address,address,uint256)")));
        let mut messages = Vec::new();
        let mut transfers = Vec::new();
        for log in logs {
            let topics = log["topics"]
                .as_array()
                .filter(|v| v.len() <= 4)
                .ok_or("bounded CCTP event topics required")?;
            let first = topics
                .first()
                .and_then(Value::as_str)
                .ok_or("CCTP event signature required")?;
            let contract = string(log, "address")?;
            if contract.eq_ignore_ascii_case(BASE_TRANSMITTER)
                && first.eq_ignore_ascii_case(&message_topic)
            {
                if topics.len() != 1 {
                    return Err("exact MessageSent signature required");
                }
                messages.push((
                    burn.bind_message(&event_bytes(string(log, "data")?)?)?,
                    quantity(&log["logIndex"])?,
                ));
            }
            if contract.eq_ignore_ascii_case(crate::balances::BASE_USDC)
                && first.eq_ignore_ascii_case(&transfer_topic)
            {
                transfers.push((transfer(log)?, quantity(&log["logIndex"])?));
            }
        }
        if messages.len() != 1 || transfers.len() != 2 {
            return Err("one source message and exact deposit/burn token effects required");
        }
        let amount = exact_units(&burn.amount_raw, false)?;
        let sender = evm_address(&burn.sender)?;
        let ((from, minter, deposit), deposit_index) = &transfers[0];
        let ((burner, to, burned), burn_index) = &transfers[1];
        if *from != sender
            || zero(minter)
            || *minter == sender
            || minter != burner
            || !zero(to)
            || *deposit != amount
            || *burned != amount
            || deposit_index >= burn_index
            || *burn_index >= messages[0].1
        {
            return Err("CCTP source burn effects do not match original exact principal");
        }
        let (message, _) = messages.remove(0);
        Ok(SourceBurn {
            message,
            transaction_id: signed.id().into(),
            evidence: json!({"network":"base_sepolia","block_number":receipt["blockNumber"],"block_hash":receipt["blockHash"],"signed_transaction_sha256":crate::digest(signed.bytes()),"receipt_sha256":crate::digest(&serde_json::to_vec(&json!([tx,receipt,block,finalized])).map_err(|_|"CCTP source evidence encoding failed")?),"execution_fee_wei_raw":(u128::from(quantity(&receipt["gasUsed"])?) * u128::from(quantity(&receipt["effectiveGasPrice"])?)).to_string(),"total_network_fee_complete":false,"basis":"single_provider_reported_finalized_exact_original_burn"}),
        })
    }
}
impl Alchemy {
    pub async fn observe_base_cctp_original(
        &self,
        plan: &BaseCctpCall,
        signed: &VerifiedTransaction,
    ) -> Result<BaseCallObservation> {
        self.verify_network(Network::BaseSepolia).await?;
        let tx = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionByHash",
                json!([signed.id()]),
            )
            .await?;
        let receipt = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionReceipt",
                json!([signed.id()]),
            )
            .await?;
        let number = string(&receipt, "blockNumber")?;
        quantity(&receipt["blockNumber"])?;
        let block = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        let finalized = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!(["finalized", false]),
            )
            .await?;
        let observation = if quantity(&receipt["status"])? == 0 {
            BaseCallObservation::Failed(
                plan.failed_receipt(signed, &tx, &receipt, &block, &finalized)?,
            )
        } else {
            match &plan.purpose {
                Purpose::Approval { .. } => BaseCallObservation::Approval(
                    plan.approval_receipt(signed, &tx, &receipt, &block, &finalized)?,
                ),
                Purpose::Burn(_) => {
                    let source = plan.burn_receipt(signed, &tx, &receipt, &block, &finalized)?;
                    let header=self.read(Network::BaseSepolia,"eth_call",json!([{"to":BASE_TRANSMITTER,"data":call_data("version()",None)},number])).await?;
                    let body=self.read(Network::BaseSepolia,"eth_call",json!([{"to":BASE_MESSENGER,"data":call_data("messageBodyVersion()",None)},number])).await?;
                    if be_u32(source.message.bytes(), 0)? != word32(&header)?
                        || be_u32(source.message.bytes(), 148)? != word32(&body)?
                    {
                        return Err(
                            "CCTP source message versions differ from the inclusion-block state",
                        );
                    }
                    BaseCallObservation::Burn(source)
                }
                Purpose::Mint { message, .. } => {
                    let nonce_call = [
                        keccak(b"usedNonces(bytes32)")[..4].to_vec(),
                        message.raw[12..44].to_vec(),
                    ]
                    .concat();
                    let used=self.read(Network::BaseSepolia,"eth_call",json!([{"to":BASE_TRANSMITTER,"data":format!("0x{}",hex(&nonce_call))},number])).await?;
                    BaseCallObservation::Mint(
                        plan.mint_receipt(signed, &tx, &receipt, &block, &finalized, &used)?,
                    )
                }
            }
        };
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        hex_equal(string(&after, "hash")?, string(&block, "hash")?, 32)?;
        Ok(observation)
    }
    pub async fn observe_base_cctp_mint(
        &self,
        plan: &BaseCctpCall,
        signed: &VerifiedTransaction,
    ) -> Result<DestinationMint> {
        let Purpose::Mint { message, .. } = &plan.purpose else {
            return Err("CCTP destination observation requires an original mint plan");
        };
        self.verify_network(Network::BaseSepolia).await?;
        let tx = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionByHash",
                json!([signed.id()]),
            )
            .await?;
        let receipt = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionReceipt",
                json!([signed.id()]),
            )
            .await?;
        let number = string(&receipt, "blockNumber")?;
        quantity(&receipt["blockNumber"])?;
        let block = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        let finalized = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!(["finalized", false]),
            )
            .await?;
        let nonce_call = [
            keccak(b"usedNonces(bytes32)")[..4].to_vec(),
            message.raw[12..44].to_vec(),
        ]
        .concat();
        let used = self
            .read(
                Network::BaseSepolia,
                "eth_call",
                json!([{"to":BASE_TRANSMITTER,"data":format!("0x{}",hex(&nonce_call))},number]),
            )
            .await?;
        let proof = plan.mint_receipt(signed, &tx, &receipt, &block, &finalized, &used)?;
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        hex_equal(string(&after, "hash")?, string(&block, "hash")?, 32)?;
        Ok(proof)
    }
    /// Reconciles only the original signed source hash, never retries a burn or
    /// substitutes a newer transaction. Financial state acceptance is separate.
    pub async fn observe_base_cctp_burn(
        &self,
        plan: &BaseCctpCall,
        signed: &VerifiedTransaction,
    ) -> Result<SourceBurn> {
        self.verify_network(Network::BaseSepolia).await?;
        let tx = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionByHash",
                json!([signed.id()]),
            )
            .await?;
        let receipt = self
            .read(
                Network::BaseSepolia,
                "eth_getTransactionReceipt",
                json!([signed.id()]),
            )
            .await?;
        let block_number = string(&receipt, "blockNumber")?;
        quantity(&receipt["blockNumber"])?;
        let block = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([block_number, false]),
            )
            .await?;
        let finalized = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!(["finalized", false]),
            )
            .await?;
        let proof = plan.burn_receipt(signed, &tx, &receipt, &block, &finalized)?;
        let header = self
            .read(
                Network::BaseSepolia,
                "eth_call",
                json!([{"to":BASE_TRANSMITTER,"data":call_data("version()",None)},block_number]),
            )
            .await?;
        let body = self.read(Network::BaseSepolia,"eth_call",json!([{"to":BASE_MESSENGER,"data":call_data("messageBodyVersion()",None)},block_number])).await?;
        if be_u32(proof.message.bytes(), 0)? != word32(&header)?
            || be_u32(proof.message.bytes(), 148)? != word32(&body)?
        {
            return Err("CCTP emitted versions differ from original source contract state");
        }
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([block_number, false]),
            )
            .await?;
        hex_equal(string(&after, "hash")?, string(&block, "hash")?, 32)?;
        Ok(proof)
    }
}

#[cfg(test)]
mod tests;
