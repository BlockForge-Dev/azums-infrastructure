//! Read-only, fixed-route source preflight. This does not authorize a burn.
use super::*;
use solana_pubkey::Pubkey;
mod accounts;
#[cfg(test)]
mod tests;

const LOADER: &str = "BPFLoaderUpgradeab1e11111111111111111111111";
const SYSTEM: &str = "11111111111111111111111111111111";
const EVENT_BYTES: u64 = 428;

/// Exact customer intent and independently bounded source SOL costs. Customer
/// destination caller is mandatory; unrelated relayers cannot consume the mint.
#[derive(Clone)]
pub struct SolanaCctpBurnIntent {
    pub owner: String,
    pub source_token_account: String,
    pub message_event_account: String,
    pub base_mint_recipient: String,
    pub base_destination_caller: String,
    pub amount_raw: String,
    pub max_protocol_fee_raw: String,
    pub network_fee_budget_lamports: u64,
    pub event_rent_budget_lamports: u64,
}
impl SolanaCctpBurnIntent {
    fn original(&self, blockhash: &str, last_valid_block_height: u64) -> Result<SolanaCctpBurn> {
        if self.network_fee_budget_lamports == 0
            || self.network_fee_budget_lamports > 1_000_000
            || self.event_rent_budget_lamports == 0
            || self.event_rent_budget_lamports > 100_000_000
        {
            return Err("finite separate CCTP network fee and event rent budgets required");
        }
        let plan = SolanaCctpBurn {
            owner: self.owner.clone(),
            source_token_account: self.source_token_account.clone(),
            message_event_account: self.message_event_account.clone(),
            base_mint_recipient: self.base_mint_recipient.clone(),
            base_destination_caller: Some(self.base_destination_caller.clone()),
            amount_raw: self.amount_raw.clone(),
            max_protocol_fee_raw: self.max_protocol_fee_raw.clone(),
            recent_blockhash: blockhash.into(),
            last_valid_block_height,
        };
        plan.message()?;
        Ok(plan)
    }
    fn plan(&self, hash: &Value) -> Result<SolanaCctpBurn> {
        self.original(
            hash["value"]["blockhash"]
                .as_str()
                .ok_or("original CCTP source blockhash required")?,
            hash["value"]["lastValidBlockHeight"]
                .as_u64()
                .ok_or("original CCTP source expiry required")?,
        )
    }
}

