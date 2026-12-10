//! Signed simulated screening protocol. It cannot certify real sanctions coverage.
use crate::{
    Result,
    native::{hex, unhex},
};
use ring::signature::{self, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
const DOMAIN: &[u8] = b"AZUMS-ISOLATED-SCREEN-V1\n";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub request_id: Uuid,
    pub organization_id: Uuid,
    pub wallet_id: Uuid,
    pub network: String,
    pub recipient: String,
    pub asset: String,
    pub amount_raw: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signed {
    pub scope: Scope,
    pub issued_epoch: u64,
    pub expires_epoch: u64,
    pub risk_score: u8,
    pub provider: String,
    pub signature: String,
}
impl Signed {
    fn bytes(&self) -> Result<Vec<u8>> {
        let document = serde_json::json!({"scope":self.scope,"issued_epoch":self.issued_epoch,"expires_epoch":self.expires_epoch,"risk_score":self.risk_score,"provider":self.provider});
        Ok([
            DOMAIN,
            serde_json::to_vec(&document)
                .map_err(|_| "screen encoding")?
                .as_slice(),
        ]
        .concat())
    }
    pub fn issue(scope: Scope, now: u64, score: u8, key: &Ed25519KeyPair) -> Result<Self> {
        let mut s = Self {
            scope,
            issued_epoch: now,
            expires_epoch: now + 180,
            risk_score: score,
            provider: "isolated_local_screening_not_sanctions_clearance".into(),
            signature: String::new(),
        };
        s.signature = hex(key.sign(&s.bytes()?).as_ref());
        Ok(s)
    }
    pub fn verify(&self, scope: &Scope, public: &[u8], now: u64) -> Result<&'static str> {
        if &self.scope != scope
            || !matches!(scope.network.as_str(), "solana_devnet" | "base_sepolia")
            || !matches!(scope.asset.as_str(), "USDC" | "TEST_USDT")
            || scope.network == "base_sepolia" && scope.asset != "USDC"
            || scope.amount_raw.parse::<u64>().is_err()
            || self.provider != "isolated_local_screening_not_sanctions_clearance"
            || self.risk_score > 100
            || self.issued_epoch > now
            || now - self.issued_epoch > 60
            || self.expires_epoch <= now
            || self.expires_epoch > self.issued_epoch + 300
        {
            return Err("screening scope freshness or coverage rejected");
        }
        UnparsedPublicKey::new(&signature::ED25519, public)
            .verify(&self.bytes()?, &unhex(&self.signature)?)
            .map_err(|_| "screening signature rejected")?;
        Ok(if self.risk_score < 30 {
            "clear"
        } else if self.risk_score < 80 {
            "review"
        } else {
            "block"
        })
    }
    pub fn public(key: &Ed25519KeyPair) -> Vec<u8> {
        key.public_key().as_ref().to_vec()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
        v.unwrap_or_else(|e| panic!("local screen: {e:?}"))
    }
    #[test]
    fn signed_test_coverage_requires_exact_scope_freshness_and_pinned_key() {
        let key = need(Ed25519KeyPair::from_seed_unchecked(&[0x51; 32]));
        let scope = Scope {
            request_id: Uuid::new_v4(),
            organization_id: Uuid::new_v4(),
            wallet_id: Uuid::new_v4(),
            network: "solana_devnet".into(),
            recipient: "isolated".into(),
            asset: "TEST_USDT".into(),
            amount_raw: "1000001".into(),
        };
        for (score, decision) in [(0, "clear"), (30, "review"), (90, "block")] {
            let signed = need(Signed::issue(scope.clone(), 100, score, &key));
            assert_eq!(
                need(signed.verify(&scope, key.public_key().as_ref(), 101)),
                decision
            );
            assert!(
                signed
                    .verify(&scope, key.public_key().as_ref(), 401)
                    .is_err()
            );
            let mut foreign = scope.clone();
            foreign.organization_id = Uuid::new_v4();
            assert!(
                signed
                    .verify(&foreign, key.public_key().as_ref(), 101)
                    .is_err()
            );
            foreign = scope.clone();
            foreign.network = "base_sepolia".into();
            assert!(
                signed
                    .verify(&foreign, key.public_key().as_ref(), 101)
                    .is_err()
            );
            let mut tampered = signed.clone();
            tampered.risk_score = 1;
            assert!(
                tampered
                    .verify(&scope, key.public_key().as_ref(), 101)
                    .is_err()
            );
        }
    }
}
