//! Modelled ERC-4337 boundary. Never an encoded UserOperation or native signature.
use crate::payout::Template;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const MODEL: &str = "fixture_erc4337_v0_7_transfer_only";
pub const ENTRY_POINT: &str = "fixture_entrypoint_v0_7";
pub const PAYMASTER: &str = "fixture_base_verifying_paymaster";
pub const QUOTED_FEE: u64 = 42_000_000_000_000;
pub const GAS_UNITS: u64 = 210_000;
pub const GAS_PRICE: u64 = 200_000_000;
pub const DOMAIN: &str = "base-paymaster-obligation-v1";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub id: Uuid,
    pub policy_id: Uuid,
    pub policy_revision: i64,
    pub policy_sha256: String,
    pub control_revision: i64,
    pub fee_payer_public_key: String,
    pub account_id: Uuid,
    pub account_revision: i64,
    pub account_sha256: String,
    pub account_model: String,
    pub entry_point_reference: String,
    pub paymaster_reference: String,
    pub call_selector: String,
    pub call_value_wei: String,
    pub modeled_gas_units: u64,
    pub max_fee_per_gas_wei: String,
    pub quoted_fee_wei: String,
    pub fee_ceiling_wei: String,
    pub operation_sha256: String,
    pub budget_day: i64,
    pub expires_at: i64,
}

pub fn operation_digest(t: &Template, g: &Grant) -> Result<String, &'static str> {
    let v = serde_json::json!([
        "azums-base-sponsored-operation-fixture-v1",
        t.environment,
        t.organization_id,
        t.payout_id,
        t.wallet_id,
        t.source_reference,
        t.binding_id,
        t.binding_revision,
        t.control_revision,
        t.customer_public_key,
        t.network_id,
        t.asset_id,
        t.asset_version,
        t.token_identifier,
        t.recipient_reference,
        t.amount_raw,
        t.sequence,
        g.account_id,
        g.account_revision,
        g.account_sha256,
        g.account_model,
        g.entry_point_reference,
        g.paymaster_reference,
        g.call_selector,
        g.call_value_wei,
        g.modeled_gas_units,
        g.max_fee_per_gas_wei,
        g.quoted_fee_wei,
        g.fee_ceiling_wei,
        g.budget_day,
        g.expires_at
    ]);
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&v).map_err(|_| "operation encoding")?)
    ))
}

