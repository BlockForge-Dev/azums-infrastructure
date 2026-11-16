//! Signed development envelopes. These are never Solana/EVM transactions.
use crate::{Approval, decode, fixture_reference, public, sign, verify};
use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const PROTOCOL: &str = "azums-payout-fixture-v1";
pub const SCENARIOS: [&str; 7] = [
    "success",
    "commit_then_timeout",
    "unavailable_before_submit",
    "failed",
    "pending",
    "reorg",
    "crash_after_dispatch",
];
pub fn fee(network: &str) -> Result<(&'static str, u64), &'static str> {
    match network {
        "solana-mainnet" => Ok(("lamports", 5000)),
        "base-mainnet" => Ok(("wei", 42000000000000)),
        _ => Err("unsupported payout network"),
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FinancialAuthorization {
    pub id: Uuid,
    pub policy_id: Uuid,
    pub policy_revision: i64,
    pub policy_sha256: String,
    pub control_revision: i64,
    pub expires_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Sponsorship {
    pub id: Uuid,
    pub policy_id: Uuid,
    pub policy_revision: i64,
    pub policy_sha256: String,
    pub control_revision: i64,
    pub fee_payer_public_key: String,
    pub quoted_fee_lamports: u64,
    pub fee_ceiling_lamports: u64,
    pub quoted_rent_lamports: u64,
    pub rent_ceiling_lamports: u64,
    pub budget_day: i64,
    pub expires_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FeeSignature {
    pub public_key: String,
    pub signature: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub payout_id: Uuid,
    pub wallet_id: Uuid,
    pub source_reference: String,
    pub binding_id: Uuid,
    pub binding_revision: i64,
    pub control_revision: i64,
    pub customer_public_key: String,
    pub network_id: String,
    pub asset_id: String,
    pub asset_version: String,
    pub token_identifier: String,
    pub recipient_reference: String,
    pub amount_raw: String,
    pub fee_unit: String,
    pub estimated_fee_raw: String,
    pub max_fee_raw: String,
    pub sequence: i64,
    pub fixture_blockhash: Option<String>,
    pub expires_at: i64,
    pub scenario: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub financial_authorization: Option<FinancialAuthorization>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sponsorship: Option<Sponsorship>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_sponsorship: Option<crate::base_sponsor::Grant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crosschain_authorization: Option<crate::cctp::Burn>,
}
impl Template {
    pub fn validate(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        if let Some(g) = &self.crosschain_authorization {
            g.validate(self)?;
        }
        if let Some(g) = &self.base_sponsorship {
            crate::base_sponsor::validate(self, g, time)?;
        }
        if let Some(g) = &self.sponsorship {
            decode(&g.fee_payer_public_key, 32)?;
            if self.network_id != "solana-mainnet"
                || !matches!(self.asset_id.as_str(), "USDC_SOL" | "USDT_SOL")
                || self.financial_authorization.is_none()
                || g.id.is_nil()
                || g.policy_id.is_nil()
                || g.policy_revision < 1
                || g.control_revision < 1
                || g.policy_sha256.len() != 64
                || !g
                    .policy_sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                || g.fee_payer_public_key == self.customer_public_key
                || g.quoted_fee_lamports != 5000
                || !(5000..=1000000).contains(&g.fee_ceiling_lamports)
                || g.quoted_fee_lamports > g.fee_ceiling_lamports
                || g.quoted_rent_lamports != 0
                || g.rent_ceiling_lamports != 0
                || g.expires_at < self.expires_at
                || g.expires_at > time + 300
                || g.budget_day != time.div_euclid(86400)
            {
                return Err("exact Solana fee-only sponsorship required");
            }
        }
        if let Some(g) = &self.financial_authorization
            && (g.id.is_nil()
                || g.policy_id.is_nil()
                || g.policy_revision < 1
                || g.control_revision < 1
                || g.expires_at != self.expires_at
                || g.policy_sha256.len() != 64
                || !g
                    .policy_sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        {
            return Err("invalid financial authorization binding");
        }
        let asset = azums_registry::asset(&self.asset_id, &self.asset_version)?;
        let (unit, estimate) = fee(&self.network_id)?;
        let cap = self
            .max_fee_raw
            .parse::<u64>()
            .map_err(|_| "bounded integer fee cap required")?;
        if self.protocol != PROTOCOL
            || self.environment != environment
            || !matches!(environment, "local" | "sandbox")
            || [
                self.organization_id,
                self.payout_id,
                self.wallet_id,
                self.binding_id,
            ]
            .iter()
            .any(Uuid::is_nil)
            || self.binding_revision < 1
            || self.control_revision < 1
            || self.sequence < 0
            || self.source_reference != format!("fixture_provisioned_{}", self.wallet_id.simple())
            || !fixture_reference(&self.recipient_reference, "fixture_wallet_")
            || self.network_id != asset.network_id
            || self.token_identifier != asset.token_identifier
            || self.amount_raw == "0"
            || self.fee_unit != unit
            || self.estimated_fee_raw != estimate.to_string()
            || cap.to_string() != self.max_fee_raw
            || cap < estimate
            || cap > 1_000_000_000_000_000_000
            || !SCENARIOS.contains(&self.scenario.as_str())
            || self.expires_at <= time
            || self.expires_at > time + 300
        {
            return Err("exact bounded development payout context required");
        }
        azums_registry::to_decimal(&self.amount_raw, &asset)?;
        decode(&self.customer_public_key, 32)?;
        match (&self.fixture_blockhash, self.network_id.as_str()) {
            (Some(hash), "solana-mainnet") => {
                decode(hash, 32)?;
            }
            (None, "base-mainnet") => {}
            _ => return Err("fixture sequence/blockhash context mismatch"),
        }
        Ok(())
    }
    pub fn matches_control(&self, a: &Approval) -> bool {
        a.organization_id == self.organization_id
            && a.environment == self.environment
            && a.binding_id == self.binding_id
            && a.network_id == self.network_id
            && a.customer_public_key == self.customer_public_key
            && a.profile == "fixture_strict"
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub template: Template,
    pub customer_signature: String,
}
impl Proof {
    pub fn verify(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        self.template.validate(environment, time)?;
        verify(
            &self.template.customer_public_key,
            "payout-template-v1",
            &self.template,
            &self.customer_signature,
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Signed {
    pub proof: Proof,
    pub provider_signature: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_signature: Option<FeeSignature>,
}
impl Signed {
    pub fn issue(proof: Proof, key: &Ed25519KeyPair) -> Result<Self, &'static str> {
        if proof.template.sponsorship.is_some() || proof.template.base_sponsorship.is_some() {
            return Err("separate sponsor fee signature required");
        }
        if proof.template.customer_public_key == public(key) {
            return Err("distinct customer protocol key required");
        }
        Ok(Self {
            provider_signature: sign(key, "payout-signed-v1", &proof)?,
            proof,
            fee_signature: None,
        })
    }
    pub fn issue_sponsored(
        proof: Proof,
        provider: &Ed25519KeyPair,
        sponsor: &Ed25519KeyPair,
    ) -> Result<Self, &'static str> {
        let (payer, domain) = match (
            &proof.template.sponsorship,
            &proof.template.base_sponsorship,
        ) {
            (Some(g), None) => (&g.fee_payer_public_key, "solana-fee-obligation-v1"),
            (None, Some(g)) => (&g.fee_payer_public_key, crate::base_sponsor::DOMAIN),
            _ => return Err("one network-specific fee grant required"),
        };
        if *payer != public(sponsor)
            || public(sponsor) == public(provider)
            || public(sponsor) == proof.template.customer_public_key
            || public(provider) == proof.template.customer_public_key
        {
            return Err("three distinct protocol keys required");
        }
        let fee_signature = FeeSignature {
            public_key: public(sponsor),
            signature: sign(sponsor, domain, &proof)?,
        };
        Ok(Self {
            provider_signature: sign(provider, "payout-signed-v1", &proof)?,
            proof,
            fee_signature: Some(fee_signature),
        })
    }
    pub fn verify(
        &self,
        expected: &Template,
        provider: &str,
        environment: &str,
        time: i64,
    ) -> Result<(), &'static str> {
        if &self.proof.template != expected {
            return Err("signed envelope differs from approved template");
        }
        self.proof.verify(environment, time)?;
        let grant = match (&expected.sponsorship, &expected.base_sponsorship) {
            (None, None) => None,
            (Some(g), None) => Some((&g.fee_payer_public_key, "solana-fee-obligation-v1")),
            (None, Some(g)) => Some((&g.fee_payer_public_key, crate::base_sponsor::DOMAIN)),
            _ => return Err("conflicting fee grants"),
        };
        match (grant, &self.fee_signature) {
            (None, None) => {}
            (Some((payer, domain)), Some(f))
                if &f.public_key == payer
                    && f.public_key != provider
                    && f.public_key != expected.customer_public_key =>
            {
                verify(&f.public_key, domain, &self.proof, &f.signature)?
            }
            _ => return Err("fee obligation signature missing or differs"),
        }
        verify(
            provider,
            "payout-signed-v1",
            &self.proof,
            &self.provider_signature,
        )
    }
    pub fn identity(&self) -> Result<String, &'static str> {
        Ok(format!(
            "fixture_payout_{:x}",
            Sha256::digest(serde_json::to_vec(self).map_err(|_| "envelope serialization")?)
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    #[test]
    fn signed_envelope_rejects_economic_authority_and_network_mutations() -> Result<(), &'static str>
    {
        let make = || -> Result<Ed25519KeyPair, &'static str> {
            let bytes =
                Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "keygen")?;
            Ed25519KeyPair::from_pkcs8(bytes.as_ref()).map_err(|_| "keyparse")
        };
        let customer = make()?;
        let provider = make()?;
        let wallet = Uuid::new_v4();
        let asset = azums_registry::asset("USDC_BASE", "2026-11-12.1")?;
        let mut t = Template {
            protocol: PROTOCOL.into(),
            environment: "local".into(),
            organization_id: Uuid::new_v4(),
            payout_id: Uuid::new_v4(),
            wallet_id: wallet,
            source_reference: format!("fixture_provisioned_{}", wallet.simple()),
            binding_id: Uuid::new_v4(),
            binding_revision: 1,
            control_revision: 1,
            customer_public_key: public(&customer),
            network_id: asset.network_id,
            asset_id: asset.asset_id,
            asset_version: asset.asset_version,
            token_identifier: asset.token_identifier,
            recipient_reference: "fixture_wallet_vendor".into(),
            amount_raw: "9007199254740993".into(),
            fee_unit: "wei".into(),
            estimated_fee_raw: "42000000000000".into(),
            max_fee_raw: "42000000000000".into(),
            sequence: 0,
            fixture_blockhash: None,
            expires_at: crate::now() + 120,
            scenario: "success".into(),
            financial_authorization: None,
            sponsorship: None,
            base_sponsorship: None,
            crosschain_authorization: None,
        };
        assert!(
            serde_json::to_value(&t)
                .map_err(|_| "json")?
                .get("financial_authorization")
                .is_none()
        );
        t.financial_authorization = Some(FinancialAuthorization {
            id: Uuid::new_v4(),
            policy_id: Uuid::new_v4(),
            policy_revision: 1,
            policy_sha256: "a".repeat(64),
            control_revision: 1,
            expires_at: t.expires_at,
        });
        let proof = Proof {
            customer_signature: sign(&customer, "payout-template-v1", &t)?,
            template: t.clone(),
        };
        let signed = Signed::issue(proof, &provider)?;
        signed.verify(&t, &public(&provider), "local", crate::now())?;
        for n in 0..18 {
            let mut changed = t.clone();
            match n {
                0 => changed.amount_raw = "1".into(),
                1 => changed.recipient_reference = "fixture_wallet_other".into(),
                2 => changed.sequence = 1,
                3 => changed.max_fee_raw = "50000000000000".into(),
                4 => changed.environment = "sandbox".into(),
                5 => changed.binding_revision = 2,
                6 => changed.control_revision = 2,
                7 => changed.wallet_id = Uuid::new_v4(),
                8 => changed.scenario = "pending".into(),
                9 => changed.token_identifier = "bad".into(),
                10 => changed.payout_id = Uuid::new_v4(),
                11 => changed.expires_at += 1,
                12 => {
                    if let Some(g) = &mut changed.financial_authorization {
                        g.id = Uuid::new_v4()
                    }
                }
                13 => {
                    if let Some(g) = &mut changed.financial_authorization {
                        g.policy_id = Uuid::new_v4()
                    }
                }
                14 => {
                    if let Some(g) = &mut changed.financial_authorization {
                        g.policy_revision += 1
                    }
                }
                15 => {
                    if let Some(g) = &mut changed.financial_authorization {
                        g.policy_sha256 = "b".repeat(64)
                    }
                }
                16 => {
                    if let Some(g) = &mut changed.financial_authorization {
                        g.control_revision += 1
                    }
                }
                _ => changed.financial_authorization = None,
            };
            assert!(
                signed
                    .verify(&changed, &public(&provider), "local", crate::now())
                    .is_err()
            );
        }
        assert!(
            signed
                .verify(&t, &public(&provider), "local", t.expires_at)
                .is_err()
        );
        let mut forged = signed.clone();
        forged.proof.template.amount_raw = "1".into();
        assert!(
            forged
                .verify(
                    &forged.proof.template,
                    &public(&provider),
                    "local",
                    crate::now()
                )
                .is_err()
        );
        let sponsor_bytes =
            Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "key")?;
        let sponsor = Ed25519KeyPair::from_pkcs8(sponsor_bytes.as_ref()).map_err(|_| "key")?;
        let asset = azums_registry::asset("USDC_SOL", "2026-11-12.1")?;
        let mut sponsored = t.clone();
        sponsored.network_id = asset.network_id;
        sponsored.asset_id = asset.asset_id;
        sponsored.asset_version = asset.asset_version;
        sponsored.token_identifier = asset.token_identifier;
        sponsored.fee_unit = "lamports".into();
        sponsored.estimated_fee_raw = "5000".into();
        sponsored.max_fee_raw = "10000".into();
        sponsored.fixture_blockhash = Some(crate::nonce()?);
        sponsored.sponsorship = Some(Sponsorship {
            id: Uuid::new_v4(),
            policy_id: Uuid::new_v4(),
            policy_revision: 1,
            policy_sha256: "c".repeat(64),
            control_revision: 1,
            fee_payer_public_key: public(&sponsor),
            quoted_fee_lamports: 5000,
            fee_ceiling_lamports: 10000,
            quoted_rent_lamports: 0,
            rent_ceiling_lamports: 0,
            budget_day: crate::now().div_euclid(86400),
            expires_at: sponsored.expires_at,
        });
        let proof = Proof {
            customer_signature: sign(&customer, "payout-template-v1", &sponsored)?,
            template: sponsored.clone(),
        };
        assert!(Signed::issue(proof.clone(), &provider).is_err());
        let packet = Signed::issue_sponsored(proof, &provider, &sponsor)?;
        packet.verify(&sponsored, &public(&provider), "local", crate::now())?;
        let mut missing = packet.clone();
        missing.proof.customer_signature = packet
            .fee_signature
            .as_ref()
            .ok_or("fee")?
            .signature
            .clone();
        assert!(
            missing
                .verify(&sponsored, &public(&provider), "local", crate::now())
                .is_err()
        );
        let mut stripped = packet.clone();
        stripped.fee_signature = None;
        assert!(
            stripped
                .verify(&sponsored, &public(&provider), "local", crate::now())
                .is_err()
        );
        let mut changed = sponsored.clone();
        if let Some(g) = &mut changed.sponsorship {
            g.fee_ceiling_lamports += 1;
        }
        assert!(
            packet
                .verify(&changed, &public(&provider), "local", crate::now())
                .is_err()
        );
        assert_eq!(signed.identity()?, signed.clone().identity()?);
        Ok(())
    }
    #[test]
    fn fees_are_native_and_network_specific() {
        assert_eq!(fee("solana-mainnet"), Ok(("lamports", 5000)));
        assert_eq!(fee("base-mainnet"), Ok(("wei", 42000000000000)));
        assert!(fee("ethereum").is_err());
    }
}
