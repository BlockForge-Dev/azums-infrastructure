//! Native Circle V2 message/attestation boundary. This never signs, burns or mints.
//! A matching source message is NOT source-chain inclusion or destination payment.
//! References: Circle MessageV2.sol, BurnMessageV2.sol and destination transmitters.
use super::usdc::quantity;
use super::*;
use crate::alchemy::Alchemy;
use serde_json::{Value, json};
use std::collections::BTreeSet;

mod archive;
mod base;
mod iris;
mod prepare_base;
mod prepare_destination;
mod prepare_solana;
mod solana_burn;
mod solana_burn_key;
mod solana_failures;
mod solana_mint;
pub use archive::{RecoveredSource, SourceArchive, SourceArchiveContext};
pub use prepare_base::PreparedBaseCall;
pub use prepare_destination::BaseCctpDestination;
pub use prepare_solana::{PreparedSolanaBurn, SolanaCctpBurnIntent};
pub use solana_burn_key::{BurnEventArchive, BurnEventContext, BurnEventKey, RetainedBurnEvent};

/// Checked original execution facts. No caller JSON can construct these proofs.
pub enum BaseCallObservation {
    Approval(ApprovalObservation),
    Burn(SourceBurn),
    Mint(DestinationMint),
    Failed(FailedExecution),
}
impl BaseCallObservation {
    pub(crate) fn fee_context(&self) -> Result<Value> {
        let (document, evidence, succeeded, purpose) = match self {
            Self::Approval(v) => (v.document(), v.document(), true, "approval"),
            Self::Burn(v) => (v.document(), v.evidence.clone(), true, "burn"),
            Self::Mint(v) => (v.document(), v.evidence.clone(), true, "mint"),
            Self::Failed(v) => (v.document(), v.document(), false, "failed_original"),
        };
        let position = evidence
            .get("block_number")
            .unwrap_or(&evidence["position"]);
        Ok(
            json!({"position":quantity(position)?,"block_hash":evidence["block_hash"],"execution_outcome":if succeeded{"succeeded"}else{"failed"},"network_fee":{"execution_raw":evidence["execution_fee_wei_raw"]},"purpose":purpose,"original_observation":document,"financial_parent_completion_created":false}),
        )
    }
}
pub enum SolanaCallObservation {
    Burn(SourceBurn),
    Mint(DestinationMint),
    Failed(FailedExecution),
}
pub struct ApprovalObservation {
    document: Value,
}
impl ApprovalObservation {
    pub fn document(&self) -> Value {
        self.document.clone()
    }
}
pub struct FailedExecution {
    document: Value,
}
impl FailedExecution {
    pub fn document(&self) -> Value {
        self.document.clone()
    }
}
mod solana_state;
pub use base::{BaseCctpBurn, BaseCctpCall, BaseCctpFees, RetainedBaseCall};
pub use iris::{AttestationState, Iris};
pub use solana_burn::SolanaCctpBurn;
pub use solana_mint::{RetainedSolanaMint, SolanaCctpMint};

/// Original finalized burn observation, never a destination credit. Only native
/// receipt adapters can construct it; callers cannot deserialize an Iris claim.
pub struct SourceBurn {
    message: MessageBytes,
    transaction_id: String,
    evidence: Value,
}
impl SourceBurn {
    pub fn message(&self) -> &MessageBytes {
        &self.message
    }
    pub fn transaction_id(&self) -> &str {
        &self.transaction_id
    }
    pub fn document(&self) -> Value {
        json!({"source_network":self.message.source,"destination_network":self.message.destination,"source_transaction_id":self.transaction_id,"emitted_message_sha256":crate::digest(self.message.bytes()),"source_burn_verified":true,"destination_mint_verified":false,"completed_financial_operation":false,"independent_finality_certified":false,"evidence":self.evidence})
    }
}

/// Destination facts from the exact original mint transaction and consumed
/// nonce. This cannot be deserialized from a callback or browser redirect.
pub struct DestinationMint {
    message: MessageBytes,
    transaction_id: String,
    evidence: Value,
}
impl DestinationMint {
    pub fn document(&self) -> Value {
        json!({"destination_network":self.message.destination,"destination_transaction_id":self.transaction_id,"message_sha256":crate::digest(self.message.bytes()),"nonce":format!("0x{}",hex(&self.message.raw[12..44])),"net_amount_raw":self.message.net_amount_raw().ok(),"destination_mint_verified":true,"source_burn_verified":false,"ledger_credit_created":false,"billing_operation_created":false,"independent_finality_certified":false,"evidence":self.evidence})
    }
    /// Both observations must match the same immutable principal, route,
    /// recipient and sender. The financial engine must accept the parent once;
    /// internal approval, burn, attestation and mint are not separate payments.
    pub fn bind_source(&self, source: &SourceBurn) -> Result<Value> {
        self.message.bind_source(source.message())?;
        Ok(
            json!({"asset":"USDC","decimals":6,"source_burn":source.document(),"destination_mint":self.document(),"amount_raw":source.message.amount_raw()?,"net_amount_raw":self.message.net_amount_raw()?,"protocol_fee_raw":uint64_word(&self.message.raw[312..344])?.to_string(),"native_workflow_settlement_observed":true,"completed_parent_operations":1,"independent_finality_certified":false,"ledger_credit_created":false,"billing_operation_created":false}),
        )
    }
}

