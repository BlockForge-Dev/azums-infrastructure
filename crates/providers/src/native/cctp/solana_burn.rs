//! Native, hook-free Solana Devnet CCTP V2 burn message. Two exact signatures:
//! customer fee/rent payer and a new event account, never a second asset owner.
use super::*;
use sha2::Digest;
use solana_pubkey::Pubkey;
mod receipts;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolanaCctpBurn {
    pub owner: String,
    pub source_token_account: String,
    pub message_event_account: String,
    pub base_mint_recipient: String,
    pub base_destination_caller: Option<String>,
    pub amount_raw: String,
    pub max_protocol_fee_raw: String,
    pub recent_blockhash: String,
    pub last_valid_block_height: u64,
}
fn pda(program: &str, seeds: &[&[u8]]) -> Result<String> {
    let bytes: [u8; 32] = solana_public(program)?
        .try_into()
        .map_err(|_| "CCTP program key invalid")?;
    Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(bytes))
        .map(|v| v.0.to_string())
        .ok_or("canonical CCTP PDA unavailable")
}
#[derive(Clone)]
struct Meta {
    address: String,
    signer: bool,
    writable: bool,
}
impl SolanaCctpBurn {
    fn metas(&self) -> Result<Vec<Meta>> {
        let owner = solana_public(&self.owner)?;
        let mint = solana_public(crate::balances::SOL_USDC)?;
        let rows = vec![
            (self.owner.clone(), true, false),
            (self.owner.clone(), true, true), // customer also pays event rent
            (pda(SOL_MESSENGER, &[b"sender_authority"])?, false, false),
            (self.source_token_account.clone(), false, true),
            (
                pda(SOL_MESSENGER, &[b"denylist_account", &owner])?,
                false,
                false,
            ),
            (
                pda(SOL_TRANSMITTER, &[b"message_transmitter"])?,
                false,
                true,
            ),
            (pda(SOL_MESSENGER, &[b"token_messenger"])?, false, false),
            (
                pda(SOL_MESSENGER, &[b"remote_token_messenger", b"6"])?,
                false,
                false,
            ),
            (pda(SOL_MESSENGER, &[b"token_minter"])?, false, false),
            (pda(SOL_MESSENGER, &[b"local_token", &mint])?, false, true),
            (crate::balances::SOL_USDC.into(), false, true),
            (self.message_event_account.clone(), true, true),
            (SOL_TRANSMITTER.into(), false, false),
            (SOL_MESSENGER.into(), false, false),
            (azums_solana::TOKEN_PROGRAM.into(), false, false),
            ("11111111111111111111111111111111".into(), false, false),
            (pda(SOL_MESSENGER, &[b"__event_authority"])?, false, false),
            (SOL_MESSENGER.into(), false, false),
        ];
        Ok(rows
            .into_iter()
            .map(|(address, signer, writable)| Meta {
                address,
                signer,
                writable,
            })
            .collect())
    }
    fn instruction(&self) -> Result<Vec<u8>> {
        let amount = base::exact_units(&self.amount_raw, false)?;
        let maximum = base::exact_units(&self.max_protocol_fee_raw, true)?;
        if maximum >= amount {
            return Err("finite CCTP protocol fee below principal required");
        }
        let mut data = sha2::Sha256::digest(b"global:deposit_for_burn")[..8].to_vec();
        data.extend(amount.to_le_bytes());
        data.extend(6u32.to_le_bytes());
        data.extend(base::address_word(&self.base_mint_recipient)?);
        data.extend(match &self.base_destination_caller {
            Some(v) => base::address_word(v)?,
            None => vec![0; 32],
        });
        data.extend(maximum.to_le_bytes());
        data.extend(2000u32.to_le_bytes());
        Ok(data)
    }
    fn wire(&self) -> Result<(Vec<u8>, Vec<String>)> {
        if self.last_valid_block_height == 0 {
            return Err("CCTP original blockhash expiry required");
        }
        for key in [&self.owner, &self.message_event_account] {
            let bytes: [u8; 32] = solana_public(key)?
                .try_into()
                .map_err(|_| "CCTP signer key invalid")?;
            if !Pubkey::new_from_array(bytes).is_on_curve() {
                return Err("customer and event account must have real signing keys");
            }
        }
        let metas = self.metas()?;
        let mut merged: Vec<Meta> = Vec::new();
        for (index, meta) in metas.iter().enumerate() {
            // Only the explicitly duplicated owner and program are aliases.
            if let Some(existing) = merged.iter_mut().find(|v| v.address == meta.address) {
                if index != 1 && index != 17 {
                    return Err("CCTP burn account identities collide");
                }
                existing.signer |= meta.signer;
                existing.writable |= meta.writable;
            } else {
                merged.push(meta.clone());
            }
        }
        let mut keys = vec![self.owner.clone(), self.message_event_account.clone()];
        for writable in [true, false] {
            for meta in &merged {
                if !meta.signer && meta.writable == writable {
                    keys.push(meta.address.clone());
                }
            }
        }
        if keys.len() != merged.len() || keys.len() > 127 {
            return Err("exact CCTP account inventory required");
        }
        let readonly = merged.iter().filter(|v| !v.signer && !v.writable).count();
        let mut message = vec![2, 0, readonly as u8, keys.len() as u8];
        for key in &keys {
            message.extend(azums_solana::base58(key, 32)?);
        }
        let hash = azums_solana::base58(&self.recent_blockhash, 32)?;
        if zero(&hash) {
            return Err("valid original CCTP blockhash required");
        }
        message.extend(hash);
        message.push(1); // exactly one instruction
        let index = |key: &str| {
            keys.iter()
                .position(|v| v == key)
                .map(|n| n as u8)
                .ok_or("CCTP instruction account missing")
        };
        message.push(index(SOL_MESSENGER)?);
        message.push(metas.len() as u8);
        for meta in &metas {
            message.push(index(&meta.address)?);
        }
        let data = self.instruction()?;
        if data.len() >= 128 {
            return Err("CCTP burn instruction exceeds supported compact bound");
        }
        message.push(data.len() as u8);
        message.extend(data);
        if 129 + message.len() > 1232 {
            return Err("CCTP transaction exceeds Solana packet bound");
        }
        Ok((message, keys))
    }
    pub fn message(&self) -> Result<Vec<u8>> {
        Ok(self.wire()?.0)
    }
    pub fn verify_customer_signature(&self, customer: &[u8]) -> Result<()> {
        if customer.len() != 64 {
            return Err("one exact customer burn signature required");
        }
        UnparsedPublicKey::new(&signature::ED25519, solana_public(&self.owner)?)
            .verify(&self.message()?, customer)
            .map_err(|_| "customer signature differs from exact CCTP burn")
    }
    pub fn verify_signatures(&self, customer: &[u8], event: &[u8]) -> Result<VerifiedTransaction> {
        self.verify_customer_signature(customer)?;
        if event.len() != 64 {
            return Err("one exact event account signature required");
        }
        let message = self.message()?;
        UnparsedPublicKey::new(
            &signature::ED25519,
            solana_public(&self.message_event_account)?,
        )
        .verify(&message, event)
        .map_err(|_| "event account signature differs from original burn")?;
        let mut bytes = vec![2];
        bytes.extend(customer);
        bytes.extend(event);
        bytes.extend(message);
        Ok(VerifiedTransaction {
            local_only: false,
            network: Network::SolanaDevnet,
            encoded: BASE64.encode(&bytes),
            id: base58(customer),
            bytes,
        })
    }
    pub fn document(&self) -> Result<Value> {
        let (message, accounts) = self.wire()?;
        Ok(
            json!({"network":"solana_devnet","destination_network":"base_sepolia","asset":"USDC","decimals":6,"owner":self.owner,"source_token_account":self.source_token_account,"message_event_account":self.message_event_account,"mint_recipient":self.base_mint_recipient,"amount_raw":self.amount_raw,"max_protocol_fee_raw":self.max_protocol_fee_raw,"required_signatures":2,"unsigned_sha256":crate::digest(&message),"accounts":accounts,"last_valid_block_height":self.last_valid_block_height,"event_account_bytes":428,"event_rent_budget_required":true,"network_fee_budget_required":true,"source_burn_verified":false,"destination_mint_verified":false,"financial_execution_authorized":false}),
        )
    }
}

#[cfg(test)]
mod tests;
