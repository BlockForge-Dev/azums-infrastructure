//! Fixed official Solana transmitter state, observed atomically at finality.
use super::*;
use sha2::Digest;
use solana_pubkey::Pubkey;

const LOADER: &str = "BPFLoaderUpgradeab1e11111111111111111111111";
const MAX_PROGRAM_BYTES: usize = 1_048_576;

fn pubkey(address: &str) -> Result<Pubkey> {
    Ok(Pubkey::new_from_array(
        solana_public(address)?
            .try_into()
            .map_err(|_| "exact Solana program address required")?,
    ))
}
pub(super) fn state_address() -> Result<String> {
    Pubkey::try_find_program_address(&[b"message_transmitter"], &pubkey(SOL_TRANSMITTER)?)
        .map(|(p, _)| p.to_string())
        .ok_or("canonical transmitter PDA unavailable")
}
pub(super) fn account_bytes(
    value: &Value,
    owner: &str,
    executable: bool,
    maximum: usize,
) -> Result<Vec<u8>> {
    if value["owner"] != owner || value["executable"] != executable {
        return Err("CCTP account owner or executable identity differs");
    }
    let data = value["data"]
        .as_array()
        .filter(|v| v.len() == 2 && v[1] == "base64")
        .ok_or("exact base64 CCTP account data required")?;
    let encoded = data[0]
        .as_str()
        .filter(|s| s.len() <= maximum.div_ceil(3) * 4)
        .ok_or("CCTP account exceeds its finite bound")?;
    let raw = BASE64
        .decode(encoded.as_bytes())
        .map_err(|_| "CCTP account encoding invalid")?;
    if raw.len() > maximum || BASE64.encode(&raw) != encoded {
        return Err("canonical bounded CCTP account encoding required");
    }
    Ok(raw)
}
fn program_data_address(value: &Value) -> Result<String> {
    let raw = account_bytes(value, LOADER, true, 36)?;
    if raw.len() != 36 || raw[..4] != 2u32.to_le_bytes() || zero(&raw[4..]) {
        return Err("official upgradeable CCTP program account required");
    }
    let address = base58(&raw[4..]);
    // The loader derives the ProgramData address from the program ID itself.
    let expected =
        Pubkey::try_find_program_address(&[pubkey(SOL_TRANSMITTER)?.as_ref()], &pubkey(LOADER)?)
            .ok_or("CCTP program data PDA unavailable")?
            .0
            .to_string();
    if address != expected {
        return Err("CCTP program data is not the canonical loader PDA");
    }
    Ok(address)
}
fn le_u32(raw: &[u8], start: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        raw.get(start..start + 4)
            .ok_or("CCTP state integer missing")?
            .try_into()
            .map_err(|_| "CCTP state integer invalid")?,
    ))
}
fn le_u64(raw: &[u8], start: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(
        raw.get(start..start + 8)
            .ok_or("CCTP state amount missing")?
            .try_into()
            .map_err(|_| "CCTP state amount invalid")?,
    ))
}
fn state(raw: &[u8]) -> Result<(u32, usize, BTreeSet<Vec<u8>>)> {
    let discriminator = sha2::Sha256::digest(b"account:MessageTransmitter");
    if raw.len() < 193
        || raw.len() > 161 + 32 * 16
        || raw[..8] != discriminator[..8]
        || zero(&raw[8..40])
        || zero(&raw[72..104])
        || zero(&raw[104..136])
        || raw[136] != 0
        || le_u32(raw, 137)? != 5
    {
        return Err("unpaused official Solana transmitter state required");
    }
    let version = le_u32(raw, 141)?;
    let threshold = le_u32(raw, 145)? as usize;
    let count = le_u32(raw, 149)? as usize;
    if !(1..=16).contains(&count)
        || threshold == 0
        || threshold > count
        || raw.len() < 161 + count * 32
        || le_u64(raw, 153 + count * 32)? < 228
    {
        return Err("finite valid Solana CCTP attester quorum required");
    }
    let mut keys = BTreeSet::new();
    for key in raw[153..153 + count * 32].chunks_exact(32) {
        if !zero(&key[..12]) || zero(&key[12..]) || !keys.insert(key[12..].to_vec()) {
            return Err("distinct canonical Solana CCTP attesters required");
        }
    }
    // Anchor may retain allocated trailing bytes when a vector shrinks. These
    // bytes are not attesters; the Borsh length and threshold alone determine it.
    Ok((version, threshold, keys))
}
pub(super) fn snapshot(
    response: &Value,
    expected_data: &str,
    min_slot: u64,
    observed_at: u64,
) -> Result<Attesters> {
    let slot = response["context"]["slot"]
        .as_u64()
        .filter(|n| *n >= min_slot && *n > 0)
        .ok_or("finalized Solana CCTP observation slot missing or stale")?;
    let accounts = response["value"]
        .as_array()
        .filter(|v| v.len() == 3)
        .ok_or("atomic CCTP program, program data and state observation required")?;
    if program_data_address(&accounts[0])? != expected_data {
        return Err("CCTP program data changed during observation");
    }
    let program = account_bytes(&accounts[1], LOADER, false, MAX_PROGRAM_BYTES)?;
    if program.len() <= 45
        || program[..4] != 3u32.to_le_bytes()
        || le_u64(&program, 4)? > slot
        || !matches!(program[12], 0 | 1)
        || program[12] == 1 && zero(&program[13..45])
        || program[45..49.min(program.len())] != *b"\x7fELF"
    {
        return Err("valid deployed CCTP program data required");
    }
    let raw = account_bytes(&accounts[2], SOL_TRANSMITTER, false, 161 + 32 * 16)?;
    let (version, threshold, keys) = state(&raw)?;
    let evidence = json!({"network":"solana_devnet","transmitter":SOL_TRANSMITTER,"state_address":state_address()?,"slot":slot,"program_data_address":expected_data,"program_upgrade_slot":le_u64(&program,4)?,"program_code_sha256":crate::digest(&program[45..]),"state_sha256":crate::digest(&raw),"version":version,"threshold":threshold,"enabled_attesters":keys.iter().map(|v|format!("0x{}",hex(v))).collect::<Vec<_>>(),"observed_at_epoch":observed_at,"basis":"single_provider_finalized_atomic_program_and_state","independent_finality_certified":false});
    Ok(Attesters {
        network: Network::SolanaDevnet,
        version,
        threshold,
        keys,
        observed_at,
        evidence,
    })
}

impl Alchemy {
    /// Customer/Iris JSON never supplies the attester set. The executable
    /// program, its loader-derived code account and canonical state PDA bind one
    /// finalized RPC context. No signing, dispatch or token effects are allowed.
    pub async fn solana_cctp_attesters(&self) -> Result<Attesters> {
        self.verify_network(Network::SolanaDevnet).await?;
        let observed_at = epoch()?;
        let program = self
            .read(
                Network::SolanaDevnet,
                "getAccountInfo",
                json!([SOL_TRANSMITTER,{"encoding":"base64","commitment":"finalized"}]),
            )
            .await?;
        let min_slot = program["context"]["slot"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or("finalized CCTP program discovery slot required")?;
        let data = program_data_address(&program["value"])?;
        let response = self.read(Network::SolanaDevnet,"getMultipleAccounts",json!([[SOL_TRANSMITTER,data,state_address()?],{"encoding":"base64","commitment":"finalized","minContextSlot":min_slot}])).await?;
        let snapshot = snapshot(&response, &data, min_slot, observed_at)?;
        if epoch()?.saturating_sub(observed_at) > 60 {
            return Err("Solana CCTP observation expired");
        }
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests;
