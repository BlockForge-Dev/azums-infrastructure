//! Native Solana CCTP V2 destination transaction, prepared from trusted state.
//! The protocol transfers USDC out of Circle custody; a nonce alone is not payment.
use super::*;
use sha2::Digest;
use solana_pubkey::Pubkey;
mod accounts;
mod receipts;
mod retained;
pub use retained::RetainedSolanaMint;

const ASSOCIATED_TOKEN: &str = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL";
const LOADER: &str = "BPFLoaderUpgradeab1e11111111111111111111111";
fn pda(program: &str, seeds: &[&[u8]]) -> Result<String> {
    let key: [u8; 32] = solana_public(program)?
        .try_into()
        .map_err(|_| "exact CCTP program key required")?;
    Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(key))
        .map(|v| v.0.to_string())
        .ok_or("canonical CCTP destination PDA unavailable")
}
fn discriminator(name: &str) -> [u8; 8] {
    let value = sha2::Sha256::digest(name.as_bytes());
    let mut result = [0; 8];
    result.copy_from_slice(&value[..8]);
    result
}
pub(super) fn account(raw: &Value, owner: &str, size: usize, name: &str) -> Result<Vec<u8>> {
    let bytes = solana_state::account_bytes(raw, owner, false, size)?;
    if bytes.len() != size || bytes[..8] != discriminator(&format!("account:{name}")) {
        return Err("exact canonical CCTP destination state required");
    }
    Ok(bytes)
}
pub(super) fn u32_le(raw: &[u8], index: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        raw.get(index..index + 4)
            .ok_or("CCTP destination integer missing")?
            .try_into()
            .map_err(|_| "CCTP destination integer invalid")?,
    ))
}
pub(super) fn u64_le(raw: &[u8], index: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        raw.get(index..index + 8)
            .ok_or("CCTP destination amount missing")?
            .try_into()
            .map_err(|_| "CCTP destination amount invalid")?,
    ))
}
pub(super) fn messenger(raw: &Value, body_version: u32) -> Result<String> {
    let bytes = account(raw, SOL_MESSENGER, 177, "TokenMessenger")?;
    if zero(&bytes[8..40])
        || zero(&bytes[40..72])
        || zero(&bytes[109..141])
        || zero(&bytes[141..173])
        || u32_le(&bytes, 104)? != body_version
    {
        return Err("CCTP messenger owner, fee recipient or body version differs");
    }
    Ok(base58(&bytes[109..141]))
}
#[derive(Clone)]
struct Token {
    address: String,
    owner: String,
    amount: u64,
}
fn token(raw: &Value, address: &str, owner: &str) -> Result<Token> {
    let bytes = solana_state::account_bytes(raw, azums_solana::TOKEN_PROGRAM, false, 165)?;
    if bytes.len() != 165
        || bytes[..32] != solana_public(crate::balances::SOL_USDC)?
        || bytes[32..64] != solana_public(owner)?
        || u32_le(&bytes, 72)? != 0
        || bytes[108] != 1
        || u32_le(&bytes, 109)? != 0
        || u64_le(&bytes, 121)? != 0
        || u32_le(&bytes, 129)? != 0
    {
        return Err("existing initialized undelegated CCTP USDC token account required");
    }
    Ok(Token {
        address: address.into(),
        owner: owner.into(),
        amount: u64_le(&bytes, 64)?,
    })
}
pub(super) fn token_balance(raw: &Value, owner: &str) -> Result<u64> {
    Ok(token(raw, "source", owner)?.amount)
}
struct Addresses {
    messenger: String,
    remote: String,
    minter: String,
    local: String,
    pair: String,
    custody: String,
    fee: String,
    recipient: String,
    used_nonce: String,
}
impl Addresses {
    fn derive(message: &MessageBytes, fee_owner: &str) -> Result<Self> {
        let mint = solana_public(crate::balances::SOL_USDC)?;
        let token_program = solana_public(azums_solana::TOKEN_PROGRAM)?;
        let fee_key = solana_public(fee_owner)?;
        Ok(Self {
            messenger: pda(SOL_MESSENGER, &[b"token_messenger"])?,
            remote: pda(SOL_MESSENGER, &[b"remote_token_messenger", b"6"])?,
            minter: pda(SOL_MESSENGER, &[b"token_minter"])?,
            local: pda(SOL_MESSENGER, &[b"local_token", &mint])?,
            pair: pda(
                SOL_MESSENGER,
                &[
                    b"token_pair",
                    b"6",
                    &base::address_word(crate::balances::BASE_USDC)?,
                ],
            )?,
            custody: pda(SOL_MESSENGER, &[b"custody", &mint])?,
            fee: pda(ASSOCIATED_TOKEN, &[&fee_key, &token_program, &mint])?,
            recipient: base58(&message.raw[184..216]),
            used_nonce: pda(SOL_TRANSMITTER, &[b"used_nonce", &message.raw[12..44]])?,
        })
    }
    fn reads(&self) -> Result<Vec<String>> {
        Ok(vec![
            SOL_MESSENGER.into(),
            pda(LOADER, &[&solana_public(SOL_MESSENGER)?])?,
            self.messenger.clone(),
            self.remote.clone(),
            self.minter.clone(),
            self.local.clone(),
            self.pair.clone(),
            self.fee.clone(),
            self.recipient.clone(),
            self.custody.clone(),
            self.used_nonce.clone(),
            crate::balances::SOL_USDC.into(),
        ])
    }
}
/// No Deserialize: customer JSON cannot manufacture verified destination accounts.
pub struct SolanaCctpMint {
    owner: String,
    message: MessageBytes,
    attestation: Vec<u8>,
    recipient: Token,
    fee: Token,
    custody: Token,
    addresses: Addresses,
    recent_blockhash: String,
    last_valid_block_height: u64,
    observed_slot: u64,
    observed_at: u64,
    state_sha256: String,
    payer_balance: u64,
}
fn compact(n: usize) -> Result<Vec<u8>> {
    if n > 1232 {
        return Err("CCTP compact field exceeds packet bound");
    }
    let mut value = n;
    let mut result = Vec::new();
    loop {
        let mut byte = (value & 127) as u8;
        value >>= 7;
        if value > 0 {
            byte |= 128;
        }
        result.push(byte);
        if value == 0 {
            break;
        }
    }
    Ok(result)
}
impl SolanaCctpMint {
    fn wire(&self) -> Result<(Vec<u8>, Vec<String>)> {
        if self.message.destination != Network::SolanaDevnet
            || self.last_valid_block_height == 0
            || self.attestation.is_empty()
            || !self.attestation.len().is_multiple_of(65)
        {
            return Err("verified Solana destination attestation and expiry required");
        }
        let owner = solana_public(&self.owner)?;
        if !zero(&self.message.raw[108..140]) && self.message.raw[108..140] != owner {
            return Err("CCTP mint customer differs from destination caller");
        }
        let a = &self.addresses;
        let authority = pda(
            SOL_TRANSMITTER,
            &[
                b"message_transmitter_authority",
                &solana_public(SOL_MESSENGER)?,
            ],
        )?;
        let rows = vec![
            (self.owner.clone(), true),
            (self.owner.clone(), false),
            (authority, false),
            (pda(SOL_TRANSMITTER, &[b"message_transmitter"])?, false),
            (a.used_nonce.clone(), true),
            (SOL_MESSENGER.into(), false),
            ("11111111111111111111111111111111".into(), false),
            (pda(SOL_TRANSMITTER, &[b"__event_authority"])?, false),
            (SOL_TRANSMITTER.into(), false),
            (a.messenger.clone(), false),
            (a.remote.clone(), false),
            (a.minter.clone(), false),
            (a.local.clone(), true),
            (a.pair.clone(), false),
            (a.fee.clone(), true),
            (a.recipient.clone(), true),
            (a.custody.clone(), true),
            (azums_solana::TOKEN_PROGRAM.into(), false),
            (pda(SOL_MESSENGER, &[b"__event_authority"])?, false),
            (SOL_MESSENGER.into(), false),
        ];
        let mut inventory: Vec<(String, bool)> = Vec::new();
        for (index, (address, writable)) in rows.iter().enumerate() {
            if let Some(existing) = inventory.iter_mut().find(|v| v.0 == *address) {
                if index != 1 && index != 19 {
                    return Err("CCTP mint account identities collide");
                }
                existing.1 |= *writable;
            } else {
                inventory.push((address.clone(), *writable));
            }
        }
        let mut keys = vec![self.owner.clone()];
        for writable in [true, false] {
            for (address, is_writable) in &inventory {
                if address != &self.owner && *is_writable == writable {
                    keys.push(address.clone());
                }
            }
        }
        if keys.len() != inventory.len() || keys.len() > 127 {
            return Err("exact CCTP mint account inventory required");
        }
        let readonly = inventory.iter().filter(|v| !v.1).count();
        let mut output = vec![1, 0, readonly as u8, keys.len() as u8];
        for key in &keys {
            output.extend(azums_solana::base58(key, 32)?);
        }
        let hash = azums_solana::base58(&self.recent_blockhash, 32)?;
        if zero(&hash) {
            return Err("original CCTP mint blockhash required");
        }
        output.extend(hash);
        output.push(1);
        let index = |address: &str| {
            keys.iter()
                .position(|v| v == address)
                .map(|v| v as u8)
                .ok_or("CCTP mint account missing")
        };
        output.push(index(SOL_TRANSMITTER)?);
        output.push(rows.len() as u8);
        for (address, _) in &rows {
            output.push(index(address)?);
        }
        let mut data = discriminator("global:receive_message").to_vec();
        data.extend((self.message.raw.len() as u32).to_le_bytes());
        data.extend(&self.message.raw);
        data.extend((self.attestation.len() as u32).to_le_bytes());
        data.extend(&self.attestation);
        output.extend(compact(data.len())?);
        output.extend(data);
        if output.len() + 65 > 1232 {
            return Err(
                "CCTP attester quorum needs a separately implemented Solana v0 transaction",
            );
        }
        Ok((output, keys))
    }
    pub fn message(&self) -> Result<Vec<u8>> {
        Ok(self.wire()?.0)
    }
    pub fn verify_signature(&self, customer: &[u8]) -> Result<VerifiedTransaction> {
        if customer.len() != 64 {
            return Err("one exact customer mint signature required");
        }
        let message = self.message()?;
        UnparsedPublicKey::new(&signature::ED25519, solana_public(&self.owner)?)
            .verify(&message, customer)
            .map_err(|_| "customer signature differs from original CCTP mint")?;
        let mut bytes = vec![1];
        bytes.extend(customer);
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
        Ok(
            json!({"network":"solana_devnet","source_network":"base_sepolia","owner":self.owner,"recipient_token_account":self.recipient.address,"fee_token_account":self.fee.address,"custody_token_account":self.custody.address,"amount_raw":self.message.amount_raw()?,"net_amount_raw":self.message.net_amount_raw()?,"fee_raw":uint64_word(&self.message.raw[312..344])?.to_string(),"unsigned_sha256":crate::digest(&self.message()?),"observation_slot":self.observed_slot,"observed_at_epoch":self.observed_at,"state_sha256":self.state_sha256,"last_valid_block_height":self.last_valid_block_height,"payer_balance_lamports":self.payer_balance.to_string(),"used_nonce_account_bytes":9,"nonce_rent_budget_required":true,"network_fee_budget_required":true,"destination_effect":"circle_custody_transfer","financial_execution_authorized":false,"destination_mint_verified":false}),
        )
    }
}
