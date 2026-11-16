//! CCTP orchestration fixture protocol. No Circle attestation or native transaction.
use crate::{decode, public, sign, verify};
use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
pub const PROTOCOL: &str = "azums-cctp-v2-fixture-v1";
pub const REGISTER: &str = "circle-cctp-v2-reference-2026-11-16";
pub fn domain(network: &str) -> Result<u32, &'static str> {
    match network {
        "solana-mainnet" => Ok(5),
        "base-mainnet" => Ok(6),
        _ => Err("unsupported CCTP fixture network"),
    }
}
pub fn digest<T: Serialize>(v: &T) -> Result<String, &'static str> {
    Ok(data_encoding::HEXLOWER.encode(&Sha256::digest(
        serde_json::to_vec(v).map_err(|_| "CCTP serialization failed")?,
    )))
}
pub fn amount(v: &str) -> Result<u64, &'static str> {
    let n = v
        .parse::<u64>()
        .map_err(|_| "canonical u64 CCTP units required for the Solana leg")?;
    if n.to_string() != v {
        return Err("canonical CCTP raw units required");
    }
    Ok(n)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Burn {
    pub protocol: String,
    pub transfer_id: Uuid,
    pub quote_id: Uuid,
    pub quote_sha256: String,
    pub quote_expires_at: i64,
    pub control_revision: i64,
    pub destination_wallet_id: Uuid,
    pub destination_binding_id: Uuid,
    pub destination_binding_revision: i64,
    pub destination_customer_public_key: String,
    pub destination_network_id: String,
    pub destination_asset_id: String,
    pub destination_asset_version: String,
    pub source_domain: u32,
    pub destination_domain: u32,
    pub mint_recipient: String,
    pub protocol_fee_raw: String,
    pub max_protocol_fee_raw: String,
    pub expected_received_raw: String,
    pub destination_fee_unit: String,
    pub destination_fee_ceiling_raw: String,
    pub source_risk_sha256: String,
    pub destination_risk_sha256: String,
}
impl Burn {
    pub fn validate(&self, t: &crate::payout::Template) -> Result<(), &'static str> {
        let dst =
            azums_registry::asset(&self.destination_asset_id, &self.destination_asset_version)?;
        let n = amount(&t.amount_raw)?;
        let fee = amount(&self.protocol_fee_raw)?;
        let max = amount(&self.max_protocol_fee_raw)?;
        if self.protocol != PROTOCOL
            || self.transfer_id.is_nil()
            || self.quote_id.is_nil()
            || self.destination_wallet_id.is_nil()
            || self.destination_binding_id.is_nil()
            || self.destination_binding_revision < 1
            || self.control_revision < 1
            || self.source_domain != domain(&t.network_id)?
            || self.destination_domain != domain(&self.destination_network_id)?
            || self.source_domain == self.destination_domain
            || dst.network_id != self.destination_network_id
            || !matches!(t.asset_id.as_str(), "USDC_SOL" | "USDC_BASE")
            || !matches!(dst.asset_id.as_str(), "USDC_SOL" | "USDC_BASE")
            || self.mint_recipient != t.recipient_reference
            || n == 0
            || fee > max
            || max >= n
            || n.checked_sub(fee) != Some(amount(&self.expected_received_raw)?)
            || self.quote_expires_at < t.expires_at
            || t.sponsorship.is_some()
            || t.base_sponsorship.is_some()
            || t.financial_authorization.is_none()
            || self.destination_fee_unit != crate::payout::fee(&self.destination_network_id)?.0
            || amount(&self.destination_fee_ceiling_raw)?
                < crate::payout::fee(&self.destination_network_id)?.1
        {
            return Err(
                "exact USDC CCTP fixture burn and separately funded destination gas required",
            );
        }
        for h in [
            &self.quote_sha256,
            &self.source_risk_sha256,
            &self.destination_risk_sha256,
            &self.destination_customer_public_key,
        ] {
            decode(h, 32)?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub transfer_id: Uuid,
    pub source_payout_id: Uuid,
    pub burn_identity: String,
    pub source_domain: u32,
    pub destination_domain: u32,
    pub nonce: String,
    pub recipient_reference: String,
    pub amount_raw: String,
    pub fee_raw: String,
    pub mint_amount_raw: String,
    pub source_envelope_sha256: String,
    pub quote_sha256: String,
    pub min_finality_threshold: u32,
}
impl Message {
    pub fn from_source(s: &crate::payout::Signed) -> Result<Self, &'static str> {
        let t = &s.proof.template;
        let b = t
            .crosschain_authorization
            .as_ref()
            .ok_or("CCTP burn binding missing")?;
        b.validate(t)?;
        let sha = digest(s)?;
        Ok(Self {
            protocol: PROTOCOL.into(),
            environment: t.environment.clone(),
            organization_id: t.organization_id,
            transfer_id: b.transfer_id,
            source_payout_id: t.payout_id,
            burn_identity: format!("fixture_payout_{sha}"),
            source_domain: b.source_domain,
            destination_domain: b.destination_domain,
            nonce: digest(&(
                "AZUMS_CCTP_FIXTURE_NONCE",
                &t.environment,
                t.organization_id,
                b.transfer_id,
                &sha,
            ))?,
            recipient_reference: b.mint_recipient.clone(),
            amount_raw: t.amount_raw.clone(),
            fee_raw: b.protocol_fee_raw.clone(),
            mint_amount_raw: b.expected_received_raw.clone(),
            source_envelope_sha256: sha,
            quote_sha256: b.quote_sha256.clone(),
            min_finality_threshold: 2000,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Attestation {
    pub message: Message,
    pub provider_signature: String,
}
impl Attestation {
    pub fn issue(
        source: &crate::payout::Signed,
        key: &Ed25519KeyPair,
    ) -> Result<Self, &'static str> {
        let message = Message::from_source(source)?;
        Ok(Self {
            provider_signature: sign(key, "cctp-internal-attestation-v1", &message)?,
            message,
        })
    }
    pub fn verify(
        &self,
        source: &crate::payout::Signed,
        provider: &str,
    ) -> Result<(), &'static str> {
        if self.message != Message::from_source(source)? {
            return Err("CCTP attestation context differs");
        }
        verify(
            provider,
            "cctp-internal-attestation-v1",
            &self.message,
            &self.provider_signature,
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Mint {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub transfer_id: Uuid,
    pub source_payout_id: Uuid,
    pub approval_id: Uuid,
    pub message_sha256: String,
    pub nonce: String,
    pub destination_domain: u32,
    pub wallet_id: Uuid,
    pub binding_id: Uuid,
    pub binding_revision: i64,
    pub customer_public_key: String,
    pub recipient_reference: String,
    pub amount_raw: String,
    pub native_fee_unit: String,
    pub max_fee_raw: String,
    pub control_revision: i64,
    pub financial_control_revision: i64,
    pub source_risk_sha256: String,
    pub destination_risk_sha256: String,
    pub expires_at: i64,
}
impl Mint {
    pub fn validate(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        for v in [
            &self.message_sha256,
            &self.nonce,
            &self.customer_public_key,
            &self.source_risk_sha256,
            &self.destination_risk_sha256,
        ] {
            decode(v, 32)?;
        }
        if self.protocol != PROTOCOL
            || self.environment != environment
            || !matches!(environment, "local" | "sandbox")
            || [
                self.organization_id,
                self.transfer_id,
                self.source_payout_id,
                self.approval_id,
                self.wallet_id,
                self.binding_id,
            ]
            .iter()
            .any(Uuid::is_nil)
            || self.binding_revision < 1
            || self.control_revision < 1
            || self.financial_control_revision < 1
            || self.expires_at <= time
            || self.expires_at > time + 300
            || !crate::fixture_reference(&self.recipient_reference, "fixture_wallet_")
            || amount(&self.amount_raw)? == 0
            || !matches!(
                (self.destination_domain, self.native_fee_unit.as_str()),
                (5, "lamports") | (6, "wei")
            )
            || amount(&self.max_fee_raw)?
                < crate::payout::fee(if self.destination_domain == 5 {
                    "solana-mainnet"
                } else {
                    "base-mainnet"
                })?
                .1
        {
            return Err("invalid separately authorized CCTP fixture mint");
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MintProof {
    pub template: Mint,
    pub customer_signature: String,
}
impl MintProof {
    pub fn verify(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        self.template.validate(environment, time)?;
        verify(
            &self.template.customer_public_key,
            "cctp-mint-template-v1",
            &self.template,
            &self.customer_signature,
        )
    }
}
pub fn approve_mint(
    template: Mint,
    key: &Ed25519KeyPair,
    environment: &str,
    time: i64,
) -> Result<MintProof, &'static str> {
    template.validate(environment, time)?;
    if template.customer_public_key != public(key) {
        return Err("mint belongs to another customer protocol key");
    }
    Ok(MintProof {
        customer_signature: sign(key, "cctp-mint-template-v1", &template)?,
        template,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_and_raw_limits_are_not_evm_chain_ids_or_floats() {
        assert_eq!(domain("solana-mainnet"), Ok(5));
        assert_eq!(domain("base-mainnet"), Ok(6));
        assert!(domain("8453").is_err());
        for v in ["01", "1.1", "1e6", "-1", "18446744073709551616"] {
            assert!(amount(v).is_err());
        }
        assert_eq!(amount("18446744073709551615"), Ok(u64::MAX));
    }
    #[test]
    fn mint_input_cannot_accept_native_or_circle_verification_claims() {
        assert!(
            serde_json::from_value::<Mint>(serde_json::json!({"circle_verified":true})).is_err()
        );
        assert!(
            serde_json::from_value::<MintProof>(serde_json::json!({"private_key":"forbidden"}))
                .is_err()
        );
    }
    #[test]
    fn customer_mint_signature_cannot_move_between_messages_recipients_or_purposes()
    -> Result<(), &'static str> {
        let random = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&random).map_err(|_| "key generation")?;
        let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| "key decoding")?;
        let t = Mint {
            protocol: PROTOCOL.into(),
            environment: "local".into(),
            organization_id: Uuid::new_v4(),
            transfer_id: Uuid::new_v4(),
            source_payout_id: Uuid::new_v4(),
            approval_id: Uuid::new_v4(),
            message_sha256: "11".repeat(32),
            nonce: "22".repeat(32),
            destination_domain: 5,
            wallet_id: Uuid::new_v4(),
            binding_id: Uuid::new_v4(),
            binding_revision: 1,
            customer_public_key: public(&key),
            recipient_reference: "fixture_wallet_receiver".into(),
            amount_raw: "1000001".into(),
            native_fee_unit: "lamports".into(),
            max_fee_raw: "100000".into(),
            control_revision: 1,
            financial_control_revision: 1,
            source_risk_sha256: "33".repeat(32),
            destination_risk_sha256: "44".repeat(32),
            expires_at: 200,
        };
        let proof = approve_mint(t, &key, "local", 100)?;
        proof.verify("local", 100)?;
        for (field, value) in [
            ("transfer_id", serde_json::json!(Uuid::new_v4())),
            ("wallet_id", serde_json::json!(Uuid::new_v4())),
            ("message_sha256", serde_json::json!("55".repeat(32))),
            ("nonce", serde_json::json!("66".repeat(32))),
            (
                "recipient_reference",
                serde_json::json!("fixture_wallet_other"),
            ),
            ("amount_raw", serde_json::json!("1000002")),
            ("max_fee_raw", serde_json::json!("100001")),
            ("control_revision", serde_json::json!(2)),
            ("financial_control_revision", serde_json::json!(2)),
            ("source_risk_sha256", serde_json::json!("77".repeat(32))),
            (
                "destination_risk_sha256",
                serde_json::json!("88".repeat(32)),
            ),
        ] {
            let mut v = serde_json::to_value(&proof).map_err(|_| "proof encoding")?;
            v["template"][field] = value;
            let changed: MintProof = serde_json::from_value(v).map_err(|_| "proof decoding")?;
            assert!(changed.verify("local", 100).is_err());
        }
        assert!(
            verify(
                &public(&key),
                "cctp-internal-attestation-v1",
                &proof.template,
                &proof.customer_signature
            )
            .is_err()
        );
        assert!(proof.verify("sandbox", 100).is_err());
        assert!(proof.verify("local", 201).is_err());
        Ok(())
    }
}
