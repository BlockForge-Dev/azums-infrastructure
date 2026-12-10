//! Native testnet encoding and public signature verification; no customer private keys.
use crate::{Network, Result};
use data_encoding::{BASE64, HEXLOWER};
use ring::signature::{self, UnparsedPublicKey};
use secp256k1::{
    Message, PublicKey, Secp256k1,
    ecdsa::{RecoverableSignature, RecoveryId},
};
use serde::{Deserialize, Serialize};
use tiny_keccak::{Hasher, Keccak};

pub mod cctp;
pub mod paymaster;
pub mod solana_asset;
pub mod sponsorship;
pub mod usdc;

pub fn hex(bytes: &[u8]) -> String {
    HEXLOWER.encode(bytes)
}
pub fn unhex(value: &str) -> Result<Vec<u8>> {
    let value = value.strip_prefix("0x").unwrap_or(value);
    if !value.len().is_multiple_of(2)
        || value.len() > 32768
        || !value.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("invalid bounded hexadecimal encoding");
    }
    (0..value.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&value[i..i + 2], 16).map_err(|_| "invalid hexadecimal encoding")
        })
        .collect()
}
pub fn solana_public(value: &str) -> Result<Vec<u8>> {
    let bytes = azums_solana::base58(value, 32)?;
    if bytes.iter().all(|b| *b == 0) {
        return Err("system program is not a customer address");
    }
    Ok(bytes)
}
pub fn base58(bytes: &[u8]) -> String {
    const A: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    if bytes.is_empty() {
        return String::new();
    }
    let zeros = bytes.iter().take_while(|b| **b == 0).count();
    let mut digits = vec![0u32];
    for byte in bytes {
        let mut carry = u32::from(*byte);
        for digit in &mut digits {
            carry += *digit * 256;
            *digit = carry % 58;
            carry /= 58;
        }
        while carry > 0 {
            digits.push(carry % 58);
            carry /= 58;
        }
    }
    let mut value = "1".repeat(zeros);
    if zeros != bytes.len() {
        for digit in digits.iter().rev() {
            value.push(A[*digit as usize] as char);
        }
    }
    value
}
pub fn keccak(bytes: &[u8]) -> [u8; 32] {
    let mut hash = Keccak::v256();
    hash.update(bytes);
    let mut result = [0; 32];
    hash.finalize(&mut result);
    result
}
fn integer(value: &str, max: u64) -> Result<u64> {
    let v = value
        .parse::<u64>()
        .map_err(|_| "exact positive native units required")?;
    if v == 0 || v > max || v.to_string() != value {
        return Err("native test amount exceeds permitted bound");
    }
    Ok(v)
}
pub fn evm_address(value: &str) -> Result<Vec<u8>> {
    if value.len() != 42 || !value.starts_with("0x") {
        return Err("valid EVM address required");
    }
    let bytes = unhex(value)?;
    if bytes.iter().all(|b| *b == 0) {
        return Err("zero recipient is not permitted");
    }
    Ok(bytes)
}
pub fn ethereum_public_address(key: &PublicKey) -> String {
    let point = key.serialize_uncompressed();
    let hash = keccak(&point[1..]);
    format!("0x{}", hex(&hash[12..]))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolanaTransfer {
    pub payer: String,
    pub recipient: String,
    pub lamports_raw: String,
    pub recent_blockhash: String,
    pub last_valid_block_height: u64,
}
impl SolanaTransfer {
    pub fn message(&self) -> Result<Vec<u8>> {
        let payer = solana_public(&self.payer)?;
        let recipient = solana_public(&self.recipient)?;
        if payer == recipient {
            return Err("demonstration transfer requires distinct customer addresses");
        }
        let amount = integer(&self.lamports_raw, 1_000_000_000)?;
        let hash = azums_solana::base58(&self.recent_blockhash, 32)?;
        let mut message = vec![1, 0, 1, 3];
        message.extend(payer);
        message.extend(recipient);
        message.extend([0u8; 32]);
        message.extend(hash);
        message.extend([1, 2, 2, 0, 1, 12, 2, 0, 0, 0]);
        message.extend(amount.to_le_bytes());
        Ok(message)
    }
    pub fn verify_signature(&self, raw: &[u8]) -> Result<VerifiedTransaction> {
        let message = self.message()?;
        let public = solana_public(&self.payer)?;
        if raw.len() != 64 {
            return Err("one native Solana signature required");
        }
        UnparsedPublicKey::new(&signature::ED25519, public)
            .verify(&message, raw)
            .map_err(|_| "customer signature does not match the original native message")?;
        let mut bytes = vec![1];
        bytes.extend(raw);
        bytes.extend(message);
        Ok(VerifiedTransaction {
            local_only: false,
            network: Network::SolanaDevnet,
            encoded: BASE64.encode(&bytes),
            id: base58(raw),
            bytes,
        })
    }
}

fn trim(bytes: &[u8]) -> &[u8] {
    let count = bytes.iter().take_while(|b| **b == 0).count();
    &bytes[count..]
}
fn rlp_bytes(bytes: &[u8]) -> Vec<u8> {
    if bytes.len() == 1 && bytes[0] < 0x80 {
        return bytes.to_vec();
    }
    let mut output = Vec::new();
    if bytes.len() < 56 {
        output.push(0x80 + bytes.len() as u8);
    } else {
        let length = bytes.len().to_be_bytes();
        let length = trim(&length);
        output.push(0xb7 + length.len() as u8);
        output.extend(length);
    }
    output.extend(bytes);
    output
}
fn rlp_integer(value: u64) -> Vec<u8> {
    rlp_bytes(trim(&value.to_be_bytes()))
}
fn rlp_list(fields: Vec<Vec<u8>>) -> Vec<u8> {
    let payload: Vec<u8> = fields.into_iter().flatten().collect();
    let mut output = Vec::new();
    if payload.len() < 56 {
        output.push(0xc0 + payload.len() as u8);
    } else {
        let length = payload.len().to_be_bytes();
        let length = trim(&length);
        output.push(0xf7 + length.len() as u8);
        output.extend(length);
    }
    output.extend(payload);
    output
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseTransfer {
    pub sender: String,
    pub recipient: String,
    pub wei_raw: String,
    pub nonce: u64,
    pub gas_price_wei: String,
    pub gas_limit: u64,
}
impl BaseTransfer {
    const CHAIN: u64 = 84532;
    fn fields(&self) -> Result<Vec<Vec<u8>>> {
        evm_address(&self.sender)?;
        if self.sender.eq_ignore_ascii_case(&self.recipient) {
            return Err("demonstration transfer requires distinct customer addresses");
        }
        if !(21000..=200000).contains(&self.gas_limit) {
            return Err("native test gas limit out of bounds");
        }
        Ok(vec![
            rlp_integer(self.nonce),
            rlp_integer(integer(&self.gas_price_wei, 1_000_000_000_000)?),
            rlp_integer(self.gas_limit),
            rlp_bytes(&evm_address(&self.recipient)?),
            rlp_integer(integer(&self.wei_raw, 1_000_000_000_000_000)?),
            rlp_bytes(&[]),
        ])
    }
    pub fn unsigned(&self) -> Result<Vec<u8>> {
        let mut fields = self.fields()?;
        fields.extend([rlp_integer(Self::CHAIN), rlp_bytes(&[]), rlp_bytes(&[])]);
        Ok(rlp_list(fields))
    }
    pub fn verify_signature(&self, r: &str, s: &str, v: u8) -> Result<VerifiedTransaction> {
        verify_base_signature(&self.sender, Self::CHAIN, self.fields()?, r, s, v)
    }
}
fn verify_base_signature(
    sender: &str,
    chain: u64,
    mut fields: Vec<Vec<u8>>,
    r: &str,
    s: &str,
    v: u8,
) -> Result<VerifiedTransaction> {
    let r: [u8; 32] = unhex(r)?
        .try_into()
        .map_err(|_| "native signature scalar must be 32 bytes")?;
    let s: [u8; 32] = unhex(s)?
        .try_into()
        .map_err(|_| "native signature scalar must be 32 bytes")?;
    let recovery =
        RecoveryId::try_from(i32::from(v)).map_err(|_| "invalid native signature recovery id")?;
    let compact: [u8; 64] = [r.as_slice(), s.as_slice()]
        .concat()
        .try_into()
        .map_err(|_| "invalid signature size")?;
    let signature = RecoverableSignature::from_compact(&compact, recovery)
        .map_err(|_| "invalid native signature scalars")?;
    let original = signature.to_standard();
    let mut normalized = original;
    normalized.normalize_s();
    if original != normalized {
        return Err("noncanonical high-S signature refused");
    }
    if v > 1 {
        return Err("invalid native signature recovery id");
    }
    let mut unsigned = fields.clone();
    unsigned.extend([rlp_integer(chain), rlp_bytes(&[]), rlp_bytes(&[])]);
    let key = Secp256k1::verification_only()
        .recover_ecdsa(
            Message::from_digest(keccak(&rlp_list(unsigned))),
            &signature,
        )
        .map_err(|_| "native customer signature verification failed")?;
    if !ethereum_public_address(&key).eq_ignore_ascii_case(sender) {
        return Err("native signature belongs to another customer wallet");
    }
    fields.extend([
        rlp_integer(chain * 2 + 35 + u64::from(v)),
        rlp_bytes(trim(&r)),
        rlp_bytes(trim(&s)),
    ]);
    let bytes = rlp_list(fields);
    let id = format!("0x{}", hex(&keccak(&bytes)));
    Ok(VerifiedTransaction {
        local_only: false,
        network: Network::BaseSepolia,
        encoded: format!("0x{}", hex(&bytes)),
        id,
        bytes,
    })
}
pub struct VerifiedTransaction {
    local_only: bool,
    network: Network,
    encoded: String,
    id: String,
    bytes: Vec<u8>,
}
impl VerifiedTransaction {
    pub fn is_local_only(&self) -> bool {
        self.local_only
    }
    pub fn network(&self) -> Network {
        self.network
    }
    pub fn encoded(&self) -> &str {
        &self.encoded
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn solana_native_authorization_binds_original_amount_and_recipient() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32])
            .unwrap_or_else(|_| panic!("isolated key"));
        let mut transfer = SolanaTransfer {
            payer: base58(key.public_key().as_ref()),
            recipient: base58(&[8; 32]),
            lamports_raw: "1000000".into(),
            recent_blockhash: base58(&[9; 32]),
            last_valid_block_height: 500,
        };
        let message = transfer
            .message()
            .unwrap_or_else(|_| panic!("native fixture"));
        assert_eq!(message.len(), 150);
        let signature = key.sign(&message);
        let verified = transfer
            .verify_signature(signature.as_ref())
            .unwrap_or_else(|_| panic!("native fixture"));
        assert_eq!(verified.bytes().len(), 215);
        assert_eq!(verified.network(), Network::SolanaDevnet);
        transfer.lamports_raw = "1000001".into();
        assert!(transfer.verify_signature(signature.as_ref()).is_err());
        assert_eq!(base58(&[0; 32]), "11111111111111111111111111111111");
    }
    #[test]
    fn base_signature_binds_chain_nonce_value_and_customer() {
        use secp256k1::SecretKey;
        let key = SecretKey::from_byte_array([7; 32]).unwrap_or_else(|_| panic!("isolated key"));
        let context = Secp256k1::signing_only();
        let public = PublicKey::from_secret_key(&context, &key);
        let mut transfer = BaseTransfer {
            sender: ethereum_public_address(&public),
            recipient: format!("0x{}", "11".repeat(20)),
            wei_raw: "1000000000000".into(),
            nonce: 2,
            gas_price_wei: "10000000".into(),
            gas_limit: 21000,
        };
        let hash = keccak(
            &transfer
                .unsigned()
                .unwrap_or_else(|_| panic!("native fixture")),
        );
        let signature = context.sign_ecdsa_recoverable(Message::from_digest(hash), &key);
        let (id, bytes) = signature.serialize_compact();
        let r = hex(&bytes[..32]);
        let s = hex(&bytes[32..]);
        let v = i32::from(id) as u8;
        let verified = transfer
            .verify_signature(&r, &s, v)
            .unwrap_or_else(|_| panic!("native verification fixture"));
        assert_eq!(verified.network(), Network::BaseSepolia);
        assert_eq!(verified.id().len(), 66);
        transfer.nonce += 1;
        assert!(transfer.verify_signature(&r, &s, v).is_err());
        transfer.nonce -= 1;
        transfer.wei_raw = "1000000000001".into();
        assert!(transfer.verify_signature(&r, &s, v).is_err());
    }
}