pub const BASE_TRANSMITTER: &str = "0xE737e5cEBEEBa77EFE34D4aa090756590b1CE275";
pub const BASE_MESSENGER: &str = "0x8FE6B999Dc680CcFDD5Bf7EB0974218be2542DAA";
pub const SOL_TRANSMITTER: &str = "CCTPV2Sm4AdWt5296sk4P66VBZ7bEhcARwFaaS9YPbeC";
pub const SOL_MESSENGER: &str = "CCTPV2vPZJS2u2BBsUoscuikbYjnpFmbFsvVuJdgUMQe";
const LENGTH: usize = 376;
const FINALIZED: u32 = 2000;

fn epoch() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "CCTP observation clock unavailable")?
        .as_secs())
}
fn domain(network: Network) -> u32 {
    match network {
        Network::SolanaDevnet => 5,
        Network::BaseSepolia => 6,
    }
}
fn messenger(network: Network) -> Result<Vec<u8>> {
    match network {
        Network::SolanaDevnet => solana_public(SOL_MESSENGER),
        Network::BaseSepolia => {
            let mut bytes = vec![0; 12];
            bytes.extend(evm_address(BASE_MESSENGER)?);
            Ok(bytes)
        }
    }
}
fn be_u32(bytes: &[u8], offset: usize) -> Result<u32> {
    Ok(u32::from_be_bytes(
        bytes
            .get(offset..offset + 4)
            .ok_or("CCTP field missing")?
            .try_into()
            .map_err(|_| "CCTP u32 missing")?,
    ))
}
fn uint64_word(bytes: &[u8]) -> Result<u64> {
    if bytes.len() != 32 || bytes[..24].iter().any(|v| *v != 0) {
        return Err("CCTP amount exceeds the supported Solana integer range");
    }
    Ok(u64::from_be_bytes(
        bytes[24..].try_into().map_err(|_| "CCTP integer missing")?,
    ))
}
fn zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|v| *v == 0)
}

/// Parsed public bytes only. No Deserialize or financial authorization authority.
#[derive(Clone)]
pub struct MessageBytes {
    raw: Vec<u8>,
    source: Network,
    destination: Network,
}
impl MessageBytes {
    /// Initially only finalized, hook-free USDC between the two real test networks.
    /// Version values are preserved and later compared with trusted chain state.
    pub fn parse(raw: &[u8]) -> Result<Self> {
        if raw.len() != LENGTH {
            return Err("exact hook-free CCTP V2 message required");
        }
        let (source, destination) = match (be_u32(raw, 4)?, be_u32(raw, 8)?) {
            (5, 6) => (Network::SolanaDevnet, Network::BaseSepolia),
            (6, 5) => (Network::BaseSepolia, Network::SolanaDevnet),
            _ => return Err("CCTP route is not Solana Devnet and Base Sepolia"),
        };
        if raw[44..76] != messenger(source)?
            || raw[76..108] != messenger(destination)?
            || be_u32(raw, 140)? != FINALIZED
            || !zero(&raw[344..376])
        {
            return Err("official finalized-only CCTP route required");
        }
        let token = match source {
            Network::SolanaDevnet => solana_public(crate::balances::SOL_USDC)?,
            Network::BaseSepolia => {
                let mut v = vec![0; 12];
                v.extend(evm_address(crate::balances::BASE_USDC)?);
                v
            }
        };
        let amount = uint64_word(&raw[216..248])?;
        let maximum = uint64_word(&raw[280..312])?;
        let fee = uint64_word(&raw[312..344])?;
        if raw[152..184] != token
            || amount == 0
            || amount > 100_000_000
            || maximum >= amount
            || fee > maximum
            || zero(&raw[184..216])
            || zero(&raw[248..280])
            || (destination == Network::BaseSepolia && !zero(&raw[184..196]))
            || (source == Network::BaseSepolia && !zero(&raw[248..260]))
        {
            return Err("exact supported USDC identities and finite CCTP amounts required");
        }
        if !zero(&raw[108..140]) && destination == Network::BaseSepolia && !zero(&raw[108..120]) {
            return Err("destination caller is not a canonical Base address");
        }
        Ok(Self {
            raw: raw.into(),
            source,
            destination,
        })
    }
    pub fn bytes(&self) -> &[u8] {
        &self.raw
    }
    pub fn source_network(&self) -> Network {
        self.source
    }
    pub fn destination_network(&self) -> Network {
        self.destination
    }
    pub fn amount_raw(&self) -> Result<String> {
        Ok(uint64_word(&self.raw[216..248])?.to_string())
    }
    pub fn net_amount_raw(&self) -> Result<String> {
        Ok((uint64_word(&self.raw[216..248])? - uint64_word(&self.raw[312..344])?).to_string())
    }
    /// Iris assigns the nonce and executed finality/fee. Those fields cannot make
    /// another amount, recipient, token, caller or route match an original burn.
    pub fn bind_source(&self, emitted: &MessageBytes) -> Result<BoundMessage> {
        if !zero(&emitted.raw[12..44])
            || !zero(&emitted.raw[144..148])
            || !zero(&emitted.raw[312..376])
            || zero(&self.raw[12..44])
            || be_u32(&self.raw, 144)? < FINALIZED
            || self.raw[..12] != emitted.raw[..12]
            || self.raw[44..144] != emitted.raw[44..144]
            || self.raw[148..312] != emitted.raw[148..312]
        {
            return Err("attested message differs from its original emitted message");
        }
        Ok(BoundMessage {
            message: self.clone(),
            emitted_sha256: crate::digest(emitted.bytes()),
        })
    }
}
/// Byte binding only. The caller must retain actual source-transaction inclusion.
pub struct BoundMessage {
    message: MessageBytes,
    emitted_sha256: String,
}

