//! Exact original receiveMessage success, used nonce and Circle custody effects.
use super::*;
#[cfg(test)]
mod tests;
fn token_balance(value: &Value, index: usize, token: &Token) -> Result<u64> {
    let rows = value
        .as_array()
        .filter(|v| v.len() == 3)
        .ok_or("all CCTP destination token balances required")?;
    let entries: Vec<_> = rows
        .iter()
        .filter(|v| v["accountIndex"].as_u64() == Some(index as u64))
        .collect();
    if entries.len() != 1 {
        return Err("CCTP destination token balance missing or duplicated");
    }
    let row = entries[0];
    if row["owner"] != token.owner
        || row["mint"] != crate::balances::SOL_USDC
        || row["programId"] != azums_solana::TOKEN_PROGRAM
        || row["uiTokenAmount"]["decimals"] != 6
    {
        return Err("CCTP destination token balance owner, mint or decimals differ");
    }
    let raw = row["uiTokenAmount"]["amount"]
        .as_str()
        .ok_or("exact CCTP destination units missing")?;
    let amount = raw
        .parse::<u64>()
        .map_err(|_| "CCTP destination amount overflow")?;
    if raw != amount.to_string() {
        return Err("canonical CCTP destination units required");
    }
    Ok(amount)
}
impl SolanaCctpMint {
    pub(super) fn failed_receipt(
        &self,
        signed: &VerifiedTransaction,
        status: &Value,
        transaction: &Value,
        finalized: u64,
    ) -> Result<FailedExecution> {
        if signed.bytes().len() < 65 || signed.bytes()[0] != 1 {
            return Err("original one-signature CCTP mint required");
        }
        let original = self.verify_signature(&signed.bytes()[1..65])?;
        let (_, keys) = self.wire()?;
        solana_failures::failed(&original, &keys, "mint", status, transaction, finalized)
    }
    fn receipt(
        &self,
        signed: &VerifiedTransaction,
        status: &Value,
        transaction: &Value,
        nonce: &Value,
        finalized_slot: u64,
    ) -> Result<DestinationMint> {
        if signed.network() != Network::SolanaDevnet
            || signed.bytes().len() < 65
            || signed.bytes()[0] != 1
        {
            return Err("one original signed CCTP receive transaction required");
        }
        let original = self.verify_signature(&signed.bytes()[1..65])?;
        let raw = transaction["transaction"]
            .as_array()
            .filter(|v| v.len() == 2 && v[1] == "base64")
            .ok_or("original CCTP destination bytes required")?;
        let bytes = BASE64
            .decode(
                raw[0]
                    .as_str()
                    .filter(|v| v.len() <= 1644)
                    .ok_or("bounded CCTP destination wire required")?
                    .as_bytes(),
            )
            .map_err(|_| "CCTP destination wire invalid")?;
        if original.bytes() != signed.bytes()
            || bytes != signed.bytes()
            || original.id() != signed.id()
        {
            return Err("CCTP destination bytes differ from original customer mint");
        }
        let slot = transaction["slot"]
            .as_u64()
            .filter(|v| *v >= self.observed_slot && *v > 0 && *v <= finalized_slot)
            .ok_or("CCTP destination is not finalized after its original preparation")?;
        let statuses = status["value"]
            .as_array()
            .filter(|v| v.len() == 1)
            .ok_or("one original CCTP destination status required")?;
        if statuses[0]["slot"] != slot
            || statuses[0].get("err") != Some(&Value::Null)
            || statuses[0]["confirmationStatus"] != "finalized"
            || statuses[0].get("confirmations") != Some(&Value::Null)
            || status["context"]["slot"].as_u64().is_none_or(|v| v < slot)
            || transaction["meta"].get("err") != Some(&Value::Null)
            || transaction["version"] != "legacy"
        {
            return Err("successful original finalized CCTP destination required");
        }
        let nonce_slot = nonce["context"]["slot"]
            .as_u64()
            .filter(|v| *v >= slot)
            .ok_or("CCTP consumed nonce observation is stale")?;
        let used = solana_state::account_bytes(&nonce["value"], SOL_TRANSMITTER, false, 9)?;
        if used.len() != 9 || used[..8] != discriminator("account:UsedNonce") || used[8] != 1 {
            return Err("exact CCTP consumed nonce account required");
        }
        let (_, keys) = self.wire()?;
        let index = |address: &str| {
            keys.iter()
                .position(|v| v == address)
                .ok_or("CCTP destination account inventory missing")
        };
        let meta = &transaction["meta"];
        for name in ["readonly", "writable"] {
            if meta
                .get("loadedAddresses")
                .is_some_and(|v| v[name] != json!([]))
            {
                return Err("unexpected loaded accounts in legacy CCTP destination");
            }
        }
        let principal = base::exact_units(&self.message.amount_raw()?, false)?;
        let fee = uint64_word(&self.message.raw[312..344])?;
        let net = principal
            .checked_sub(fee)
            .ok_or("CCTP destination net underflow")?;
        for (token, direction, amount) in [
            (&self.recipient, true, net),
            (&self.fee, true, fee),
            (&self.custody, false, principal),
        ] {
            let i = index(&token.address)?;
            let before = token_balance(&meta["preTokenBalances"], i, token)?;
            let after = token_balance(&meta["postTokenBalances"], i, token)?;
            let expected = if direction {
                before.checked_add(amount)
            } else {
                before.checked_sub(amount)
            };
            if expected != Some(after) {
                return Err("CCTP destination custody, recipient or fee delta differs");
            }
        }
        let network_fee = meta["fee"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or("exact CCTP destination network fee required")?;
        let pre = meta["preBalances"]
            .as_array()
            .filter(|v| v.len() == keys.len())
            .ok_or("CCTP destination native pre balances missing")?;
        let post = meta["postBalances"]
            .as_array()
            .filter(|v| v.len() == keys.len())
            .ok_or("CCTP destination native post balances missing")?;
        let nonce_index = index(&self.addresses.used_nonce)?;
        let rent = post[nonce_index]
            .as_u64()
            .filter(|v| *v > 0 && *v <= 1_000_000_000)
            .ok_or("bounded CCTP nonce rent required")?;
        if pre[nonce_index] != 0 {
            return Err("CCTP nonce existed before original destination transaction");
        }
        for i in 0..keys.len() {
            let a = pre[i].as_u64().ok_or("CCTP native balance invalid")?;
            let b = post[i].as_u64().ok_or("CCTP native balance invalid")?;
            if i == 0 {
                if a.checked_sub(network_fee).and_then(|v| v.checked_sub(rent)) != Some(b) {
                    return Err("CCTP customer network/nonce rent debit differs");
                }
            } else if i != nonce_index && a != b {
                return Err("unexpected CCTP native destination movement");
            }
        }
        Ok(DestinationMint {
            message: self.message.clone(),
            transaction_id: signed.id().into(),
            evidence: json!({"network":"solana_devnet","slot":slot,"nonce_observed_slot":nonce_slot,"nonce_account":self.addresses.used_nonce,"nonce_consumed":true,"destination_effect":"circle_custody_transfer","signed_transaction_sha256":crate::digest(signed.bytes()),"receipt_sha256":crate::digest(&serde_json::to_vec(&json!([status,transaction,nonce])).map_err(|_|"CCTP destination evidence encoding failed")?),"network_fee_lamports_raw":network_fee.to_string(),"nonce_rent_lamports_raw":rent.to_string(),"rent_is_not_network_fee":true,"basis":"single_provider_reported_finalized_exact_original_receive_and_token_deltas"}),
        })
    }
}
impl Alchemy {
    pub async fn observe_solana_cctp_destination_original(
        &self,
        plan: &SolanaCctpMint,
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
        self.observe_solana_cctp_mint(plan, signed)
            .await
            .map(SolanaCallObservation::Mint)
    }
    pub async fn observe_solana_cctp_mint(
        &self,
        plan: &SolanaCctpMint,
        signed: &VerifiedTransaction,
    ) -> Result<DestinationMint> {
        self.verify_network(Network::SolanaDevnet).await?;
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
            .ok_or("CCTP destination slot unavailable")?;
        let nonce=self.read(Network::SolanaDevnet,"getAccountInfo",json!([plan.addresses.used_nonce,{"encoding":"base64","commitment":"finalized","minContextSlot":slot}])).await?;
        let finalized = self
            .read(
                Network::SolanaDevnet,
                "getSlot",
                json!([{"commitment":"finalized"}]),
            )
            .await?
            .as_u64()
            .ok_or("CCTP destination finalized slot unavailable")?;
        let proof = plan.receipt(signed, &status, &transaction, &nonce, finalized)?;
        let after = self
            .read(
                Network::SolanaDevnet,
                "getSignatureStatuses",
                json!([[signed.id()],{"searchTransactionHistory":true}]),
            )
            .await?;
        if after["value"] != status["value"] {
            return Err("CCTP destination inclusion changed during observation");
        }
        Ok(proof)
    }
}
