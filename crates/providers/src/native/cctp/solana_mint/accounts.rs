//! Only finalized fixed-program account observations construct a mint plan.
use super::*;
fn program(program: &Value, data: &Value, slot: u64) -> Result<()> {
    let bytes = solana_state::account_bytes(program, LOADER, true, 36)?;
    let address = pda(LOADER, &[&solana_public(SOL_MESSENGER)?])?;
    if bytes.len() != 36
        || bytes[..4] != 2u32.to_le_bytes()
        || bytes[4..] != solana_public(&address)?
    {
        return Err("canonical CCTP messenger program/data identity required");
    }
    let code = solana_state::account_bytes(data, LOADER, false, 1_048_576)?;
    if code.len() < 49
        || code[..4] != 3u32.to_le_bytes()
        || u64_le(&code, 4)? > slot
        || !matches!(code[12], 0 | 1)
        || code[12] == 1 && zero(&code[13..45])
        || code[45..49] != *b"\x7fELF"
    {
        return Err("deployed CCTP messenger code required");
    }
    Ok(())
}
fn bump(program: &str, seeds: &[&[u8]]) -> Result<u8> {
    let bytes: [u8; 32] = solana_public(program)?
        .try_into()
        .map_err(|_| "CCTP key missing")?;
    Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(bytes))
        .map(|v| v.1)
        .ok_or("CCTP bump unavailable")
}
struct Preparation<'a> {
    verified: &'a VerifiedAttestation,
    owner: &'a str,
    fee_owner: &'a str,
    hash: &'a Value,
    minimum: u64,
    observed_at: u64,
}
fn snapshot(response: &Value, input: Preparation<'_>) -> Result<SolanaCctpMint> {
    let slot = response["context"]["slot"]
        .as_u64()
        .filter(|v| *v >= input.minimum && *v > 0)
        .ok_or("finalized CCTP destination snapshot missing or stale")?;
    let values = response["value"]
        .as_array()
        .filter(|v| v.len() == 13)
        .ok_or("complete atomic CCTP destination accounts required")?;
    program(&values[0], &values[1], slot)?;
    let message = &input.verified.message;
    if message.destination != Network::SolanaDevnet || message.source != Network::BaseSepolia {
        return Err("Base to Solana CCTP destination required");
    }
    let a = Addresses::derive(message, input.fee_owner)?;
    if messenger(&values[2], be_u32(&message.raw, 148)?)? != input.fee_owner {
        return Err("CCTP fee recipient changed during preparation");
    }
    let remote = account(&values[3], SOL_MESSENGER, 44, "RemoteTokenMessenger")?;
    if u32_le(&remote, 8)? != 6 || remote[12..44] != base::address_word(BASE_MESSENGER)? {
        return Err("CCTP remote messenger route differs");
    }
    let minter = account(&values[4], SOL_MESSENGER, 74, "TokenMinter")?;
    if zero(&minter[8..40])
        || zero(&minter[40..72])
        || minter[72] != 0
        || minter[73] != bump(SOL_MESSENGER, &[b"token_minter"])?
    {
        return Err("active canonical CCTP token minter required");
    }
    let mint = solana_public(crate::balances::SOL_USDC)?;
    let local = account(&values[5], SOL_MESSENGER, 130, "LocalToken")?;
    if local[8..40] != solana_public(&a.custody)?
        || local[40..72] != mint
        || local[128] != bump(SOL_MESSENGER, &[b"local_token", &mint])?
        || local[129] != bump(SOL_MESSENGER, &[b"custody", &mint])?
    {
        return Err("CCTP local token/custody mapping differs");
    }
    let pair = account(&values[6], SOL_MESSENGER, 77, "TokenPair")?;
    let remote_token = base::address_word(crate::balances::BASE_USDC)?;
    if u32_le(&pair, 8)? != 6
        || pair[12..44] != remote_token
        || pair[44..76] != solana_public(&a.local)?
        || pair[76] != bump(SOL_MESSENGER, &[b"token_pair", b"6", &remote_token])?
    {
        return Err("CCTP source token pair differs");
    }
    let fee = token(&values[7], &a.fee, input.fee_owner)?;
    let recipient = token(&values[8], &a.recipient, input.owner)?;
    let custody = token(&values[9], &a.custody, &a.minter)?;
    if a.fee == a.recipient || a.fee == a.custody || a.recipient == a.custody {
        return Err("distinct CCTP fee, recipient and custody accounts required");
    }
    if !values[10].is_null() {
        return Err("CCTP destination nonce already exists; reconcile its original effect");
    }
    let mint_account =
        solana_state::account_bytes(&values[11], azums_solana::TOKEN_PROGRAM, false, 82)?;
    if mint_account.len() != 82 || mint_account[44] != 6 || mint_account[45] != 1 {
        return Err("initialized official six-decimal CCTP USDC mint required");
    }
    let amount = uint64_word(&message.raw[216..248])?;
    let fee_raw = uint64_word(&message.raw[312..344])?;
    let net = amount
        .checked_sub(fee_raw)
        .ok_or("CCTP mint principal underflow")?;
    if custody.amount < amount
        || recipient.amount.checked_add(net).is_none()
        || fee.amount.checked_add(fee_raw).is_none()
    {
        return Err("CCTP custody liquidity or destination integer capacity insufficient");
    }
    let hash_slot = input.hash["context"]["slot"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= slot)
        .ok_or("CCTP mint blockhash observation differs")?;
    let blockhash = input.hash["value"]["blockhash"]
        .as_str()
        .ok_or("CCTP mint original blockhash missing")?;
    let expiry = input.hash["value"]["lastValidBlockHeight"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("CCTP mint original expiry missing")?;
    let payer = &values[12];
    if payer["owner"] != "11111111111111111111111111111111"
        || payer["executable"] != false
        || payer["data"] != json!(["", "base64"])
    {
        return Err("ordinary existing customer fee/rent payer required");
    }
    let payer_balance = payer["lamports"]
        .as_u64()
        .ok_or("CCTP payer balance missing")?;
    let plan = SolanaCctpMint {
        owner: input.owner.into(),
        message: message.clone(),
        attestation: input.verified.attestation.clone(),
        recipient,
        fee,
        custody,
        addresses: a,
        recent_blockhash: blockhash.into(),
        last_valid_block_height: expiry,
        observed_slot: slot,
        observed_at: input.observed_at,
        state_sha256: crate::digest(
            &serde_json::to_vec(&json!([response, hash_slot]))
                .map_err(|_| "CCTP destination evidence encoding failed")?,
        ),
        payer_balance,
    };
    plan.message()?;
    Ok(plan)
}
impl Alchemy {
    /// Read-only genuine preparation; no account creation, signing or dispatch.
    pub async fn prepare_solana_cctp_mint(
        &self,
        verified: &VerifiedAttestation,
        owner: &str,
    ) -> Result<SolanaCctpMint> {
        solana_public(owner)?;
        if verified.message.destination != Network::SolanaDevnet {
            return Err("verified Solana destination required");
        }
        let destination = self.solana_cctp_attesters().await?;
        let bound = BoundMessage {
            message: verified.message.clone(),
            emitted_sha256: verified.emitted_sha256.clone(),
        };
        destination.verify(&bound, &verified.attestation, epoch()?)?;
        let observed_at = epoch()?;
        let messenger_address = pda(SOL_MESSENGER, &[b"token_messenger"])?;
        let initial = self
            .read(
                Network::SolanaDevnet,
                "getAccountInfo",
                json!([messenger_address,{"encoding":"base64","commitment":"finalized"}]),
            )
            .await?;
        let fee_owner = messenger(&initial["value"], be_u32(&verified.message.raw, 148)?)?;
        let initial_slot = initial["context"]["slot"]
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or("CCTP messenger discovery slot missing")?;
        let hash = self
            .read(
                Network::SolanaDevnet,
                "getLatestBlockhash",
                json!([{"commitment":"finalized","minContextSlot":initial_slot}]),
            )
            .await?;
        let minimum = hash["context"]["slot"]
            .as_u64()
            .filter(|v| *v >= initial_slot)
            .ok_or("CCTP mint blockhash is stale")?;
        let addresses = Addresses::derive(&verified.message, &fee_owner)?;
        let mut reads = addresses.reads()?;
        reads.push(owner.into());
        let response=self.read(Network::SolanaDevnet,"getMultipleAccounts",json!([reads,{"encoding":"base64","commitment":"finalized","minContextSlot":minimum}])).await?;
        destination.verify(&bound, &verified.attestation, epoch()?)?;
        if epoch()?.saturating_sub(observed_at) > 60 {
            return Err("CCTP destination preparation expired");
        }
        snapshot(
            &response,
            Preparation {
                verified,
                owner,
                fee_owner: &fee_owner,
                hash: &hash,
                minimum,
                observed_at,
            },
        )
    }
}

#[cfg(test)]
pub(super) mod tests;
