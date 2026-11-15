//! Protocol key possession only; no blockchain address ownership or delegation.
use crate::{decode, sign, verify};
use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub treasury_id: Uuid,
    pub wallet_id: Uuid,
    pub binding_id: Uuid,
    pub binding_revision: i64,
    pub network_id: String,
    pub customer_public_key: String,
    pub recipient_reference: String,
    pub nonce: String,
    pub expires_at: i64,
}
impl Challenge {
    pub fn validate(&self, environment: &str, time: i64) -> Result<(), &'static str> {
        if self.protocol != "azums-treasury-fixture-v1"
            || !matches!(environment, "local" | "sandbox")
            || self.environment != environment
            || !matches!(self.network_id.as_str(), "solana-mainnet" | "base-mainnet")
            || self.organization_id.is_nil()
            || self.treasury_id.is_nil()
            || self.wallet_id.is_nil()
            || self.binding_id.is_nil()
            || self.binding_revision < 0
            || self.expires_at <= time
            || self.expires_at > time + 900
            || self.recipient_reference != format!("fixture_wallet_tr_{}", self.wallet_id.simple())
        {
            return Err("invalid or expired fixture treasury challenge");
        }
        decode(&self.customer_public_key, 32)?;
        decode(&self.nonce, 32)?;
        Ok(())
    }
    pub fn sign(
        &self,
        key: &Ed25519KeyPair,
        environment: &str,
        time: i64,
    ) -> Result<String, &'static str> {
        self.validate(environment, time)?;
        if crate::public(key) != self.customer_public_key {
            return Err("treasury belongs to another protocol key");
        }
        sign(key, "treasury-ownership-v1", self)
    }
    pub fn verify(
        &self,
        signature: &str,
        environment: &str,
        time: i64,
    ) -> Result<(), &'static str> {
        self.validate(environment, time)?;
        verify(
            &self.customer_public_key,
            "treasury-ownership-v1",
            self,
            signature,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn possession_is_scoped_to_exact_destination_tenant_and_environment() -> Result<(), &'static str>
    {
        let key = Ed25519KeyPair::from_seed_unchecked(&[23; 32]).map_err(|_| "fixture key")?;
        let mut c = Challenge {
            protocol: "azums-treasury-fixture-v1".into(),
            environment: "local".into(),
            organization_id: Uuid::new_v4(),
            treasury_id: Uuid::new_v4(),
            wallet_id: Uuid::new_v4(),
            binding_id: Uuid::new_v4(),
            binding_revision: 1,
            network_id: "solana-mainnet".into(),
            customer_public_key: crate::public(&key),
            recipient_reference: String::new(),
            nonce: "ab".repeat(32),
            expires_at: 500,
        };
        c.recipient_reference = format!("fixture_wallet_tr_{}", c.wallet_id.simple());
        assert!(crate::fixture_reference(
            &c.recipient_reference,
            "fixture_wallet_"
        ));
        let sig = c.sign(&key, "local", 100)?;
        assert!(c.verify(&sig, "local", 100).is_ok());
        assert!(c.verify(&sig, "sandbox", 100).is_err());
        assert!(c.verify(&sig, "local", 500).is_err());
        c.organization_id = Uuid::new_v4();
        assert!(c.verify(&sig, "local", 100).is_err());
        c.recipient_reference = "fixture_wallet_attacker".into();
        assert!(c.sign(&key, "local", 100).is_err());
        Ok(())
    }
}