fn digest(v: &str) -> bool {
    v.len() == 64
        && v.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn liability(ceiling: &str, units: u64, price: &str) -> Option<u64> {
    let cap = ceiling.parse::<u64>().ok()?;
    let gas_price = price.parse::<u64>().ok()?;
    (cap.to_string() == ceiling
        && gas_price.to_string() == price
        && (QUOTED_FEE..=1_000_000_000_000_000_000).contains(&cap)
        && (GAS_UNITS..=1_000_000).contains(&units)
        && (GAS_PRICE..=1_000_000_000_000).contains(&gas_price)
        && units.checked_mul(gas_price)? <= cap)
        .then_some(cap)
}
pub fn validate(t: &Template, g: &Grant, now: i64) -> Result<(), &'static str> {
    crate::decode(&g.fee_payer_public_key, 32)?;
    let cap = liability(
        &g.fee_ceiling_wei,
        g.modeled_gas_units,
        &g.max_fee_per_gas_wei,
    )
    .ok_or("bounded Base gas liability required")?;
    if t.network_id != "base-mainnet"
        || t.asset_id != "USDC_BASE"
        || t.financial_authorization.is_none()
        || t.sponsorship.is_some()
        || g.id.is_nil()
        || g.policy_id.is_nil()
        || g.account_id.is_nil()
        || g.policy_revision < 1
        || g.control_revision < 1
        || g.account_revision < 1
        || !digest(&g.policy_sha256)
        || !digest(&g.account_sha256)
        || g.account_model != MODEL
        || g.entry_point_reference != ENTRY_POINT
        || g.paymaster_reference != PAYMASTER
        || g.call_selector != "a9059cbb"
        || g.call_value_wei != "0"
        || g.quoted_fee_wei != QUOTED_FEE.to_string()
        || g.modeled_gas_units != GAS_UNITS
        || g.max_fee_per_gas_wei != GAS_PRICE.to_string()
        || g.fee_payer_public_key == t.customer_public_key
        || cap > t.max_fee_raw.parse::<u64>().map_err(|_| "fee cap")?
        || g.expires_at < t.expires_at
        || g.expires_at > now + 300
        || g.budget_day != now.div_euclid(86400)
        || g.operation_sha256 != operation_digest(t, g)?
    {
        return Err(
            "eligible Base transfer-only fixture account required; EOA gasless unsupported",
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fee_bounds_are_exact_and_canonical() {
        assert_eq!(
            liability("42000000000000", GAS_UNITS, "200000000"),
            Some(QUOTED_FEE)
        );
        assert_eq!(liability("042000000000000", GAS_UNITS, "200000000"), None);
        assert_eq!(liability("42000000000000", GAS_UNITS, "200000001"), None);
    }
    #[test]
    fn gas_multiplication_and_limits_fail_closed() {
        assert_eq!(
            liability("1000000000000000000", u64::MAX, "200000000"),
            None
        );
        assert_eq!(
            liability("42000000000000", GAS_UNITS, "2000000000000"),
            None
        );
        assert_eq!(
            liability("42000000000000", GAS_UNITS - 1, "200000000"),
            None
        );
    }
    #[test]
    fn context_digests_cannot_be_ambiguous() {
        assert!(digest(&"a".repeat(64)));
        assert!(!digest(&"A".repeat(64)));
        assert!(!digest("0x1234"));
    }
    #[test]
    fn smart_account_scope_and_three_key_authority_bind_the_exact_operation()
    -> Result<(), &'static str> {
        use crate::{
            payout::{Proof, Signed},
            public, sign,
        };
        use ring::{rand::SystemRandom, signature::Ed25519KeyPair};
        let key = || -> Result<Ed25519KeyPair, &'static str> {
            let raw = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "keygen")?;
            Ed25519KeyPair::from_pkcs8(raw.as_ref()).map_err(|_| "keyparse")
        };
        let customer = key()?;
        let provider = key()?;
        let company = key()?;
        let wallet = Uuid::new_v4();
        let asset = azums_registry::asset("USDC_BASE", "2026-11-12.1")?;
        let now = crate::now();
        let mut t:Template=serde_json::from_value(serde_json::json!({
            "protocol":crate::payout::PROTOCOL,"environment":"local","organization_id":Uuid::new_v4(),
            "payout_id":Uuid::new_v4(),"wallet_id":wallet,"source_reference":format!("fixture_provisioned_{}",wallet.simple()),
            "binding_id":Uuid::new_v4(),"binding_revision":1,"control_revision":1,"customer_public_key":public(&customer),
            "network_id":"base-mainnet","asset_id":"USDC_BASE","asset_version":asset.asset_version,"token_identifier":asset.token_identifier,
            "recipient_reference":"fixture_wallet_vendor","amount_raw":"9007199254740993","fee_unit":"wei",
            "estimated_fee_raw":QUOTED_FEE.to_string(),"max_fee_raw":QUOTED_FEE.to_string(),"sequence":0,"fixture_blockhash":null,
            "expires_at":now+120,"scenario":"success",
            "financial_authorization":{"id":Uuid::new_v4(),"policy_id":Uuid::new_v4(),"policy_revision":1,"policy_sha256":"a".repeat(64),"control_revision":1,"expires_at":now+120}
        })).map_err(|_|"template")?;
        let mut g = Grant {
            id: Uuid::new_v4(),
            policy_id: Uuid::new_v4(),
            policy_revision: 1,
            policy_sha256: "a".repeat(64),
            control_revision: 1,
            fee_payer_public_key: public(&company),
            account_id: Uuid::new_v4(),
            account_revision: 1,
            account_sha256: "b".repeat(64),
            account_model: MODEL.into(),
            entry_point_reference: ENTRY_POINT.into(),
            paymaster_reference: PAYMASTER.into(),
            call_selector: "a9059cbb".into(),
            call_value_wei: "0".into(),
            modeled_gas_units: GAS_UNITS,
            max_fee_per_gas_wei: GAS_PRICE.to_string(),
            quoted_fee_wei: QUOTED_FEE.to_string(),
            fee_ceiling_wei: QUOTED_FEE.to_string(),
            operation_sha256: String::new(),
            budget_day: now.div_euclid(86400),
            expires_at: now + 120,
        };
        g.operation_sha256 = operation_digest(&t, &g)?;
        t.base_sponsorship = Some(g);
        t.validate("local", now)?;
        let proof = Proof {
            customer_signature: sign(&customer, "payout-template-v1", &t)?,
            template: t.clone(),
        };
        assert!(Signed::issue(proof.clone(), &provider).is_err());
        let signed = Signed::issue_sponsored(proof.clone(), &provider, &company)?;
        signed.verify(&t, &public(&provider), "local", now)?;
        let mut bad = signed.clone();
        bad.proof.customer_signature = bad
            .fee_signature
            .as_ref()
            .ok_or("fee signature")?
            .signature
            .clone();
        assert!(bad.verify(&t, &public(&provider), "local", now).is_err());
        let mut bad = signed.clone();
        bad.fee_signature.as_mut().ok_or("fee signature")?.signature =
            sign(&company, "solana-fee-obligation-v1", &proof)?;
        assert!(bad.verify(&t, &public(&provider), "local", now).is_err());
        for field in [
            "account_model",
            "entry_point_reference",
            "paymaster_reference",
            "call_selector",
            "call_value_wei",
            "account_sha256",
            "fee_ceiling_wei",
        ] {
            let mut value = serde_json::to_value(&t).map_err(|_| "json")?;
            value["base_sponsorship"][field] = serde_json::json!("unsupported");
            let changed: Template = serde_json::from_value(value).map_err(|_| "json")?;
            assert!(changed.validate("local", now).is_err(), "{field}");
        }
        let mut changed = t.clone();
        changed.amount_raw = "1".into();
        assert!(changed.validate("local", now).is_err());
        let mut changed = t.clone();
        changed.wallet_id = Uuid::new_v4();
        assert!(changed.validate("local", now).is_err());
        Ok(())
    }
}
