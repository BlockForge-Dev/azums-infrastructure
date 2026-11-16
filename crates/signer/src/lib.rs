//! Fixture approval protocol, not a blockchain transaction signer or custody certificate.
pub mod base_sponsor;
pub mod cctp;
pub mod client;
pub mod evidence;
pub mod payout;
pub mod treasury;
pub mod wallet;
use data_encoding::HEXLOWER;
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{self, Ed25519KeyPair, KeyPair},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const PROTOCOL: &str = "azums-fixture-signer-v1";
pub const PROFILES: [&str; 2] = ["fixture_strict", "fixture_observe_only"];
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |v| v.as_secs() as i64)
}
pub fn nonce() -> Result<String, &'static str> {
    let mut value = [0; 32];
    SystemRandom::new()
        .fill(&mut value)
        .map_err(|_| "randomness unavailable")?;
    Ok(HEXLOWER.encode(&value))
}
pub fn public(key: &Ed25519KeyPair) -> String {
    HEXLOWER.encode(key.public_key().as_ref())
}
pub fn decode(value: &str, length: usize) -> Result<Vec<u8>, &'static str> {
    if value.len() != length * 2 {
        return Err("invalid protocol key or proof length");
    }
    HEXLOWER
        .decode(value.as_bytes())
        .map_err(|_| "canonical lowercase hex required")
}
fn message<T: Serialize>(kind: &str, value: &T) -> Result<Vec<u8>, &'static str> {
    let mut result = format!("AZUMS-FIXTURE-ONLY|{PROTOCOL}|{kind}|").into_bytes();
    result.extend(serde_json::to_vec(value).map_err(|_| "protocol serialization failed")?);
    Ok(result)
}
pub fn sign<T: Serialize>(
    key: &Ed25519KeyPair,
    kind: &str,
    value: &T,
) -> Result<String, &'static str> {
    Ok(HEXLOWER.encode(key.sign(&message(kind, value)?).as_ref()))
}
pub fn verify<T: Serialize>(
    public_key: &str,
    kind: &str,
    value: &T,
    proof: &str,
) -> Result<(), &'static str> {
    let key = decode(public_key, 32)?;
    let proof = decode(proof, 64)?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(&message(kind, value)?, &proof)
        .map_err(|_| "protocol signature invalid")
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Connect,
    Sign,
    Revoke,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub asset_id: String,
    pub asset_version: String,
    pub token_identifier: String,
    pub recipient: String,
    pub amount_raw: String,
    pub policy_reference: String,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub binding_id: Uuid,
    pub operation_id: Uuid,
    pub nonce: String,
    pub expires_at: i64,
    pub profile: String,
    pub network_id: String,
    pub wallet_reference: String,
    pub customer_public_key: String,
    pub kind: Kind,
    pub intent: Option<Intent>,
}
pub fn fixture_reference(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|s| {
        !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}
impl Approval {
    pub fn validate(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        if self.protocol != PROTOCOL
            || self.environment != environment
            || !matches!(environment, "local" | "sandbox")
            || self.organization_id.is_nil()
            || self.binding_id.is_nil()
            || self.operation_id.is_nil()
            || !PROFILES.contains(&self.profile.as_str())
            || !matches!(self.network_id.as_str(), "solana-mainnet" | "base-mainnet")
            || !fixture_reference(&self.wallet_reference, "fixture_wallet_")
        {
            return Err("invalid fixture approval context");
        }
        decode(&self.nonce, 32)?;
        decode(&self.customer_public_key, 32)?;
        if self.expires_at <= time || self.expires_at > time + 300 {
            return Err("approval expired or exceeds five-minute TTL");
        }
        match (&self.kind, &self.intent) {
            (Kind::Sign, Some(intent)) => {
                let a = azums_registry::asset(&intent.asset_id, &intent.asset_version)?;
                if a.network_id != self.network_id
                    || a.token_identifier != intent.token_identifier
                    || !fixture_reference(&intent.recipient, "fixture_wallet_")
                    || intent.recipient == self.wallet_reference
                    || !fixture_reference(&intent.policy_reference, "fixture_policy_")
                    || intent.amount_raw == "0"
                {
                    return Err(
                        "exact fixture asset, recipient, policy and positive amount required",
                    );
                }
                azums_registry::to_decimal(&intent.amount_raw, &a)?;
            }
            (Kind::Connect | Kind::Revoke, None) => {}
            _ => return Err("approval kind and payload mismatch"),
        }
        Ok(())
    }
    pub fn digest(&self) -> Result<String, &'static str> {
        Ok(format!("{:x}", Sha256::digest(message("approval", self)?)))
    }
    pub fn same_binding(&self, other: &Self) -> bool {
        self.environment == other.environment
            && self.organization_id == other.organization_id
            && self.binding_id == other.binding_id
            && self.profile == other.profile
            && self.network_id == other.network_id
            && self.wallet_reference == other.wallet_reference
            && self.customer_public_key == other.customer_public_key
    }
    pub fn outcome(&self) -> &'static str {
        match self.kind {
            Kind::Connect => "connected_fixture",
            Kind::Sign => "signed_fixture_protocol",
            Kind::Revoke => "revoked_fixture",
        }
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CustomerProof {
    pub approval: Approval,
    pub customer_signature: String,
}
impl CustomerProof {
    pub fn verify(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        self.approval.validate(environment, time)?;
        verify(
            &self.approval.customer_public_key,
            "approval",
            &self.approval,
            &self.customer_signature,
        )
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub proof: CustomerProof,
    pub approval_digest: String,
    pub outcome: String,
    pub provider_signature: String,
}
impl Receipt {
    fn fields(&self) -> (&CustomerProof, &str, &str) {
        (&self.proof, &self.approval_digest, &self.outcome)
    }
    pub fn issue(proof: CustomerProof, key: &Ed25519KeyPair) -> Result<Self, &'static str> {
        let mut result = Self {
            approval_digest: proof.approval.digest()?,
            outcome: proof.approval.outcome().into(),
            proof,
            provider_signature: String::new(),
        };
        result.provider_signature = sign(key, "receipt", &result.fields())?;
        Ok(result)
    }
    pub fn verify(
        &self,
        expected: &Approval,
        provider_public: &str,
        environment: &str,
        time: i64,
    ) -> Result<(), &'static str> {
        if &self.proof.approval != expected
            || self.approval_digest != expected.digest()?
            || self.outcome != expected.outcome()
        {
            return Err("receipt does not match the immutable approval package");
        }
        self.proof.verify(environment, time)?;
        verify(
            provider_public,
            "receipt",
            &self.fields(),
            &self.provider_signature,
        )
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Capabilities {
    pub protocol: String,
    pub environment: String,
    pub profile: String,
    pub provider_public_key: String,
    pub expires_at: i64,
    pub fixture_signing: bool,
    pub policy_enforced: bool,
    pub automated_sweep: bool,
    pub live_signing: bool,
    pub key_control_certified: bool,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedCapabilities {
    pub document: Capabilities,
    pub signature: String,
}
impl SignedCapabilities {
    pub fn issue(
        key: &Ed25519KeyPair,
        environment: &str,
        profile: &str,
    ) -> Result<Self, &'static str> {
        if !PROFILES.contains(&profile) {
            return Err("unsupported fixture profile");
        }
        let document = Capabilities {
            protocol: PROTOCOL.into(),
            environment: environment.into(),
            profile: profile.into(),
            provider_public_key: public(key),
            expires_at: now() + 300,
            fixture_signing: profile == "fixture_strict",
            policy_enforced: false,
            automated_sweep: false,
            live_signing: false,
            key_control_certified: false,
        };
        let signature = sign(key, "capabilities", &document)?;
        Ok(Self {
            document,
            signature,
        })
    }
    pub fn verify(
        &self,
        provider_public: &str,
        environment: &str,
        profile: &str,
        time: i64,
    ) -> Result<(), &'static str> {
        let d = &self.document;
        if d.protocol != PROTOCOL
            || d.environment != environment
            || d.profile != profile
            || !PROFILES.contains(&profile)
            || d.provider_public_key != provider_public
            || d.expires_at <= time
            || d.expires_at > time + 300
            || d.fixture_signing != (profile == "fixture_strict")
            || d.policy_enforced
            || d.automated_sweep
            || d.live_signing
            || d.key_control_certified
        {
            return Err("uncertified or mismatched signer capabilities");
        }
        verify(provider_public, "capabilities", d, &self.signature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn approval(key: &Ed25519KeyPair) -> Approval {
        Approval {
            protocol: PROTOCOL.into(),
            environment: "local".into(),
            organization_id: Uuid::from_u128(1),
            binding_id: Uuid::from_u128(2),
            operation_id: Uuid::from_u128(3),
            nonce: "ab".repeat(32),
            expires_at: 200,
            profile: "fixture_strict".into(),
            network_id: "solana-mainnet".into(),
            wallet_reference: "fixture_wallet_alice".into(),
            customer_public_key: public(key),
            kind: Kind::Sign,
            intent: Some(Intent {
                asset_id: "USDT_SOL".into(),
                asset_version: "2026-11-12.1".into(),
                token_identifier: "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB".into(),
                recipient: "fixture_wallet_bob".into(),
                amount_raw: "1000000".into(),
                policy_reference: "fixture_policy_demo".into(),
            }),
        }
    }
    #[test]
    fn every_approval_field_is_signed() -> Result<(), &'static str> {
        let customer = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).map_err(|_| "test key")?;
        let original = approval(&customer);
        let signature = sign(&customer, "approval", &original)?;
        for index in 0..16 {
            let mut changed = original.clone();
            match index {
                0 => changed.organization_id = Uuid::from_u128(9),
                1 => changed.binding_id = Uuid::from_u128(9),
                2 => changed.operation_id = Uuid::from_u128(9),
                3 => changed.expires_at += 1,
                4 => changed.nonce = "cd".repeat(32),
                5 => changed.environment = "sandbox".into(),
                6 => changed.profile = "fixture_observe_only".into(),
                7 => changed.network_id = "base-mainnet".into(),
                8 => changed.wallet_reference = "fixture_wallet_other".into(),
                9 => changed.customer_public_key = "aa".repeat(32),
                10 => changed.kind = Kind::Revoke,
                n => {
                    let i = changed.intent.as_mut().ok_or("test intent")?;
                    match n {
                        11 => i.asset_id = "USDC_SOL".into(),
                        12 => i.asset_version = "old".into(),
                        13 => i.token_identifier = "spoof".into(),
                        14 => i.recipient = "fixture_wallet_eve".into(),
                        _ => i.amount_raw = "2000000".into(),
                    }
                }
            }
            assert!(verify(&public(&customer), "approval", &changed, &signature).is_err());
        }
        Ok(())
    }
    #[test]
    fn key_separation_domains_and_receipts() -> Result<(), &'static str> {
        let c = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).map_err(|_| "test key")?;
        let p = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).map_err(|_| "test key")?;
        let a = approval(&c);
        let proof = CustomerProof {
            customer_signature: sign(&c, "approval", &a)?,
            approval: a.clone(),
        };
        proof.verify("local", 100)?;
        assert!(verify(&public(&p), "approval", &a, &proof.customer_signature).is_err());
        assert!(verify(&public(&c), "receipt", &a, &proof.customer_signature).is_err());
        let mut receipt = Receipt::issue(proof, &p)?;
        receipt.verify(&a, &public(&p), "local", 100)?;
        receipt.outcome = "asset_transferred".into();
        assert!(receipt.verify(&a, &public(&p), "local", 100).is_err());
        Ok(())
    }
    #[test]
    fn ttl_real_wallets_and_invalid_assets_fail() -> Result<(), &'static str> {
        let k = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).map_err(|_| "test key")?;
        let mut a = approval(&k);
        assert!(a.validate("local", 200).is_err());
        assert!(a.validate("sandbox", 100).is_err());
        a.wallet_reference = "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913".into();
        assert!(a.validate("local", 100).is_err());
        a = approval(&k);
        a.expires_at = 500;
        assert!(a.validate("local", 100).is_err());
        Ok(())
    }
    #[test]
    fn capabilities_never_claim_policy_or_sweep_certification() -> Result<(), &'static str> {
        let key = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).map_err(|_| "test key")?;
        for profile in PROFILES {
            let mut caps = SignedCapabilities::issue(&key, "local", profile)?;
            caps.verify(&public(&key), "local", profile, now())?;
            caps.document.automated_sweep = true;
            assert!(caps.verify(&public(&key), "local", profile, now()).is_err());
        }
        Ok(())
    }
}
