//! Development provisioning protocol. References are never blockchain addresses.
use crate::{Approval, decode, public, sign, verify};
use ring::signature::Ed25519KeyPair;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Provision {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub wallet_id: Uuid,
    pub customer_reference: String,
    pub binding_id: Uuid,
    pub binding_revision: i64,
    pub network_id: String,
    pub customer_public_key: String,
    pub fixture_scenario: String,
}
pub fn customer_reference(value: &str) -> bool {
    (2..=80).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
impl Provision {
    pub fn validate(&self, environment: &str) -> Result<(), &'static str> {
        if self.protocol != "azums-fixture-wallet-v1"
            || self.environment != environment
            || !matches!(environment, "local" | "sandbox")
            || self.organization_id.is_nil()
            || self.wallet_id.is_nil()
            || self.binding_id.is_nil()
            || self.binding_revision < 1
            || !customer_reference(&self.customer_reference)
            || !matches!(self.network_id.as_str(), "solana-mainnet" | "base-mainnet")
            || !matches!(
                self.fixture_scenario.as_str(),
                "success"
                    | "commit_then_timeout"
                    | "unavailable_before_create"
                    | "crash_after_dispatch"
            )
        {
            return Err("valid fixture wallet context required");
        }
        decode(&self.customer_public_key, 32)?;
        Ok(())
    }
    pub fn matches_control(&self, control: &Approval) -> bool {
        self.organization_id == control.organization_id
            && self.environment == control.environment
            && self.binding_id == control.binding_id
            && self.network_id == control.network_id
            && self.customer_public_key == control.customer_public_key
            && control.profile == "fixture_strict"
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WalletReceipt {
    pub request: Provision,
    pub provider_wallet_reference: String,
    pub provider_signature: String,
}
#[derive(Serialize)]
struct Evidence<'a> {
    request: &'a Provision,
    provider_wallet_reference: &'a str,
}
impl WalletReceipt {
    pub fn issue(request: Provision, key: &Ed25519KeyPair) -> Result<Self, &'static str> {
        request.validate(&request.environment)?;
        if public(key) == request.customer_public_key {
            return Err("distinct protocol keys required");
        }
        let reference = format!("fixture_provisioned_{}", request.wallet_id.simple());
        let signature = sign(
            key,
            "wallet-provisioned-v1",
            &Evidence {
                request: &request,
                provider_wallet_reference: &reference,
            },
        )?;
        Ok(Self {
            request,
            provider_wallet_reference: reference,
            provider_signature: signature,
        })
    }
    pub fn verify(
        &self,
        expected: &Provision,
        key: &str,
        environment: &str,
    ) -> Result<(), &'static str> {
        expected.validate(environment)?;
        if &self.request != expected
            || self.provider_wallet_reference
                != format!("fixture_provisioned_{}", expected.wallet_id.simple())
        {
            return Err("wallet evidence does not match immutable request");
        }
        verify(
            key,
            "wallet-provisioned-v1",
            &Evidence {
                request: &self.request,
                provider_wallet_reference: &self.provider_wallet_reference,
            },
            &self.provider_signature,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    fn request() -> Provision {
        Provision {
            protocol: "azums-fixture-wallet-v1".into(),
            environment: "local".into(),
            organization_id: Uuid::new_v4(),
            wallet_id: Uuid::new_v4(),
            customer_reference: "customer_123".into(),
            binding_id: Uuid::new_v4(),
            binding_revision: 1,
            network_id: "solana-mainnet".into(),
            customer_public_key: "ab".repeat(32),
            fixture_scenario: "success".into(),
        }
    }
    #[test]
    fn wallet_receipt_binds_every_request_field() -> Result<(), &'static str> {
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "keygen")?;
        let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| "keyparse")?;
        let r = request();
        let receipt = WalletReceipt::issue(r.clone(), &key)?;
        receipt.verify(&r, &public(&key), "local")?;
        let mut changed = r.clone();
        changed.customer_reference = "other_customer".into();
        assert!(receipt.verify(&changed, &public(&key), "local").is_err());
        changed = r.clone();
        changed.network_id = "base-mainnet".into();
        assert!(receipt.verify(&changed, &public(&key), "local").is_err());
        let mut forged = receipt.clone();
        forged.provider_wallet_reference = "0x123".into();
        assert!(forged.verify(&r, &public(&key), "local").is_err());
        forged = receipt;
        forged.provider_signature = "00".repeat(64);
        assert!(forged.verify(&r, &public(&key), "local").is_err());
        Ok(())
    }
    #[test]
    fn wallet_context_rejects_live_unknown_and_private_fields() {
        let mut r = request();
        r.validate("local").unwrap_or_else(|e| panic!("{e}"));
        assert!(r.validate("sandbox").is_err());
        r.environment = "production".into();
        assert!(r.validate("production").is_err());
        r = request();
        r.customer_reference = " alice@example.com ".into();
        assert!(r.validate("local").is_err());
        r = request();
        r.fixture_scenario = "real_provider".into();
        assert!(r.validate("local").is_err());
        let mut v = serde_json::to_value(request()).unwrap_or_default();
        v["private_key"] = serde_json::json!("rejected");
        assert!(serde_json::from_value::<Provision>(v).is_err());
    }
}
