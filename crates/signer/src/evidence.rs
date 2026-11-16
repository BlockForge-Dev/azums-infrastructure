//! An Azums as-of statement. A signature never upgrades fixture/customer claims.
use crate::{decode, public};
use ring::signature::{self, Ed25519KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
pub const PROTOCOL: &str = "azums-outcome-receipt-v1";
pub const DOMAIN: &str = "AZUMS-OUTCOME-RECEIPT-V1\n";
pub const MAX_BUNDLE: usize = 1_048_576;
pub fn hash(v: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(&Sha256::digest(v))
}
pub fn key_id(key: &str) -> Result<String, &'static str> {
    Ok(hash(&decode(key, 32)?))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub protocol: String,
    pub receipt_id: Uuid,
    pub organization_id: Uuid,
    pub environment: String,
    pub obligation_id: Uuid,
    pub outcome_revision: i64,
    pub assessment_revision: i64,
    pub assessment_sha256: String,
    pub summary_sha256: String,
    pub bundle_sha256: String,
    pub reconciliation_sha256: String,
    pub issued_at_epoch: i64,
    pub issuer_key_id: String,
    pub as_of_only: bool,
    pub native_chain_verified: bool,
    pub actual_erp_delivery_verified: bool,
    pub actual_invoice_settled: bool,
    pub financial_credit_created: bool,
}
impl Statement {
    pub fn validate(&self, env: &str) -> Result<(), &'static str> {
        if self.protocol != PROTOCOL
            || !matches!(env, "local" | "sandbox")
            || self.environment != env
            || self.receipt_id.is_nil()
            || self.organization_id.is_nil()
            || self.obligation_id.is_nil()
            || self.outcome_revision < 1
            || self.assessment_revision < 1
            || self.issued_at_epoch < 1
            || !self.as_of_only
            || self.native_chain_verified
            || self.actual_erp_delivery_verified
            || self.actual_invoice_settled
            || self.financial_credit_created
        {
            return Err("invalid as-of receipt statement or promoted trust claim");
        }
        for h in [
            &self.assessment_sha256,
            &self.summary_sha256,
            &self.bundle_sha256,
            &self.reconciliation_sha256,
            &self.issuer_key_id,
        ] {
            decode(h, 32)?;
        }
        Ok(())
    }
    pub fn document(&self) -> Result<String, &'static str> {
        serde_json::to_string(self).map_err(|_| "statement serialization unavailable")
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Signed {
    pub statement: Statement,
    pub statement_document: String,
    pub issuer_public_key: String,
    pub signature_algorithm: String,
    pub signature: String,
}
impl Signed {
    pub fn issue(
        statement: Statement,
        key: &Ed25519KeyPair,
        env: &str,
    ) -> Result<Self, &'static str> {
        statement.validate(env)?;
        let public_key = public(key);
        if statement.issuer_key_id != key_id(&public_key)? {
            return Err("receipt issuer key mismatch");
        }
        let document = statement.document()?;
        let message = format!("{DOMAIN}{document}");
        let signature = data_encoding::HEXLOWER.encode(key.sign(message.as_bytes()).as_ref());
        Ok(Self {
            statement,
            statement_document: document,
            issuer_public_key: public_key,
            signature_algorithm: "Ed25519".into(),
            signature,
        })
    }
    pub fn verify(
        &self,
        expected: &Statement,
        trusted_key: &str,
        env: &str,
    ) -> Result<(), &'static str> {
        self.statement.validate(env)?;
        if self.statement != *expected
            || self.statement_document != expected.document()?
            || self.issuer_public_key != trusted_key
            || self.statement.issuer_key_id != key_id(trusted_key)?
            || self.signature_algorithm != "Ed25519"
        {
            return Err("receipt context, canonical document or trust anchor mismatch");
        }
        signature::UnparsedPublicKey::new(&signature::ED25519, decode(trusted_key, 32)?)
            .verify(
                format!("{DOMAIN}{}", self.statement_document).as_bytes(),
                &decode(&self.signature, 64)?,
            )
            .map_err(|_| "receipt issuer signature invalid")
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub ordinal: usize,
    pub source: String,
    pub source_reference: String,
    pub claim_type: String,
    pub trust_level: String,
    pub verifier_version: String,
    pub observed_at_epoch: i64,
    pub observed_at_kind: String,
    pub document: String,
    pub document_sha256: String,
    pub independent_verification: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub protocol: String,
    pub environment: String,
    pub organization_id: Uuid,
    pub obligation: Value,
    pub facts: Vec<Fact>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub statement: Statement,
    pub bundle_document: String,
    pub reconciliation_document: String,
}
pub fn canonical(v: &Value) -> Result<String, &'static str> {
    serde_json::to_string(v).map_err(|_| "canonical JSON unavailable")
}
fn cell(v: &str) -> String {
    let neutralized = if v.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{v}")
    } else {
        v.into()
    };
    format!("\"{}\"", neutralized.replace('"', "\"\""))
}
pub fn reconciliation(bundle: &Bundle, receipt: Uuid) -> Result<String, &'static str> {
    let o = &bundle.obligation;
    let s = &o["summary"];
    let fields = [
        "receipt_id",
        "organization_id",
        "environment",
        "obligation_id",
        "merchant_reference",
        "kind",
        "direction",
        "network_id",
        "asset_id",
        "asset_version",
        "destination_reference",
        "expected_raw",
        "allocated_raw",
        "source_kind",
        "source_id",
        "classification",
        "finalized_raw",
        "pending_raw",
        "late_raw",
        "remaining_raw",
        "overpaid_raw",
        "chain_state",
        "ledger_state",
        "business_state",
        "native_chain_verified",
        "actual_invoice_settled",
    ];
    let mut out = fields.map(cell).join(",") + "\r\n";
    let facts = o["assessment"]["facts"]
        .as_array()
        .ok_or("assessment facts required")?;
    let empty =
        json!({"amount_raw":"0","source":{"kind":"none","id":""},"classification":"unallocated"});
    let rows: Vec<&Value> = if facts.is_empty() {
        vec![&empty]
    } else {
        facts.iter().collect()
    };
    for f in rows {
        let mut values = vec![
            receipt.to_string(),
            bundle.organization_id.to_string(),
            bundle.environment.clone(),
        ];
        for k in [
            "id",
            "merchant_reference",
            "kind",
            "direction",
            "network_id",
            "asset_id",
            "asset_version",
            "destination_reference",
            "amount_raw",
        ] {
            values.push(o[k].as_str().ok_or("obligation string required")?.into());
        }
        values.push(
            f["amount_raw"]
                .as_str()
                .ok_or("allocation string required")?
                .into(),
        );
        for v in [
            &f["source"]["kind"],
            &f["source"]["id"],
            &f["classification"],
            &s["finalized_raw"],
            &s["pending_raw"],
            &s["late_raw"],
            &s["remaining_raw"],
            &s["overpaid_raw"],
            &s["chain_state"],
            &s["ledger_state"],
            &s["business_state"],
        ] {
            values.push(v.as_str().ok_or("reconciliation string required")?.into());
        }
        values.extend(["false".into(), "false".into()]);
        out += &values.iter().map(|v| cell(v)).collect::<Vec<_>>().join(",");
        out += "\r\n";
    }
    Ok(out)
}
impl Material {
    pub fn validate(&self, env: &str) -> Result<Bundle, &'static str> {
        self.statement.validate(env)?;
        if serde_json::to_vec(self)
            .map_err(|_| "receipt material encoding failed")?
            .len()
            > 2_097_152
        {
            return Err("receipt transport body bound exceeded");
        }
        if self.bundle_document.len() > MAX_BUNDLE
            || self.reconciliation_document.len() > 262144
            || hash(self.bundle_document.as_bytes()) != self.statement.bundle_sha256
            || hash(self.reconciliation_document.as_bytes()) != self.statement.reconciliation_sha256
        {
            return Err("receipt material bound or digest mismatch");
        }
        let b: Bundle = serde_json::from_str(&self.bundle_document)
            .map_err(|_| "strict evidence bundle required")?;
        let o = &b.obligation;
        if b.protocol != "azums-evidence-bundle-v1"
            || b.environment != env
            || b.organization_id != self.statement.organization_id
            || o["id"] != self.statement.obligation_id.to_string()
            || o["organization_id"] != b.organization_id.to_string()
            || o["environment"] != env
            || o["revision"] != self.statement.outcome_revision
            || o["assessment_revision"] != self.statement.assessment_revision
            || o["assessment_sha256"] != self.statement.assessment_sha256
            || hash(canonical(&o["assessment"])?.as_bytes()) != self.statement.assessment_sha256
            || hash(canonical(&o["summary"])?.as_bytes()) != self.statement.summary_sha256
            || b.facts.len() > 1000
        {
            return Err("bundle context or assessment mismatch");
        }
        for name in [
            "native_chain_verified",
            "independent_chain_proof",
            "actual_invoice_settled",
            "financial_credit_created",
        ] {
            if o["summary"][name] != false {
                return Err("fixture/customer facts cannot acquire independent verification");
            }
        }
        for (i, f) in b.facts.iter().enumerate() {
            let trust = match f.source.as_str() {
                "customer_ledger" => "AUTHENTICATED_CUSTOMER_ASSERTION",
                "azums_outcome_projection" => "AZUMS_LOCAL_PROJECTION",
                "azums_payout_fixture"
                | "azums_rpc_fixture"
                | "azums_treasury_fixture"
                | "azums_risk_fixture" => "INTERNAL_SIMULATION",
                _ => return Err("uncertified evidence source"),
            };
            if f.ordinal != i
                || f.trust_level != trust
                || f.independent_verification
                || f.verifier_version != "azums-evidence-fixture-v1"
                || f.observed_at_kind != "azums_snapshot_capture"
                || f.observed_at_epoch != self.statement.issued_at_epoch
                || hash(f.document.as_bytes()) != f.document_sha256
                || f.document.len() > MAX_BUNDLE
                || serde_json::from_str::<Value>(&f.document).is_err()
            {
                return Err("evidence fact provenance or digest invalid");
            }
        }
        if self.reconciliation_document != reconciliation(&b, self.statement.receipt_id)? {
            return Err("reconciliation bytes differ from signed snapshot");
        }
        Ok(b)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn statement(key: &str) -> Result<Statement, &'static str> {
        Ok(Statement {
            protocol: PROTOCOL.into(),
            receipt_id: Uuid::new_v4(),
            organization_id: Uuid::new_v4(),
            environment: "local".into(),
            obligation_id: Uuid::new_v4(),
            outcome_revision: 1,
            assessment_revision: 1,
            assessment_sha256: "ab".repeat(32),
            summary_sha256: "cd".repeat(32),
            bundle_sha256: "ef".repeat(32),
            reconciliation_sha256: "01".repeat(32),
            issued_at_epoch: 10,
            issuer_key_id: key_id(key)?,
            as_of_only: true,
            native_chain_verified: false,
            actual_erp_delivery_verified: false,
            actual_invoice_settled: false,
            financial_credit_created: false,
        })
    }
    #[test]
    fn issuer_signature_is_not_a_self_supplied_trust_anchor() -> Result<(), &'static str> {
        let k = Ed25519KeyPair::from_seed_unchecked(&[51; 32]).map_err(|_| "key")?;
        let other = Ed25519KeyPair::from_seed_unchecked(&[52; 32]).map_err(|_| "key")?;
        let s = statement(&public(&k))?;
        let p = Signed::issue(s.clone(), &k, "local")?;
        p.verify(&s, &public(&k), "local")?;
        assert!(p.verify(&s, &public(&other), "local").is_err());
        assert!(p.verify(&s, &public(&k), "sandbox").is_err());
        let mut changed = p.clone();
        changed.statement.bundle_sha256 = "aa".repeat(32);
        assert!(changed.verify(&s, &public(&k), "local").is_err());
        Ok(())
    }
    #[test]
    fn receipt_cannot_promote_fixture_claims() -> Result<(), &'static str> {
        let k = Ed25519KeyPair::from_seed_unchecked(&[53; 32]).map_err(|_| "key")?;
        let mut s = statement(&public(&k))?;
        s.native_chain_verified = true;
        assert!(Signed::issue(s, &k, "local").is_err());
        Ok(())
    }
    #[test]
    fn csv_quotes_and_neutralizes_formula_fields() {
        assert_eq!(cell("=SUM(1,2)"), "\"'=SUM(1,2)\"");
        assert_eq!(cell("a\"b"), "\"a\"\"b\"");
        assert_eq!(cell("9007199254740993"), "\"9007199254740993\"");
    }
}
