//! Exact staging USDC messages and public signature checks, never authorization.
//!
//! These codecs do not grant spendability, debit the ledger, sign, submit, or
//! create a destination token account. Customer consent, risk/billing admission,
//! durable dispatch and final receipt acceptance belong to the financial engine.
use super::*;
use crate::{
    alchemy::Alchemy,
    balances::{BASE_USDC, SOL_USDC},
};
use serde_json::{Value, json};

mod receipts;
pub use receipts::UsdcObservation;
#[cfg(test)]
mod tests;

const CHAIN: u64 = 84532;
const DECIMALS: u8 = 6;
// A staging encoder ceiling, not an entitlement or permission to spend.
const MAX_RAW: u64 = 100_000_000;

fn units(raw: &str) -> Result<u64> {
    let n = raw
        .parse::<u64>()
        .map_err(|_| "exact raw USDC units required")?;
    if n == 0 || n > MAX_RAW || n.to_string() != raw {
        return Err("positive canonical USDC amount within staging ceiling required");
    }
    Ok(n)
}
fn quantity(value: &Value) -> Result<u64> {
    let raw = value.as_str().ok_or("exact RPC quantity missing")?;
    let hex = raw
        .strip_prefix("0x")
        .ok_or("canonical RPC quantity required")?;
    if hex.is_empty()
        || hex.len() > 16
        || hex.len() > 1 && hex.starts_with('0')
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("canonical bounded RPC quantity required");
    }
    u64::from_str_radix(hex, 16).map_err(|_| "RPC quantity overflow")
}
fn word(value: &str) -> Result<String> {
    let value = value
        .strip_prefix("0x")
        .ok_or("RPC scalar prefix missing")?;
    if value.is_empty() || value.len() > 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bounded signature scalar required");
    }
    Ok(format!("{value:0>64}"))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseUsdcTransfer {
    pub sender: String,
    pub recipient: String,
    pub amount_raw: String,
    pub nonce: u64,
    pub gas_price_wei: String,
    pub gas_limit: u64,
}
impl BaseUsdcTransfer {
    pub fn calldata(&self) -> Result<Vec<u8>> {
        let sender = evm_address(&self.sender)?;
        let recipient = evm_address(&self.recipient)?;
        let contract = evm_address(BASE_USDC)?;
        if sender == recipient || sender == contract || recipient == contract {
            return Err("distinct customer addresses required for USDC transfer");
        }
        let amount = units(&self.amount_raw)?;
        let mut data = unhex("a9059cbb")?;
        data.extend([0; 12]);
        data.extend(recipient);
        data.extend([0; 24]);
        data.extend(amount.to_be_bytes());
        Ok(data)
    }
    fn fields(&self) -> Result<Vec<Vec<u8>>> {
        if !(50_000..=200_000).contains(&self.gas_limit) {
            return Err("USDC staging gas limit out of bounds");
        }
        Ok(vec![
            rlp_integer(self.nonce),
            rlp_integer(integer(&self.gas_price_wei, 1_000_000_000_000)?),
            rlp_integer(self.gas_limit),
            rlp_bytes(&evm_address(BASE_USDC)?),
            rlp_integer(0),
            rlp_bytes(&self.calldata()?),
        ])
    }
    pub fn unsigned(&self) -> Result<Vec<u8>> {
        let mut fields = self.fields()?;
        fields.extend([rlp_integer(CHAIN), rlp_bytes(&[]), rlp_bytes(&[])]);
        Ok(rlp_list(fields))
    }
    pub fn verify_signature(&self, r: &str, s: &str, v: u8) -> Result<VerifiedTransaction> {
        verify_base_signature(&self.sender, CHAIN, self.fields()?, r, s, v)
    }
    pub fn description(&self) -> Result<Value> {
        self.unsigned()?;
        Ok(
            json!({"network":"base_sepolia","chain_id":CHAIN,"asset":"USDC",
            "token_identifier":BASE_USDC,"decimals":DECIMALS,"sender":self.sender,
            "recipient":self.recipient,"amount_raw":self.amount_raw,"nonce":self.nonce,
            "gas_price_wei":self.gas_price_wei,"gas_limit":self.gas_limit,
            "native_value_raw":"0","signing_authorization_granted":false}),
        )
    }
}