/// Constructed only by genuine fixed-route, network-verified RPC observations.
/// An Iris response or customer JSON cannot supply a trusted signer set.
pub struct Attesters {
    network: Network,
    version: u32,
    threshold: usize,
    keys: BTreeSet<Vec<u8>>,
    observed_at: u64,
    evidence: Value,
}
impl Attesters {
    pub fn document(&self) -> Value {
        self.evidence.clone()
    }
    pub fn verify(
        &self,
        bound: &BoundMessage,
        attestation: &[u8],
        now: u64,
    ) -> Result<VerifiedAttestation> {
        if self.observed_at > now
            || now - self.observed_at > 60
            || bound.message.destination != self.network
            || be_u32(bound.message.bytes(), 0)? != self.version
            || self.threshold == 0
            || self.threshold > self.keys.len()
            || attestation.len()
                != self
                    .threshold
                    .checked_mul(65)
                    .ok_or("attestation bound overflow")?
        {
            return Err(
                "current destination CCTP attester state and exact signature count required",
            );
        }
        let hash = keccak(bound.message.bytes());
        let mut last = vec![0; 20];
        let secp = Secp256k1::verification_only();
        for sig in attestation.chunks_exact(65) {
            let limit = if self.network == Network::SolanaDevnet {
                30
            } else {
                28
            };
            if !(27..=limit).contains(&sig[64]) {
                return Err("CCTP signature recovery identifier differs from destination protocol");
            }
            let rid = RecoveryId::try_from(i32::from(sig[64] - 27))
                .map_err(|_| "CCTP recovery identifier invalid")?;
            let recoverable = RecoverableSignature::from_compact(&sig[..64], rid)
                .map_err(|_| "CCTP signature invalid")?;
            let standard = recoverable.to_standard();
            let mut normalized = standard;
            normalized.normalize_s();
            if normalized != standard {
                return Err("CCTP high-s signature rejected");
            }
            let key = secp
                .recover_ecdsa(Message::from_digest(hash), &recoverable)
                .map_err(|_| "CCTP attester recovery failed")?;
            let point = key.serialize_uncompressed();
            let address = keccak(&point[1..])[12..].to_vec();
            if address <= last || !self.keys.contains(&address) {
                return Err("CCTP attester is disabled, duplicated or out of order");
            }
            last = address;
        }
        Ok(VerifiedAttestation {
            message: bound.message.clone(),
            attestation: attestation.into(),
            emitted_sha256: bound.emitted_sha256.clone(),
            destination_snapshot: self.evidence.clone(),
        })
    }
}
/// Cryptographic attestation validity, NOT a burn, mint, ledger credit or dispatch.
pub struct VerifiedAttestation {
    message: MessageBytes,
    attestation: Vec<u8>,
    emitted_sha256: String,
    destination_snapshot: Value,
}
impl VerifiedAttestation {
    pub fn message(&self) -> &[u8] {
        self.message.bytes()
    }
    pub fn attestation(&self) -> &[u8] {
        &self.attestation
    }
    pub fn document(&self) -> Value {
        json!({"network":self.message.destination,"message_sha256":crate::digest(self.message()),"emitted_message_sha256":self.emitted_sha256,"attestation_sha256":crate::digest(self.attestation()),"destination_attesters":self.destination_snapshot,"source_burn_verified":false,"destination_mint_verified":false,"financial_execution_authorized":false,"independent_finality_certified":false})
    }
}

