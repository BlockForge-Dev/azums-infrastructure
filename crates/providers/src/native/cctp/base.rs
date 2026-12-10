//! Exact customer-signed Base Sepolia CCTP calls. No generic contract execution.
use super::*;
mod receipts;
mod retained;
pub use retained::RetainedBaseCall;

const CHAIN: u64 = 84532;
/// Network estimates and current customer policy must be checked by admission.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseCctpFees {
    pub nonce: u64,
    pub gas_price_wei: String,
    pub gas_limit: u64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseCctpBurn {
    pub sender: String,
    /// An existing destination USDC token account, never its Solana owner.
    pub solana_token_account: String,
    pub solana_destination_caller: Option<String>,
    pub amount_raw: String,
    pub max_protocol_fee_raw: String,
    pub fees: BaseCctpFees,
}
#[derive(Clone)]
enum Purpose {
    Approval {
        amount: u64,
    },
    Burn(BaseCctpBurn),
    Mint {
        message: MessageBytes,
        attestation: Vec<u8>,
    },
}
/// Fixed contract/call, exact zero native value, original nonce and signature.
/// Signature validity alone grants no customer authorization or dispatch right.
pub struct BaseCctpCall {
    sender: String,
    fees: BaseCctpFees,
    purpose: Purpose,
}
pub(super) fn uint_word(n: u64) -> Vec<u8> {
    let mut result = vec![0; 24];
    result.extend(n.to_be_bytes());
    result
}
pub(super) fn address_word(address: &str) -> Result<Vec<u8>> {
    let mut word = vec![0; 12];
    word.extend(evm_address(address)?);
    Ok(word)
}
pub(super) fn exact_units(raw: &str, allow_zero: bool) -> Result<u64> {
    let n = raw
        .parse::<u64>()
        .map_err(|_| "exact CCTP integer required")?;
    if n.to_string() != raw || n > 100_000_000 || !allow_zero && n == 0 {
        return Err("canonical finite CCTP units required");
    }
    Ok(n)
}
fn dynamic_bytes(raw: &[u8]) -> Vec<u8> {
    let mut result = uint_word(raw.len() as u64);
    result.extend(raw);
    result.resize(32 + raw.len().div_ceil(32) * 32, 0);
    result
}
impl BaseCctpBurn {
    pub fn call(&self) -> Result<BaseCctpCall> {
        evm_address(&self.sender)?;
        solana_public(&self.solana_token_account)?;
        if let Some(caller) = &self.solana_destination_caller {
            solana_public(caller)?;
        }
        if exact_units(&self.max_protocol_fee_raw, true)? >= exact_units(&self.amount_raw, false)? {
            return Err("CCTP maximum protocol fee must be smaller than principal");
        }
        let result = BaseCctpCall {
            sender: self.sender.clone(),
            fees: self.fees.clone(),
            purpose: Purpose::Burn(self.clone()),
        };
        result.fields()?;
        Ok(result)
    }
    fn bind_message(&self, raw: &[u8]) -> Result<MessageBytes> {
        let message = MessageBytes::parse(raw)?;
        let expected_caller = match &self.solana_destination_caller {
            Some(v) => solana_public(v)?,
            None => vec![0; 32],
        };
        if message.source != Network::BaseSepolia
            || message.raw[184..216] != solana_public(&self.solana_token_account)?
            || message.raw[248..280] != address_word(&self.sender)?
            || message.raw[108..140] != expected_caller
            || uint64_word(&message.raw[216..248])? != exact_units(&self.amount_raw, false)?
            || uint64_word(&message.raw[280..312])?
                != exact_units(&self.max_protocol_fee_raw, true)?
            || !zero(&message.raw[12..44])
            || !zero(&message.raw[144..148])
            || !zero(&message.raw[312..376])
        {
            return Err("emitted CCTP message differs from the exact original burn");
        }
        Ok(message)
    }
}
impl BaseCctpCall {
    pub fn sender_address(&self) -> &str {
        &self.sender
    }
    pub(super) fn with_fee_terms(mut self, fees: BaseCctpFees) -> Result<Self> {
        self.fees = fees;
        self.unsigned()?;
        Ok(self)
    }
    pub fn fee_terms(&self) -> &BaseCctpFees {
        &self.fees
    }
    /// Finite exact allowance; zero explicitly revokes it. Never unlimited.
    pub fn approval(sender: &str, amount_raw: &str, fees: BaseCctpFees) -> Result<Self> {
        let result = Self {
            sender: sender.into(),
            fees,
            purpose: Purpose::Approval {
                amount: exact_units(amount_raw, true)?,
            },
        };
        result.fields()?;
        Ok(result)
    }
    /// Requires a cryptographically checked destination attestation. Source
    /// inclusion, current nonce and policy checks still belong to the engine.
    pub fn mint(sender: &str, verified: &VerifiedAttestation, fees: BaseCctpFees) -> Result<Self> {
        if verified.message.destination != Network::BaseSepolia {
            return Err("Base mint requires a Base-destination attestation");
        }
        let caller = address_word(sender)?;
        if !zero(&verified.message.raw[108..140]) && verified.message.raw[108..140] != caller {
            return Err("customer mint signer differs from the bound destination caller");
        }
        let result = Self {
            sender: sender.into(),
            fees,
            purpose: Purpose::Mint {
                message: verified.message.clone(),
                attestation: verified.attestation.clone(),
            },
        };
        result.fields()?;
        Ok(result)
    }
    pub fn target(&self) -> &'static str {
        match self.purpose {
            Purpose::Approval { .. } => crate::balances::BASE_USDC,
            Purpose::Burn(_) => BASE_MESSENGER,
            Purpose::Mint { .. } => BASE_TRANSMITTER,
        }
    }
    pub fn calldata(&self) -> Result<Vec<u8>> {
        let mut bytes = match &self.purpose {
            Purpose::Approval { .. } => keccak(b"approve(address,uint256)")[..4].to_vec(),
            Purpose::Burn(_) => {
                keccak(b"depositForBurn(uint256,uint32,bytes32,address,bytes32,uint256,uint32)")
                    [..4]
                    .to_vec()
            }
            Purpose::Mint { .. } => keccak(b"receiveMessage(bytes,bytes)")[..4].to_vec(),
        };
        match &self.purpose {
            Purpose::Approval { amount } => {
                bytes.extend(address_word(BASE_MESSENGER)?);
                bytes.extend(uint_word(*amount));
            }
            Purpose::Burn(burn) => {
                bytes.extend(uint_word(exact_units(&burn.amount_raw, false)?));
                bytes.extend(uint_word(5));
                bytes.extend(solana_public(&burn.solana_token_account)?);
                bytes.extend(address_word(crate::balances::BASE_USDC)?);
                bytes.extend(match &burn.solana_destination_caller {
                    Some(v) => solana_public(v)?,
                    None => vec![0; 32],
                });
                bytes.extend(uint_word(exact_units(&burn.max_protocol_fee_raw, true)?));
                bytes.extend(uint_word(2000));
            }
            Purpose::Mint {
                message,
                attestation,
            } => {
                let body = dynamic_bytes(message.bytes());
                bytes.extend(uint_word(64));
                bytes.extend(uint_word(64 + body.len() as u64));
                bytes.extend(body);
                bytes.extend(dynamic_bytes(attestation));
            }
        }
        Ok(bytes)
    }
    fn fields(&self) -> Result<Vec<Vec<u8>>> {
        evm_address(&self.sender)?;
        if !(21_000..=2_000_000).contains(&self.fees.gas_limit) {
            return Err("bounded CCTP gas limit required");
        }
        Ok(vec![
            rlp_integer(self.fees.nonce),
            rlp_integer(integer(&self.fees.gas_price_wei, 1_000_000_000_000)?),
            rlp_integer(self.fees.gas_limit),
            rlp_bytes(&evm_address(self.target())?),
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
    pub fn document(&self) -> Result<Value> {
        let mut d = json!({"network":"base_sepolia","chain_id":CHAIN,"sender":self.sender,"target":self.target(),"calldata_sha256":crate::digest(&self.calldata()?),"unsigned_sha256":crate::digest(&self.unsigned()?),"native_value_raw":"0","nonce":self.fees.nonce,"gas_price_wei":self.fees.gas_price_wei,"gas_limit":self.fees.gas_limit,"stage":match self.purpose{Purpose::Approval{..}=>"allowance",Purpose::Burn(_)=>"burn",Purpose::Mint{..}=>"mint"},"source_burn_verified":false,"destination_mint_verified":false,"signing_authorization_granted":false,"financial_execution_authorized":false,"asset":"USDC","decimals":6});
        match &self.purpose {
            Purpose::Approval { amount } => {
                d["recipient"] = json!(BASE_MESSENGER);
                d["amount_raw"] = json!("0");
                d["allowance_raw"] = json!(amount.to_string());
            }
            Purpose::Burn(burn) => {
                d["recipient"] = json!(burn.solana_token_account);
                d["amount_raw"] = json!(burn.amount_raw);
                d["gross_amount_raw"] = json!(burn.amount_raw);
                d["max_protocol_fee_raw"] = json!(burn.max_protocol_fee_raw);
            }
            Purpose::Mint { message, .. } => {
                d["recipient"] = json!(format!("0x{}", hex(&message.raw[196..216])));
                d["amount_raw"] = json!(message.net_amount_raw()?);
                d["gross_amount_raw"] = json!(message.amount_raw()?);
                d["max_protocol_fee_raw"] = json!(uint64_word(&message.raw[280..312])?.to_string());
                d["protocol_fee_raw"] = json!(uint64_word(&message.raw[312..344])?.to_string());
                d["message_sha256"] = json!(crate::digest(message.bytes()));
            }
        }
        Ok(d)
    }
}

#[cfg(test)]
mod tests;
