//! Native as-of evidence. Issuer signatures never confer custody or upgrade trust.
use crate::{Result, balances, digest};
use data_encoding::HEXLOWER;
use ring::signature::{self, Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use uuid::Uuid;
const DOMAIN: &str = "AZUMS-NATIVE-OUTCOME-V1\n";
pub const MAX_DOCUMENT: usize = 1_048_576;
mod cross_chain;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    ObservedComplete,
    ObservedPartial,
    ObservedDeposit,
    FailedFinalized,
    Uncertain,
    Pending,
    Expired,
    Late,
    Review,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    pub network: String,
    pub asset: String,
    pub token_identifier: String,
    pub decimals: u8,
    pub status: Status,
    pub expected_raw: Option<String>,
    pub observed_raw: Option<String>,
    pub provider_evidence_sha256: Vec<String>,
}
impl Facts {
    fn validate(&self) -> Result<()> {
        let test = self.asset == "TEST_USDT"
            && self.network == "solana_devnet"
            && cfg!(feature = "local-lab");
        let token = if test {
            crate::native::solana_asset::SolanaAsset::LocalUsdt.mint()
        } else {
            match self.network.as_str() {
                "base_sepolia" => balances::BASE_USDC.into(),
                "solana_devnet" => balances::SOL_USDC.into(),
                _ => return Err("uncertified receipt network"),
            }
        };
        if (!test && self.asset != "USDC")
            || self.token_identifier != token
            || self.decimals != 6
            || self.provider_evidence_sha256.len() > 1000
        {
            return Err("receipt asset identity mismatch");
        }
        for amount in [&self.expected_raw, &self.observed_raw]
            .into_iter()
            .flatten()
        {
            balances::decimal(amount, 6)?;
        }
        for hash in &self.provider_evidence_sha256 {
            decode(hash, 32)?;
        }
        let cmp = |a: &str, b: &str| a.len().cmp(&b.len()).then_with(|| a.cmp(b));
        match self.status {
            Status::ObservedComplete | Status::ObservedPartial => {
                let expected = self
                    .expected_raw
                    .as_deref()
                    .filter(|v| *v != "0")
                    .ok_or("payment obligation missing")?;
                let observed = self
                    .observed_raw
                    .as_deref()
                    .filter(|v| *v != "0")
                    .ok_or("observed payment missing")?;
                if self.provider_evidence_sha256.is_empty()
                    || (self.status == Status::ObservedComplete && cmp(observed, expected).is_lt())
                    || (self.status == Status::ObservedPartial && !cmp(observed, expected).is_lt())
                {
                    return Err("payment classification conflicts with exact amounts");
                }
            }
            Status::ObservedDeposit => {
                if self.expected_raw.is_some()
                    || self.observed_raw.as_deref().is_none_or(|v| v == "0")
                    || self.provider_evidence_sha256.is_empty()
                {
                    return Err("deposit is not an invoice settlement");
                }
            }
            Status::FailedFinalized => {
                if self.observed_raw.as_deref() != Some("0")
                    || self.provider_evidence_sha256.is_empty()
                {
                    return Err("failed finalized receipt requires zero transfer evidence");
                }
            }
            Status::Uncertain => {
                if self.observed_raw.is_some() {
                    return Err("uncertain effect cannot assert a transferred amount");
                }
            }
            _ => {}
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BusinessAssertion {
    pub id: Uuid,
    pub actor_id: Uuid,
    pub kind: String,
    pub reference: String,
    pub statement: String,
    pub recorded_at_epoch: u64,
    pub supersedes: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub protocol: String,
    pub receipt_id: Uuid,
    pub organization_id: Uuid,
    pub environment: String,
    pub source_kind: String,
    pub source_id: Uuid,
    pub issued_at_epoch: u64,
    pub issuer_key_id: String,
    pub source_sha256: String,
    pub facts: Facts,
    pub source_record: Value,
    pub business_assertions: Vec<BusinessAssertion>,
    pub as_of_snapshot: bool,
    pub independent_finality_certified: bool,
    pub customer_ledger_credit_verified: bool,
    pub business_fulfillment_verified: bool,
    pub financial_credit_created: bool,
}
impl Document {
    pub fn validate(&self, org: Uuid, environment: &str, source: Uuid) -> Result<()> {
        if self.protocol != "azums.native-outcome.v1"
            || environment != "staging"
            || self.environment != environment
            || self.organization_id != org
            || self.source_id != source
            || self.receipt_id.is_nil()
            || org.is_nil()
            || source.is_nil()
            || !matches!(
                self.source_kind.as_str(),
                "checkout" | "transfer" | "deposit" | "cross_chain"
            )
            || !self.as_of_snapshot
            || self.independent_finality_certified
            || self.customer_ledger_credit_verified
            || self.business_fulfillment_verified
            || self.financial_credit_created
            || self.business_assertions.len() > 100
        {
            return Err("receipt context or trust boundary differs");
        }
        decode(&self.issuer_key_id, 32)?;
        let source =
            serde_json::json!({"record":self.source_record,"assertions":self.business_assertions});
        if self.source_sha256 != digest(source.to_string().as_bytes()) {
            return Err("source snapshot digest differs");
        }
        self.facts.validate()?;
        if self.source_kind == "cross_chain" {
            cross_chain::validate(self)?;
        }
        let mut seen = std::collections::BTreeMap::new();
        let mut superseded = std::collections::BTreeSet::new();
        for assertion in &self.business_assertions {
            if assertion.id.is_nil()
                || assertion.actor_id.is_nil()
                || !matches!(
                    assertion.kind.as_str(),
                    "customer_ledger_credit" | "business_fulfillment"
                )
                || assertion.reference.trim().is_empty()
                || assertion.reference.len() > 160
                || assertion.statement.trim().is_empty()
                || assertion.statement.len() > 2000
                || assertion
                    .reference
                    .chars()
                    .chain(assertion.statement.chars())
                    .any(char::is_control)
                || seen.contains_key(&assertion.id)
                || assertion.recorded_at_epoch > self.issued_at_epoch
            {
                return Err("invalid attributed business assertion");
            }
            if let Some(previous) = assertion.supersedes
                && (seen.get(&previous) != Some(&assertion.kind) || !superseded.insert(previous))
            {
                return Err("assertion correction must preserve one original lineage");
            }
            seen.insert(assertion.id, assertion.kind.clone());
        }
        Ok(())
    }
}
fn decode(s: &str, n: usize) -> Result<Vec<u8>> {
    if s.len() != n * 2 {
        return Err("bounded canonical receipt key or digest required");
    }
    HEXLOWER
        .decode(s.as_bytes())
        .map_err(|_| "canonical lowercase receipt hex required")
}
pub struct Issuer {
    key: Ed25519KeyPair,
    environment: String,
}
impl Issuer {
    /// Provision a company evidence key, unrelated to customer wallet authority.
    /// The caller must provide a new path in its private credential directory.
    pub fn generate(path: &Path) -> Result<String> {
        use ring::rand::{SecureRandom, SystemRandom};
        use std::io::Write;
        let mut seed = [0u8; 32];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| "receipt issuer entropy unavailable")?;
        let issuer = Self::from_seed("staging", &seed)?;
        let document = serde_json::json!({"purpose":"AZUMS_NATIVE_RECEIPTS","environment":"staging","seed_hex":HEXLOWER.encode(&seed),"public_key":issuer.public_key()});
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(path)
            .map_err(|_| "new private receipt issuer path required")?;
        file.write_all(document.to_string().as_bytes())
            .map_err(|_| "private receipt issuer write failed")?;
        file.sync_all()
            .map_err(|_| "private receipt issuer persistence failed")?;
        Ok(issuer.public_key())
    }
    pub fn from_seed(environment: &str, seed: &[u8]) -> Result<Self> {
        if environment != "staging" {
            return Err("native issuer is staging-only until separate acceptance");
        }
        Ok(Self {
            key: Ed25519KeyPair::from_seed_unchecked(seed)
                .map_err(|_| "invalid receipt issuer key")?,
            environment: environment.into(),
        })
    }
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Settings {
            purpose: String,
            environment: String,
            seed_hex: String,
            public_key: String,
        }
        use std::io::Read;
        let mut raw = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "receipt issuer unavailable")?
            .take(4097)
            .read_to_end(&mut raw)
            .map_err(|_| "receipt issuer unavailable")?;
        if raw.len() > 4096 {
            return Err("bounded receipt issuer settings required");
        }
        let value: Settings =
            serde_json::from_slice(&raw).map_err(|_| "invalid receipt issuer settings")?;
        if value.purpose != "AZUMS_NATIVE_RECEIPTS" || value.environment != environment {
            return Err("receipt issuer purpose or deployment differs");
        }
        let issuer = Self::from_seed(environment, &decode(&value.seed_hex, 32)?)?;
        if value.public_key != issuer.public_key() {
            return Err("receipt issuer trust key differs");
        }
        Ok(issuer)
    }
    pub fn public_key(&self) -> String {
        HEXLOWER.encode(self.key.public_key().as_ref())
    }
    pub fn key_id(&self) -> String {
        digest(self.key.public_key().as_ref())
    }
    pub fn issue(&self, document: Document) -> Result<Signed> {
        document.validate(
            document.organization_id,
            &self.environment,
            document.source_id,
        )?;
        if document.issuer_key_id != self.key_id() {
            return Err("receipt issuer identity mismatch");
        }
        let bytes = serde_json::to_string(&document).map_err(|_| "receipt encoding failed")?;
        if bytes.len() > MAX_DOCUMENT {
            return Err("receipt document exceeds bound");
        }
        let signature = HEXLOWER.encode(
            self.key
                .sign(format!("{DOMAIN}{bytes}").as_bytes())
                .as_ref(),
        );
        Ok(Signed {
            document,
            document_bytes: bytes,
            issuer_public_key: self.public_key(),
            signature_algorithm: "Ed25519".into(),
            signature,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Signed {
    pub document: Document,
    pub document_bytes: String,
    pub issuer_public_key: String,
    pub signature_algorithm: String,
    pub signature: String,
}
impl Signed {
    pub fn verify(
        &self,
        org: Uuid,
        environment: &str,
        source: Uuid,
        source_kind: &str,
        trusted_key: &str,
    ) -> Result<()> {
        if self.document_bytes.len() > MAX_DOCUMENT {
            return Err("receipt document exceeds bound");
        }
        self.document.validate(org, environment, source)?;
        if self.document.source_kind != source_kind {
            return Err("receipt source kind differs");
        }
        let key = decode(trusted_key, 32)?;
        if self.issuer_public_key != trusted_key
            || self.document.issuer_key_id != digest(&key)
            || self.signature_algorithm != "Ed25519"
            || self.document_bytes
                != serde_json::to_string(&self.document).map_err(|_| "receipt encoding failed")?
        {
            return Err("receipt differs from externally trusted context");
        }
        signature::UnparsedPublicKey::new(&signature::ED25519, key)
            .verify(
                format!("{DOMAIN}{}", self.document_bytes).as_bytes(),
                &decode(&self.signature, 64)?,
            )
            .map_err(|_| "native receipt signature invalid")
    }
}
#[cfg(test)]
mod tests;