fn rpc_word(value: &Value) -> Result<Vec<u8>> {
    let bytes = unhex(value.as_str().ok_or("CCTP contract result missing")?)?;
    if bytes.len() != 32 {
        return Err("one exact CCTP ABI word required");
    }
    Ok(bytes)
}
fn word32(value: &Value) -> Result<u32> {
    let bytes = rpc_word(value)?;
    if !zero(&bytes[..28]) {
        return Err("CCTP configuration integer exceeds its bound");
    }
    be_u32(&bytes, 28)
}
fn call_data(name: &str, index: Option<u32>) -> String {
    let mut bytes = keccak(name.as_bytes())[..4].to_vec();
    if let Some(n) = index {
        bytes.extend([0; 28]);
        bytes.extend(n.to_be_bytes());
    }
    format!("0x{}", hex(&bytes))
}
impl Alchemy {
    /// Destination attesters on the genuine Base Sepolia V2 transmitter. All
    /// reads bind one finalized block; a changed block hash rejects the snapshot.
    pub async fn base_cctp_attesters(&self) -> Result<Attesters> {
        self.verify_network(Network::BaseSepolia).await?;
        let observed_at = epoch()?;
        let block = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!(["finalized", false]),
            )
            .await?;
        let number = block["number"]
            .as_str()
            .ok_or("finalized CCTP block missing")?;
        let hash = block["hash"]
            .as_str()
            .ok_or("finalized CCTP block hash missing")?;
        if unhex(hash)?.len() != 32 || quantity(&block["number"])? == 0 {
            return Err("exact finalized CCTP block identity required");
        }
        let code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([BASE_TRANSMITTER, number]),
            )
            .await?;
        let code = unhex(code.as_str().ok_or("CCTP transmitter code missing")?)?;
        if code.is_empty() {
            return Err("deployed CCTP V2 transmitter required");
        }
        let mut values = Vec::new();
        for name in [
            "localDomain()",
            "version()",
            "paused()",
            "signatureThreshold()",
            "getNumEnabledAttesters()",
        ] {
            values.push(
                self.read(
                    Network::BaseSepolia,
                    "eth_call",
                    json!([{"to":BASE_TRANSMITTER,"data":call_data(name,None)},number]),
                )
                .await?,
            );
        }
        if word32(&values[0])? != domain(Network::BaseSepolia) || word32(&values[2])? != 0 {
            return Err("CCTP destination is paused or has a different domain");
        }
        let version = word32(&values[1])?;
        let threshold = word32(&values[3])? as usize;
        let count = word32(&values[4])?;
        if !(1..=16).contains(&count) || threshold == 0 || threshold > count as usize {
            return Err("finite valid destination CCTP attester quorum required");
        }
        let mut keys = BTreeSet::new();
        for i in 0..count {
            let value=self.read(Network::BaseSepolia,"eth_call",json!([{"to":BASE_TRANSMITTER,"data":call_data("getEnabledAttester(uint256)",Some(i))},number])).await?;
            let key = rpc_word(&value)?;
            if !zero(&key[..12]) || zero(&key[12..]) || !keys.insert(key[12..].to_vec()) {
                return Err("distinct nonzero destination CCTP attesters required");
            }
        }
        let again = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        if again["hash"] != hash
            || again["number"] != number
            || epoch()?.saturating_sub(observed_at) > 60
        {
            return Err("CCTP destination observation changed or expired");
        }
        let evidence = json!({"network":"base_sepolia","transmitter":BASE_TRANSMITTER,"block_number":number,"block_hash":hash,"code_sha256":crate::digest(&code),"version":version,"threshold":threshold,"enabled_attesters":keys.iter().map(|k|format!("0x{}",hex(k))).collect::<Vec<_>>(),"observed_at_epoch":observed_at,"basis":"single_provider_finalized_block_bound_state","independent_finality_certified":false});
        Ok(Attesters {
            network: Network::BaseSepolia,
            version,
            threshold,
            keys,
            observed_at,
            evidence,
        })
    }
}

#[cfg(test)]
mod tests;