/// A read of one existing token account. Construction is restricted to this
/// adapter after RPC network verification; it is not a transferable authority.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenAccount {
    address: String,
    owner: String,
    amount: u64,
    slot: u64,
}
impl TokenAccount {
    fn parse(address: &str, owner: &str, response: &Value, min_slot: u64) -> Result<Self> {
        solana_public(address)?;
        solana_public(owner)?;
        let slot = response["context"]["slot"]
            .as_u64()
            .filter(|n| *n >= min_slot && *n > 0)
            .ok_or("token account observation slot unavailable or stale")?;
        let account = &response["value"];
        let info = &account["data"]["parsed"]["info"];
        if account["owner"] != azums_solana::TOKEN_PROGRAM
            || account["executable"] != false
            || account["data"]["program"] != "spl-token"
            || account["data"]["parsed"]["type"] != "account"
            || info["owner"] != owner
            || info["mint"] != SOL_USDC
            || info["state"] != "initialized"
            || info["isNative"] != false
            || info["tokenAmount"]["decimals"].as_u64() != Some(u64::from(DECIMALS))
            || info.get("delegate").is_some_and(|v| !v.is_null())
            || info.get("closeAuthority").is_some_and(|v| !v.is_null())
        {
            return Err("existing undelegated customer USDC token account required");
        }
        let raw = info["tokenAmount"]["amount"]
            .as_str()
            .ok_or("raw token units missing")?;
        let amount = raw
            .parse::<u64>()
            .map_err(|_| "token account units overflow")?;
        if amount.to_string() != raw {
            return Err("canonical token account units required");
        }
        Ok(Self {
            address: address.into(),
            owner: owner.into(),
            amount,
            slot,
        })
    }
}

/// One legacy TransferChecked instruction between two genuine existing accounts.
/// No ATA derivation, account creation, delegation or native-value transfer.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolanaUsdcTransfer {
    source: TokenAccount,
    destination: TokenAccount,
    amount_raw: String,
    recent_blockhash: String,
    last_valid_block_height: u64,
}
impl SolanaUsdcTransfer {
    pub fn message(&self) -> Result<Vec<u8>> {
        let amount = units(&self.amount_raw)?;
        if self.last_valid_block_height == 0
            || self.source.amount < amount
            || self.destination.amount.checked_add(amount).is_none()
            || self.source.owner == self.destination.owner
        {
            return Err("distinct funded source and existing destination required");
        }
        let accounts = [
            &self.source.owner,
            &self.source.address,
            &self.destination.address,
            SOL_USDC,
            azums_solana::TOKEN_PROGRAM,
        ];
        let mut unique = std::collections::BTreeSet::new();
        let mut message = vec![1, 0, 2, 5];
        for account in accounts {
            let public = solana_public(account)?;
            if !unique.insert(public.clone()) {
                return Err("USDC instruction account identities collide");
            }
            message.extend(public);
        }
        message.extend(azums_solana::base58(&self.recent_blockhash, 32)?);
        // One instruction, program index 4, source/mint/destination/authority,
        // ten bytes of TransferChecked data: discriminator, u64 LE, decimals.
        message.extend([1, 4, 4, 1, 3, 2, 0, 10, 12]);
        message.extend(amount.to_le_bytes());
        message.push(DECIMALS);
        Ok(message)
    }
    pub fn verify_signature(&self, raw: &[u8]) -> Result<VerifiedTransaction> {
        let message = self.message()?;
        if raw.len() != 64 {
            return Err("one customer Solana signature required");
        }
        UnparsedPublicKey::new(&signature::ED25519, solana_public(&self.source.owner)?)
            .verify(&message, raw)
            .map_err(|_| "customer signature differs from exact USDC message")?;
        let mut bytes = vec![1];
        bytes.extend(raw);
        bytes.extend(message);
        Ok(VerifiedTransaction {
            network: Network::SolanaDevnet,
            encoded: BASE64.encode(&bytes),
            id: base58(raw),
            bytes,
        })
    }
    pub fn description(&self) -> Result<Value> {
        self.message()?;
        Ok(
            json!({"network":"solana_devnet","asset":"USDC","token_identifier":SOL_USDC,
            "decimals":DECIMALS,"sender":self.source.owner,"recipient":self.destination.owner,
            "source_token_account":self.source.address,"destination_token_account":self.destination.address,
            "source_balance_raw":self.source.amount.to_string(),
            "amount_raw":self.amount_raw,"recent_blockhash":self.recent_blockhash,
            "last_valid_block_height":self.last_valid_block_height,
            "source_observation_slot":self.source.slot,"destination_observation_slot":self.destination.slot,
            "token_accounts_created":false,"signing_authorization_granted":false}),
        )
    }
}

