//! Narrow Base Sepolia ERC-4337 v0.7 wire boundary for LightAccount v2.0.0.
//! No account deployment, owner changes, token approvals, signing or submission.
//! Only an already-deployed customer-owned account and one USDC transfer are
//! supported. Fresh ownership, provider budgets and durable admission belong to
//! the financial engine; deserializing these values never supplies those proofs.
use super::*;
use serde_json::{Value, json};

pub const ENTRY_POINT: &str = "0x0000000071727De22E5E9d8BAf0edAc6f37da032";
pub const LIGHT_IMPLEMENTATION: &str = "0x8E8e658E22B12ada97B402fF0b044D6A325013C7";
pub const LIGHT_FACTORY: &str = "0x0000000000400CdFef5E2714E63d8040b700BC24";
pub const LIGHT_RELEASE: &str = "dd4187d1d50751cd2b7a6d6079d87c3114b32f98";
const CHAIN: u64 = 84532;
mod account;
mod allocation;
mod quote;
mod receipts;
mod recovery;
pub use account::{ApprovedAccountCode, OwnedLightAccount};
pub use allocation::{GasAllocation, ReviewedCompanyPaymaster, TenantGasAllocation};
pub use quote::{GasManagerPolicy, SponsoredOperationQuote, SponsorshipRequest};
pub use receipts::UserOperationObservation;
pub use recovery::{
    OperationAdmissionArchive, OperationArchive, OperationArchiveContext, RetainedUserOperation,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserOperationFees {
    pub call_gas_limit: String,
    pub verification_gas_limit: String,
    pub pre_verification_gas: String,
    pub max_fee_per_gas: String,
    pub max_priority_fee_per_gas: String,
    pub paymaster_verification_gas_limit: String,
    pub paymaster_post_op_gas_limit: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SponsoredUsdcOperation {
    pub owner: String,
    pub account: String,
    pub recipient: String,
    pub amount_raw: String,
    /// Default EntryPoint nonce key only. Alternative nonce lanes are excluded.
    pub nonce: String,
    pub paymaster: String,
    pub paymaster_data_hex: String,
    pub fees: UserOperationFees,
}
/// A checked signature, not a transaction receipt or financial authorization.
/// The UserOperation hash is deliberately distinct from the bundler tx hash.
pub struct VerifiedUserOperation {
    operation: SponsoredUsdcOperation,
    signature: Vec<u8>,
    hash: [u8; 32],
}
fn exact(value: &str, max: u64, zero: bool) -> Result<u64> {
    let n = value
        .parse::<u64>()
        .map_err(|_| "canonical bounded operation integer required")?;
    if n.to_string() != value || n > max || n == 0 && !zero {
        return Err("canonical bounded operation integer required");
    }
    Ok(n)
}
fn uint(value: u64) -> Vec<u8> {
    [vec![0; 24], value.to_be_bytes().to_vec()].concat()
}
fn address(value: &str) -> Result<Vec<u8>> {
    Ok([vec![0; 12], evm_address(value)?].concat())
}
fn packed(high: u64, low: u64) -> Vec<u8> {
    [
        vec![0; 8],
        high.to_be_bytes().to_vec(),
        vec![0; 8],
        low.to_be_bytes().to_vec(),
    ]
    .concat()
}
impl UserOperationFees {
    fn values(&self) -> Result<[u64; 7]> {
        let values = [
            exact(&self.call_gas_limit, 10_000_000, false)?,
            exact(&self.verification_gas_limit, 10_000_000, false)?,
            exact(&self.pre_verification_gas, 10_000_000, false)?,
            exact(&self.max_fee_per_gas, 1_000_000_000_000, false)?,
            exact(&self.max_priority_fee_per_gas, 1_000_000_000_000, true)?,
            exact(&self.paymaster_verification_gas_limit, 10_000_000, false)?,
            exact(&self.paymaster_post_op_gas_limit, 10_000_000, true)?,
        ];
        if values[4] > values[3] {
            return Err("priority fee cannot exceed the signed maximum");
        }
        Ok(values)
    }
    /// EntryPoint prefund ceiling; not an OP-stack/provider-invoice fee claim.
    pub fn prefund_wei(&self) -> Result<String> {
        let v = self.values()?;
        let gas = [v[0], v[1], v[2], v[5], v[6]]
            .into_iter()
            .try_fold(0u128, |sum, n| {
                sum.checked_add(u128::from(n)).ok_or("gas budget overflow")
            })?;
        let maximum = gas
            .checked_mul(u128::from(v[3]))
            .ok_or("prefund overflow")?;
        if maximum > 200_000_000_000_000_000 {
            return Err("prefund exceeds staging ceiling");
        }
        Ok(maximum.to_string())
    }
}
impl SponsoredUsdcOperation {
    fn validate(&self) -> Result<()> {
        let owner = evm_address(&self.owner)?;
        let account = evm_address(&self.account)?;
        let recipient = evm_address(&self.recipient)?;
        let token = evm_address(crate::balances::BASE_USDC)?;
        let sponsor = evm_address(&self.paymaster)?;
        let entry = evm_address(ENTRY_POINT)?;
        if owner == account
            || owner == token
            || owner == entry
            || account == token
            || account == entry
            || recipient == account
            || recipient == token
            || recipient == entry
            || sponsor == account
            || sponsor == token
            || sponsor == entry
            || sponsor == owner
        {
            return Err(
                "distinct customer account, recipient, token and paymaster identities required",
            );
        }
        exact(&self.amount_raw, 100_000_000, false)?;
        exact(&self.nonce, u64::MAX, true)?;
        if self.paymaster_data_hex.len() > 4096
            || !self.paymaster_data_hex.len().is_multiple_of(2)
            || !self
                .paymaster_data_hex
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err("bounded canonical paymaster data required");
        }
        self.fees.prefund_wei()?;
        Ok(())
    }
    pub fn calldata(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let transfer = [
            keccak(b"transfer(address,uint256)")[..4].to_vec(),
            address(&self.recipient)?,
            uint(exact(&self.amount_raw, 100_000_000, false)?),
        ]
        .concat();
        let mut data = [
            keccak(b"execute(address,uint256,bytes)")[..4].to_vec(),
            address(crate::balances::BASE_USDC)?,
            uint(0),
            uint(96),
            uint(transfer.len() as u64),
            transfer,
        ]
        .concat();
        data.resize(4 + 7 * 32, 0);
        Ok(data)
    }
    fn paymaster_bytes(&self) -> Result<Vec<u8>> {
        let v = self.fees.values()?;
        let mut data = evm_address(&self.paymaster)?;
        data.extend(&packed(v[5], v[6]));
        data.extend(unhex(&self.paymaster_data_hex)?);
        Ok(data)
    }
    pub fn hash(&self) -> Result<[u8; 32]> {
        self.validate()?;
        let v = self.fees.values()?;
        let inner = [
            address(&self.account)?,
            uint(exact(&self.nonce, u64::MAX, true)?),
            keccak(&[]).to_vec(),
            keccak(&self.calldata()?).to_vec(),
            packed(v[1], v[0]),
            uint(v[2]),
            packed(v[4], v[3]),
            keccak(&self.paymaster_bytes()?).to_vec(),
        ]
        .concat();
        Ok(keccak(
            &[keccak(&inner).to_vec(), address(ENTRY_POINT)?, uint(CHAIN)].concat(),
        ))
    }
    /// This exact EIP-191 preimage is hashed once by the customer signer.
    pub fn customer_signing_preimage(&self) -> Result<Vec<u8>> {
        Ok([
            b"\x19Ethereum Signed Message:\n32".to_vec(),
            self.hash()?.to_vec(),
        ]
        .concat())
    }
    pub fn verify_signature(&self, r: &str, s: &str, parity: u8) -> Result<VerifiedUserOperation> {
        if parity > 1 {
            return Err("canonical operation recovery parity required");
        }
        let compact = [unhex(r)?, unhex(s)?].concat();
        if unhex(r)?.len() != 32 || unhex(s)?.len() != 32 {
            return Err("exact ECDSA signature scalars required");
        }
        let signature =
            RecoverableSignature::from_compact(&compact, RecoveryId::from_u8_masked(parity))
                .map_err(|_| "invalid operation signature")?;
        let mut normalized = signature.to_standard();
        normalized.normalize_s();
        if normalized != signature.to_standard() {
            return Err("canonical low-s operation signature required");
        }
        let digest = keccak(&self.customer_signing_preimage()?);
        let public = Secp256k1::verification_only()
            .recover_ecdsa(Message::from_digest(digest), &signature)
            .map_err(|_| "operation signature recovery failed")?;
        if !ethereum_public_address(&public).eq_ignore_ascii_case(&self.owner) {
            return Err("operation signature differs from the customer owner");
        }
        let mut light_signature = vec![0]; // LightAccount v2 EOA signature type.
        light_signature.extend(compact);
        light_signature.push(27 + parity);
        Ok(VerifiedUserOperation {
            operation: self.clone(),
            signature: light_signature,
            hash: self.hash()?,
        })
    }
    pub fn document(&self) -> Result<Value> {
        self.validate()?;
        Ok(
            json!({"network":"base_sepolia","chain_id":CHAIN,"entry_point":ENTRY_POINT,"entry_point_version":"0.7","account_type":"light_account_v2.0.0","owner":self.owner,"account":self.account,"recipient":self.recipient,"asset":"USDC","decimals":6,"amount_raw":self.amount_raw,"nonce":self.nonce,"user_operation_hash":format!("0x{}",hex(&self.hash()?)),"maximum_prefund_wei":self.fees.prefund_wei()?,"financial_admission_authorized":false,"ownership_verified":false,"provider_sponsorship_verified":false,"transaction_settlement_verified":false}),
        )
    }
}
impl VerifiedUserOperation {
    pub fn hash(&self) -> String {
        format!("0x{}", hex(&self.hash))
    }
    pub fn rpc_document(&self) -> Result<Value> {
        let o = &self.operation;
        let v = o.fees.values()?;
        Ok(
            json!({"sender":o.account,"nonce":format!("0x{:x}",exact(&o.nonce,u64::MAX,true)?),"callData":format!("0x{}",hex(&o.calldata()?)),"callGasLimit":format!("0x{:x}",v[0]),"verificationGasLimit":format!("0x{:x}",v[1]),"preVerificationGas":format!("0x{:x}",v[2]),"maxFeePerGas":format!("0x{:x}",v[3]),"maxPriorityFeePerGas":format!("0x{:x}",v[4]),"paymaster":o.paymaster,"paymasterVerificationGasLimit":format!("0x{:x}",v[5]),"paymasterPostOpGasLimit":format!("0x{:x}",v[6]),"paymasterData":format!("0x{}",o.paymaster_data_hex),"signature":format!("0x{}",hex(&self.signature))}),
        )
    }
}

#[cfg(test)]
mod tests;
