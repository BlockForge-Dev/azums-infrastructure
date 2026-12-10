//! Circle V2 Borsh layouts pinned to b37d577fc1dc317ce9bc0316c5063afe38744ce3.
use super::super::solana_mint::{account, messenger, token_balance, u32_le, u64_le};
use super::*;

fn bump(seeds: &[&[u8]]) -> Result<u8> {
    let bytes: [u8; 32] = solana_public(SOL_MESSENGER)?
        .try_into()
        .map_err(|_| "CCTP program key missing")?;
    Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(bytes))
        .map(|v| v.1)
        .ok_or("CCTP canonical bump missing")
}
fn program(raw: &Value, data: &Value, slot: u64) -> Result<()> {
    let address = pda(LOADER, &[&solana_public(SOL_MESSENGER)?])?;
    let raw = solana_state::account_bytes(raw, LOADER, true, 36)?;
    let data = solana_state::account_bytes(data, LOADER, false, 1_048_576)?;
    if raw.len() != 36
        || raw[..4] != 2u32.to_le_bytes()
        || raw[4..] != solana_public(&address)?
        || data.len() < 49
        || data[..4] != 3u32.to_le_bytes()
        || u64_le(&data, 4)? > slot
        || !matches!(data[12], 0 | 1)
        || data[12] == 1 && zero(&data[13..45])
        || data[45..49] != *b"\x7fELF"
    {
        return Err("canonical deployed CCTP source messenger and code required");
    }
    Ok(())
}
pub(super) fn snapshot(
    intent: &SolanaCctpBurnIntent,
    hash: &Value,
    response: &Value,
    observed_at: u64,
) -> Result<PreparedSolanaBurn> {
    snapshot_original(
        intent,
        intent.plan(hash)?,
        slot(hash, 1)?,
        response,
        observed_at,
    )
}
// The minimum is an observation context, never a fabricated new blockhash reply.
pub(super) fn snapshot_original(
    intent: &SolanaCctpBurnIntent,
    plan: SolanaCctpBurn,
    minimum: u64,
    response: &Value,
    observed_at: u64,
) -> Result<PreparedSolanaBurn> {
    if minimum == 0
        || intent
            .original(&plan.recent_blockhash, plan.last_valid_block_height)?
            .message()?
            != plan.message()?
    {
        return Err("exact original CCTP burn intent required");
    }
    let observed_slot = slot(response, minimum)?;
    let values = response["value"]
        .as_array()
        .filter(|v| v.len() == 14)
        .ok_or("complete atomic CCTP burn accounts required")?;
    program(&values[0], &values[1], observed_slot)?;
    let transmitter = solana_state::snapshot(
        &json!({"context":{"slot":observed_slot},"value":[values[2],values[3],values[4]]}),
        &pda(LOADER, &[&solana_public(SOL_TRANSMITTER)?])?,
        observed_slot,
        observed_at,
    )?;
    if transmitter.version != 1 {
        return Err("reviewed CCTP V2 source message version required");
    }
    messenger(&values[5], 1)?;
    let state = account(&values[5], SOL_MESSENGER, 177, "TokenMessenger")?;
    if state[108] != bump(&[b"sender_authority"])? {
        return Err("CCTP sender authority bump differs");
    }
    let amount = base::exact_units(&intent.amount_raw, false)?;
    let rate = u32_le(&state, 173)? as u128;
    let minimum_fee = if rate == 0 {
        0
    } else {
        ((amount as u128 * rate) / 10_000_000).max(1)
    };
    if rate > 0 && amount <= 1
        || minimum_fee > base::exact_units(&intent.max_protocol_fee_raw, true)? as u128
    {
        return Err("approved CCTP protocol fee below current source minimum");
    }
    let remote = account(&values[6], SOL_MESSENGER, 44, "RemoteTokenMessenger")?;
    if u32_le(&remote, 8)? != 6 || remote[12..44] != base::address_word(BASE_MESSENGER)? {
        return Err("CCTP destination messenger route differs");
    }
    let minter = account(&values[7], SOL_MESSENGER, 74, "TokenMinter")?;
    if zero(&minter[8..40])
        || zero(&minter[40..72])
        || minter[72] != 0
        || minter[73] != bump(&[b"token_minter"])?
    {
        return Err("active canonical CCTP source token minter required");
    }
    let mint = solana_public(crate::balances::SOL_USDC)?;
    let local = account(&values[8], SOL_MESSENGER, 130, "LocalToken")?;
    if local[8..40] != solana_public(&pda(SOL_MESSENGER, &[b"custody", &mint])?)?
        || local[40..72] != mint
        || local[128] != bump(&[b"local_token", &mint])?
        || local[129] != bump(&[b"custody", &mint])?
        || u64_le(&local, 72)? < amount
    {
        return Err("CCTP source token mapping or burn limit differs");
    }
    let mint = solana_state::account_bytes(&values[9], azums_solana::TOKEN_PROGRAM, false, 82)?;
    if mint.len() != 82
        || mint[44] != 6
        || mint[45] != 1
        || u64_le(&mint, 36)? < amount
        || u32_le(&mint, 0)? > 1
        || u32_le(&mint, 46)? > 1
    {
        return Err("official initialized six-decimal source USDC mint required");
    }
    let balance = token_balance(&values[10], &intent.owner)?;
    if balance < amount {
        return Err("customer source USDC balance does not cover CCTP principal");
    }
    let payer = &values[11];
    if payer["owner"] != SYSTEM
        || payer["executable"] != false
        || payer["data"] != json!(["", "base64"])
    {
        return Err("existing ordinary customer source SOL payer required");
    }
    let payer_balance = payer["lamports"]
        .as_u64()
        .ok_or("CCTP source payer balance missing")?;
    // Conservatively refuse even an empty existing denylist account. An existing
    // event address must be reconciled, never overwritten or silently replaced.
    if !values[12].is_null() || !values[13].is_null() {
        return Err("CCTP source denylist or original event account already exists");
    }
    let snapshot = json!({"slot":observed_slot,"minimum_context_slot":minimum,
        "source_token_balance_raw":balance.to_string(),"payer_lamports_raw":payer_balance.to_string(),
        "minimum_protocol_fee_raw":minimum_fee.to_string(),"event_account_bytes":EVENT_BYTES,
        "transmitter":transmitter.document(),
        "accounts_sha256":crate::digest(&serde_json::to_vec(response).map_err(|_| "CCTP source evidence encoding failed")?),
        "basis":"single_provider_finalized_atomic_source_accounts","independent_finality_certified":false});
    Ok(PreparedSolanaBurn {
        plan,
        observed_at,
        snapshot,
        fee: 0,
        rent: 0,
        simulation: Value::Null,
        quote_slot: 0,
        height: 0,
    })
}