impl Alchemy {
    /// Read-only preparation. A caller must reserve the nonce and admit the
    /// financial intent atomically before requesting a customer signature.
    pub async fn prepare_base_usdc(
        &self,
        sender: &str,
        recipient: &str,
        amount_raw: &str,
    ) -> Result<BaseUsdcTransfer> {
        let mut plan = BaseUsdcTransfer {
            sender: sender.into(),
            recipient: recipient.into(),
            amount_raw: amount_raw.into(),
            nonce: 0,
            gas_price_wei: "1".into(),
            gas_limit: 100_000,
        };
        let calldata = format!("0x{}", hex(&plan.calldata()?));
        let network = Network::BaseSepolia;
        self.verify_network(network).await?;
        let decimals = self
            .read(
                network,
                "eth_call",
                json!([{"to":BASE_USDC,"data":"0x313ce567"},"finalized"]),
            )
            .await?;
        if crate::balances::decimal(
            &azums_base::raw_from_hex(decimals.as_str().ok_or("token decimals missing")?)?,
            0,
        )? != "6"
        {
            return Err("USDC decimals mismatch");
        }
        plan.nonce = quantity(
            &self
                .read(
                    network,
                    "eth_getTransactionCount",
                    json!([sender, "pending"]),
                )
                .await?,
        )?;
        plan.gas_price_wei =
            quantity(&self.read(network, "eth_gasPrice", json!([])).await?)?.to_string();
        let gas = quantity(
            &self
                .read(
                    network,
                    "eth_estimateGas",
                    json!([{"from":sender,"to":BASE_USDC,"value":"0x0","data":calldata}]),
                )
                .await?,
        )?;
        plan.gas_limit = gas
            .checked_add(gas.div_ceil(5))
            .ok_or("gas bound overflow")?
            .max(50_000);
        plan.unsigned()?;
        Ok(plan)
    }
    /// Existing token accounts must already be supplied by genuine account
    /// discovery. Missing accounts fail; no guessed or sample destination.
    pub async fn prepare_solana_usdc(
        &self,
        owner: &str,
        recipient: &str,
        source: &str,
        destination: &str,
        amount_raw: &str,
    ) -> Result<SolanaUsdcTransfer> {
        units(amount_raw)?;
        for value in [owner, recipient, source, destination] {
            solana_public(value)?;
        }
        let network = Network::SolanaDevnet;
        self.verify_network(network).await?;
        let hash = self
            .read(
                network,
                "getLatestBlockhash",
                json!([{"commitment":"finalized"}]),
            )
            .await?;
        let slot = hash["context"]["slot"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or("blockhash context missing")?;
        let recent_blockhash = hash["value"]["blockhash"]
            .as_str()
            .ok_or("blockhash missing")?
            .into();
        let last_valid_block_height = hash["value"]["lastValidBlockHeight"]
            .as_u64()
            .ok_or("blockhash validity missing")?;
        let mut proofs = Vec::new();
        for (account, customer) in [(source, owner), (destination, recipient)] {
            let read = self.read(network,"getAccountInfo",json!([account,{"encoding":"jsonParsed","commitment":"finalized","minContextSlot":slot}])).await?;
            proofs.push(TokenAccount::parse(account, customer, &read, slot)?);
        }
        let destination = proofs.pop().ok_or("destination observation missing")?;
        let source = proofs.pop().ok_or("source observation missing")?;
        let plan = SolanaUsdcTransfer {
            source,
            destination,
            amount_raw: amount_raw.into(),
            recent_blockhash,
            last_valid_block_height,
        };
        plan.message()?;
        Ok(plan)
    }
}