/// Only fixed-network RPC preparation can construct this type. No deserializer,
/// signing permission, event key, broadcast capability or settlement authority.
pub struct PreparedSolanaBurn {
    plan: SolanaCctpBurn,
    observed_at: u64,
    snapshot: Value,
    fee: u64,
    rent: u64,
    simulation: Value,
    quote_slot: u64,
    height: u64,
}
impl PreparedSolanaBurn {
    pub fn original_burn(&self) -> &SolanaCctpBurn {
        &self.plan
    }
    pub fn validate(&self, now: u64) -> Result<()> {
        if now < self.observed_at || now - self.observed_at > 60 {
            return Err("CCTP source preparation expired");
        }
        self.plan.message()?;
        Ok(())
    }
    pub fn document(&self) -> Result<Value> {
        let mut doc = self.plan.document()?;
        doc["observed_at_epoch"] = json!(self.observed_at);
        doc["source_snapshot"] = self.snapshot.clone();
        doc["source_costs"] = json!({"network_fee_lamports":self.fee.to_string(),
            "event_account_rent_lamports":self.rent.to_string(),
            "total_source_lamports":(self.fee+self.rent).to_string(),
            "fee_quote_slot":self.quote_slot,"observed_finalized_block_height":self.height,
            "event_rent_reclaim_automatic":false,"future_destination_fee_included":false});
        doc["simulation"] = self.simulation.clone();
        doc["financial_admission_authorized"] = json!(false);
        doc["destination_readiness_verified"] = json!(false);
        Ok(doc)
    }
}
fn pda(program: &str, seeds: &[&[u8]]) -> Result<String> {
    let key: [u8; 32] = solana_public(program)?
        .try_into()
        .map_err(|_| "CCTP program identity missing")?;
    Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(key))
        .map(|v| v.0.to_string())
        .ok_or("CCTP source PDA unavailable")
}
fn slot(value: &Value, minimum: u64) -> Result<u64> {
    value["context"]["slot"]
        .as_u64()
        .filter(|v| *v >= minimum && *v > 0)
        .ok_or("CCTP source observation context missing or stale")
}
fn reads(intent: &SolanaCctpBurnIntent) -> Result<Vec<String>> {
    let mint = solana_public(crate::balances::SOL_USDC)?;
    Ok(vec![
        SOL_MESSENGER.into(),
        pda(LOADER, &[&solana_public(SOL_MESSENGER)?])?,
        SOL_TRANSMITTER.into(),
        pda(LOADER, &[&solana_public(SOL_TRANSMITTER)?])?,
        solana_state::state_address()?,
        pda(SOL_MESSENGER, &[b"token_messenger"])?,
        pda(SOL_MESSENGER, &[b"remote_token_messenger", b"6"])?,
        pda(SOL_MESSENGER, &[b"token_minter"])?,
        pda(SOL_MESSENGER, &[b"local_token", &mint])?,
        crate::balances::SOL_USDC.into(),
        intent.source_token_account.clone(),
        intent.owner.clone(),
        pda(
            SOL_MESSENGER,
            &[b"denylist_account", &solana_public(&intent.owner)?],
        )?,
        intent.message_event_account.clone(),
    ])
}
struct Costs<'a> {
    quote: &'a Value,
    rent: &'a Value,
    simulation: &'a Value,
    height: &'a Value,
    now: u64,
}
fn finish(
    mut prepared: PreparedSolanaBurn,
    intent: &SolanaCctpBurnIntent,
    costs: Costs<'_>,
) -> Result<PreparedSolanaBurn> {
    prepared.validate(costs.now)?;
    let minimum = prepared.snapshot["slot"]
        .as_u64()
        .ok_or("CCTP snapshot missing")?;
    prepared.quote_slot = slot(costs.quote, minimum)?;
    prepared.fee = costs.quote["value"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= intent.network_fee_budget_lamports)
        .ok_or("CCTP exact message network fee unavailable or exceeds approved budget")?;
    prepared.rent = costs
        .rent
        .as_u64()
        .filter(|v| *v > 0 && *v <= intent.event_rent_budget_lamports)
        .ok_or("CCTP event rent unavailable or exceeds approved budget")?;
    let total = prepared
        .fee
        .checked_add(prepared.rent)
        .ok_or("CCTP source cost overflow")?;
    let balance = prepared.snapshot["payer_lamports_raw"]
        .as_str()
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or("CCTP payer balance missing")?;
    if balance < total {
        return Err("customer SOL does not cover exact CCTP fee and event rent");
    }
    prepared.height = costs
        .height
        .as_u64()
        .filter(|v| *v > 0 && *v < prepared.plan.last_valid_block_height)
        .ok_or("original CCTP source blockhash expired or height unavailable")?;
    let simulation_slot = slot(costs.simulation, prepared.quote_slot)?;
    let value = &costs.simulation["value"];
    if value.get("err") != Some(&Value::Null)
        || value
            .get("replacementBlockhash")
            .is_some_and(|v| !v.is_null())
    {
        return Err("exact original CCTP burn simulation failed or changed its blockhash");
    }
    let units = value["unitsConsumed"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= 200_000)
        .ok_or("CCTP burn exceeds its original default compute budget")?;
    prepared.simulation = json!({"slot":simulation_slot,"units_consumed":units,
        "unsigned_original_message":true,"signature_verified":false,
        "source_effects_committed":false,"independent_finality_certified":false,
        "response_sha256":crate::digest(&serde_json::to_vec(costs.simulation).map_err(|_| "CCTP simulation evidence encoding failed")?)});
    Ok(prepared)
}
fn simulation_params(plan: &SolanaCctpBurn, minimum: u64) -> Result<Value> {
    if minimum == 0 {
        return Err("CCTP simulation requires a nonzero observation slot");
    }
    let mut unsigned = vec![2];
    unsigned.extend([0; 128]);
    unsigned.extend(plan.message()?);
    Ok(
        json!([BASE64.encode(&unsigned),{"encoding":"base64","commitment":"finalized","minContextSlot":minimum,"sigVerify":false,"replaceRecentBlockhash":false}]),
    )
}
impl Alchemy {
    /// Genuine read-only source preflight. No secret signing material is read,
    /// no event account is created, and unsigned simulation never broadcasts.
    pub async fn prepare_solana_cctp_burn(
        &self,
        intent: &SolanaCctpBurnIntent,
    ) -> Result<PreparedSolanaBurn> {
        // Validate all customer intent before network IO. This placeholder is
        // replaced by the one real finalized blockhash, never signed/submitted.
        intent.plan(&json!({"value":{"blockhash":base58(&[1;32]),"lastValidBlockHeight":1}}))?;
        let addresses = reads(intent)?;
        self.verify_network(Network::SolanaDevnet).await?;
        let observed_at = epoch()?;
        let hash = self
            .read(
                Network::SolanaDevnet,
                "getLatestBlockhash",
                json!([{"commitment":"finalized"}]),
            )
            .await?;
        let minimum = slot(&hash, 1)?;
        let response = self.read(Network::SolanaDevnet,"getMultipleAccounts",json!([addresses,{"encoding":"base64","commitment":"finalized","minContextSlot":minimum}])).await?;
        let prepared = accounts::snapshot(intent, &hash, &response, observed_at)?;
        self.finish_solana_cctp_burn(intent, prepared, minimum, &response)
            .await
    }
    /// Recheck only the frozen original. Fresh state cannot renew its blockhash,
    /// customer signature, authorization window or approved native budgets.
    pub async fn recheck_solana_cctp_burn(
        &self,
        original: &SolanaCctpBurn,
        network_budget: u64,
        rent_budget: u64,
    ) -> Result<PreparedSolanaBurn> {
        let intent = SolanaCctpBurnIntent {
            owner: original.owner.clone(),
            source_token_account: original.source_token_account.clone(),
            message_event_account: original.message_event_account.clone(),
            base_mint_recipient: original.base_mint_recipient.clone(),
            base_destination_caller: original
                .base_destination_caller
                .clone()
                .ok_or("original customer destination caller required")?,
            amount_raw: original.amount_raw.clone(),
            max_protocol_fee_raw: original.max_protocol_fee_raw.clone(),
            network_fee_budget_lamports: network_budget,
            event_rent_budget_lamports: rent_budget,
        };
        intent.original(&original.recent_blockhash, original.last_valid_block_height)?;
        self.verify_network(Network::SolanaDevnet).await?;
        let observed_at = epoch()?;
        let minimum = self
            .read(
                Network::SolanaDevnet,
                "getSlot",
                json!([{"commitment":"finalized"}]),
            )
            .await?
            .as_u64()
            .filter(|v| *v > 0)
            .ok_or("fresh finalized source slot required")?;
        let response=self.read(Network::SolanaDevnet,"getMultipleAccounts",json!([reads(&intent)?,{"encoding":"base64","commitment":"finalized","minContextSlot":minimum}])).await?;
        let prepared = accounts::snapshot_original(
            &intent,
            original.clone(),
            minimum,
            &response,
            observed_at,
        )?;
        let prepared = self
            .finish_solana_cctp_burn(&intent, prepared, minimum, &response)
            .await?;
        if prepared.original_burn().message()? != original.message()? {
            return Err("original CCTP message changed during recheck");
        }
        Ok(prepared)
    }
    async fn finish_solana_cctp_burn(
        &self,
        intent: &SolanaCctpBurnIntent,
        prepared: PreparedSolanaBurn,
        minimum: u64,
        response: &Value,
    ) -> Result<PreparedSolanaBurn> {
        let message = prepared.plan.message()?;
        let quote = self.read(Network::SolanaDevnet,"getFeeForMessage",json!([BASE64.encode(&message),{"commitment":"finalized","minContextSlot":slot(response,minimum)?}])).await?;
        let rent = self
            .read(
                Network::SolanaDevnet,
                "getMinimumBalanceForRentExemption",
                json!([EVENT_BYTES,{"commitment":"finalized"}]),
            )
            .await?;
        // Fixed adapter-only method; intentionally absent from the general read
        // allowlist. No replacement hash or signature-verification claim.
        let simulation = self
            .rpc(
                Network::SolanaDevnet,
                "simulateTransaction",
                simulation_params(&prepared.plan, slot(&quote, minimum)?)?,
            )
            .await?;
        let height = self
            .read(
                Network::SolanaDevnet,
                "getBlockHeight",
                json!([{"commitment":"finalized","minContextSlot":slot(&simulation,minimum)?}]),
            )
            .await?;
        finish(
            prepared,
            intent,
            Costs {
                quote: &quote,
                rent: &rent,
                simulation: &simulation,
                height: &height,
                now: epoch()?,
            },
        )
    }
}
