//! Source burn inclusion, token debit, and explicit event rent reconciliation.
use super::*;
fn token_amount(value: &Value, index: usize, owner: &str) -> Result<u64> {
    let entries = value
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("one exact CCTP source token balance required")?;
    let entry = &entries[0];
    if entry["accountIndex"].as_u64() != Some(index as u64)
        || entry["owner"] != owner
        || entry["mint"] != crate::balances::SOL_USDC
        || entry["programId"] != azums_solana::TOKEN_PROGRAM
        || entry["uiTokenAmount"]["decimals"] != 6
    {
        return Err("CCTP source token balance identity differs");
    }
    let raw = entry["uiTokenAmount"]["amount"]
        .as_str()
        .ok_or("CCTP source amount missing")?;
    let amount = raw
        .parse::<u64>()
        .map_err(|_| "CCTP source amount overflow")?;
    if raw != amount.to_string() {
        return Err("exact canonical CCTP source units required");
    }
    Ok(amount)
}
impl SolanaCctpBurn {
    fn failed_receipt(
        &self,
        signed: &VerifiedTransaction,
        status: &Value,
        transaction: &Value,
        finalized: u64,
    ) -> Result<FailedExecution> {
        if signed.bytes().len() < 129 || signed.bytes()[0] != 2 {
            return Err("original two-signature CCTP burn required");
        }
        let original = self.verify_signatures(&signed.bytes()[1..65], &signed.bytes()[65..129])?;
        let (_, keys) = self.wire()?;
        solana_failures::failed(&original, &keys, "burn", status, transaction, finalized)
    }
    fn bind_message(&self, raw: &[u8], version: u32) -> Result<MessageBytes> {
        let message = MessageBytes::parse(raw)?;
        let caller = match &self.base_destination_caller {
            Some(v) => base::address_word(v)?,
            None => vec![0; 32],
        };
        if message.source != Network::SolanaDevnet
            || be_u32(raw, 0)? != version
            || raw[184..216] != base::address_word(&self.base_mint_recipient)?
            || raw[248..280] != solana_public(&self.owner)?
            || raw[108..140] != caller
            || uint64_word(&raw[216..248])? != base::exact_units(&self.amount_raw, false)?
            || uint64_word(&raw[280..312])? != base::exact_units(&self.max_protocol_fee_raw, true)?
            || !zero(&raw[12..44])
            || !zero(&raw[144..148])
            || !zero(&raw[312..376])
        {
            return Err("CCTP emitted source bytes differ from original customer burn");
        }
        Ok(message)
    }
    fn burn_receipt(
        &self,
        signed: &VerifiedTransaction,
        status: &Value,
        transaction: &Value,
        event: &Value,
        finalized_slot: u64,
        source_state: &Attesters,
    ) -> Result<SourceBurn> {
        if signed.network() != Network::SolanaDevnet
            || signed.bytes().len() < 129
            || signed.bytes()[0] != 2
        {
            return Err("CCTP source requires two original verified Solana signatures");
        }
        let original = self.verify_signatures(&signed.bytes()[1..65], &signed.bytes()[65..129])?;
        let encoded = transaction["transaction"]
            .as_array()
            .filter(|v| v.len() == 2 && v[1] == "base64")
            .ok_or("original CCTP transaction bytes required")?;
        let bytes = BASE64
            .decode(
                encoded[0]
                    .as_str()
                    .filter(|v| v.len() <= 1644)
                    .ok_or("bounded CCTP signed bytes required")?
                    .as_bytes(),
            )
            .map_err(|_| "CCTP transaction encoding invalid")?;
        if original.bytes() != signed.bytes()
            || bytes != signed.bytes()
            || original.id() != signed.id()
        {
            return Err("CCTP observed transaction differs from original signed burn");
        }
        let slot = transaction["slot"]
            .as_u64()
            .filter(|n| *n > 0 && *n <= finalized_slot)
            .ok_or("CCTP source transaction is not finalized")?;
        let statuses = status["value"]
            .as_array()
            .filter(|v| v.len() == 1)
            .ok_or("one CCTP original signature status required")?;
        if statuses[0]["slot"] != slot
            || statuses[0].get("err") != Some(&Value::Null)
            || statuses[0]["confirmationStatus"] != "finalized"
            || statuses[0].get("confirmations") != Some(&Value::Null)
            || status["context"]["slot"].as_u64().is_none_or(|n| n < slot)
            || transaction["meta"].get("err") != Some(&Value::Null)
            || transaction["version"] != "legacy"
            || source_state.network != Network::SolanaDevnet
        {
            return Err("successful original CCTP source finality required");
        }
        let account_slot = event["context"]["slot"]
            .as_u64()
            .filter(|n| *n >= slot)
            .ok_or("CCTP emitted account observation is stale")?;
        let raw = solana_state::account_bytes(&event["value"], SOL_TRANSMITTER, false, 428)?;
        if raw.len() != 428
            || raw[..8] != sha2::Sha256::digest(b"account:MessageSent")[..8]
            || raw[8..40] != solana_public(&self.owner)?
            || u32::from_le_bytes(
                raw[48..52]
                    .try_into()
                    .map_err(|_| "CCTP event length missing")?,
            ) != 376
        {
            return Err("exact CCTP source MessageSent account required");
        }
        let message = self.bind_message(&raw[52..], source_state.version)?;
        let (_, accounts) = self.wire()?;
        let source_index = accounts
            .iter()
            .position(|v| v == &self.source_token_account)
            .ok_or("CCTP source account missing")?;
        let meta = &transaction["meta"];
        for name in ["readonly", "writable"] {
            if meta
                .get("loadedAddresses")
                .is_some_and(|v| v[name] != json!([]))
            {
                return Err("unexpected loaded CCTP legacy accounts");
            }
        }
        let before = token_amount(&meta["preTokenBalances"], source_index, &self.owner)?;
        let after = token_amount(&meta["postTokenBalances"], source_index, &self.owner)?;
        if before.checked_sub(base::exact_units(&self.amount_raw, false)?) != Some(after) {
            return Err("CCTP source token debit does not match exact burned principal");
        }
        let fee = meta["fee"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or("exact CCTP source fee required")?;
        let pre = meta["preBalances"]
            .as_array()
            .filter(|v| v.len() == accounts.len())
            .ok_or("CCTP native pre balances missing")?;
        let post = meta["postBalances"]
            .as_array()
            .filter(|v| v.len() == accounts.len())
            .ok_or("CCTP native post balances missing")?;
        let rent = post[1]
            .as_u64()
            .filter(|v| *v > 0 && *v <= 1_000_000_000)
            .ok_or("bounded exact CCTP event rent required")?;
        if pre[1] != 0 {
            return Err("CCTP event account existed before this original burn");
        }
        for index in 0..accounts.len() {
            let a = pre[index].as_u64().ok_or("CCTP native balance invalid")?;
            let b = post[index].as_u64().ok_or("CCTP native balance invalid")?;
            if index == 0 {
                if a.checked_sub(fee).and_then(|v| v.checked_sub(rent)) != Some(b) {
                    return Err("CCTP customer fee/rent debit differs");
                }
            } else if index != 1 && a != b {
                return Err("unexpected native value movement in CCTP burn");
            }
        }
        Ok(SourceBurn {
            message,
            transaction_id: signed.id().into(),
            evidence: json!({"network":"solana_devnet","slot":slot,"event_observed_slot":account_slot,"event_account":self.message_event_account,"signed_transaction_sha256":crate::digest(signed.bytes()),"evidence_sha256":crate::digest(&serde_json::to_vec(&json!([status,transaction,event,source_state.evidence])).map_err(|_|"CCTP source evidence encoding failed")?),"execution_fee_lamports_raw":fee.to_string(),"event_rent_lamports_raw":rent.to_string(),"rent_is_not_network_fee":true,"basis":"single_provider_reported_finalized_original_solana_burn"}),
        })
    }
}
impl Alchemy {
    pub async fn observe_solana_cctp_source_original(
        &self,
        plan: &SolanaCctpBurn,
        signed: &VerifiedTransaction,
    ) -> Result<SolanaCallObservation> {
        let read = self.read_cctp_solana_original(signed).await?;
        if read.transaction["meta"]
            .get("err")
            .is_some_and(|v| !v.is_null())
        {
            let proof =
                plan.failed_receipt(signed, &read.status, &read.transaction, read.finalized)?;
            self.stable_cctp_solana_status(signed, &read.status).await?;
            return Ok(SolanaCallObservation::Failed(proof));
        }
        self.observe_solana_cctp_burn(plan, signed)
            .await
            .map(SolanaCallObservation::Burn)
    }
    pub async fn observe_solana_cctp_burn(
        &self,
        plan: &SolanaCctpBurn,
        signed: &VerifiedTransaction,
    ) -> Result<SourceBurn> {
        self.verify_network(Network::SolanaDevnet).await?;
        let source_state = self.solana_cctp_attesters().await?;
        let transaction=self.read(Network::SolanaDevnet,"getTransaction",json!([signed.id(),{"encoding":"base64","commitment":"finalized","maxSupportedTransactionVersion":0}])).await?;
        let status = self
            .read(
                Network::SolanaDevnet,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        let slot = transaction["slot"]
            .as_u64()
            .ok_or("original CCTP source slot unavailable")?;
        let event=self.read(Network::SolanaDevnet,"getAccountInfo",json!([plan.message_event_account,{"encoding":"base64","commitment":"finalized","minContextSlot":slot}])).await?;
        let finalized = self
            .read(
                Network::SolanaDevnet,
                "getSlot",
                json!([{"commitment":"finalized"}]),
            )
            .await?
            .as_u64()
            .ok_or("CCTP source finalized slot unavailable")?;
        let proof = plan.burn_receipt(
            signed,
            &status,
            &transaction,
            &event,
            finalized,
            &source_state,
        )?;
        let again = self
            .read(
                Network::SolanaDevnet,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        let current = epoch()?;
        if again["value"] != status["value"]
            || current < source_state.observed_at
            || current.saturating_sub(source_state.observed_at) > 60
        {
            return Err("CCTP source inclusion changed during observation");
        }
        Ok(proof)
    }
}

#[cfg(test)]
mod tests;
