//! Retain one non-wallet event key; co-sign only an exact customer-signed burn.
//! This key cannot replace the customer, sign arbitrary bytes, export or fund.
use super::*;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair},
};
use uuid::Uuid;

const DOMAIN: &[u8] = b"AZUMS-CCTP-SOLANA-BURN-EVENT-V1\n";
const MAX_BODY: usize = 4096;

/// Derive the expected context from the immutable authorized tenant journal.
/// Do not derive it from customer JSON or from ciphertext metadata.
#[derive(Clone, Serialize)]
pub struct BurnEventContext {
    pub environment: String,
    pub organization_id: Uuid,
    pub workflow_id: Uuid,
    pub source_transfer_id: Uuid,
    pub unsigned_sha256: String,
}
impl BurnEventContext {
    fn aad(&self) -> Result<Vec<u8>> {
        if self.environment != "staging"
            || self.organization_id.is_nil()
            || self.workflow_id.is_nil()
            || self.source_transfer_id.is_nil()
            || self.unsigned_sha256.len() != 64
            || !self
                .unsigned_sha256
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        {
            return Err("exact staging CCTP event archive context required");
        }
        Ok([
            DOMAIN.to_vec(),
            serde_json::to_vec(self).map_err(|_| "CCTP event context encoding failed")?,
        ]
        .concat())
    }
    fn matches(&self, plan: &SolanaCctpBurn) -> Result<()> {
        if self.unsigned_sha256 != crate::digest(&plan.message()?)
            || plan.base_destination_caller.is_none()
        {
            return Err("event key context differs from exact original customer burn");
        }
        Ok(())
    }
}
/// An event account signer, never a customer wallet or company fee payer key.
/// No serialization, Debug implementation, seed accessor or arbitrary signer.
pub struct BurnEventKey {
    seed: [u8; 32],
}
impl Drop for BurnEventKey {
    fn drop(&mut self) {
        self.seed.fill(0);
    }
}
impl BurnEventKey {
    pub fn generate() -> Result<Self> {
        let mut seed = [0; 32];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| "event key randomness unavailable")?;
        Ok(Self { seed })
    }
    fn pair(&self) -> Result<Ed25519KeyPair> {
        Ed25519KeyPair::from_seed_unchecked(&self.seed).map_err(|_| "event signer unavailable")
    }
    pub fn public_address(&self) -> Result<String> {
        Ok(base58(self.pair()?.public_key().as_ref()))
    }
    /// Persist before customer signing. Only a fresh prepared original can be
    /// frozen; opening it later never renews customer signing authorization.
    pub fn archive(
        &self,
        prepared: &PreparedSolanaBurn,
        secret: &[u8; 32],
        context: &BurnEventContext,
        now: u64,
    ) -> Result<BurnEventArchive> {
        prepared.validate(now)?;
        let plan = prepared.original_burn();
        context.matches(plan)?;
        if self.public_address()? != plan.message_event_account {
            return Err("event key differs from prepared original account");
        }
        let aad = context.aad()?;
        let cipher = key(secret)?;
        let mut nonce = [0; 12];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| "event archive randomness unavailable")?;
        let public_plan =
            serde_json::to_vec(plan).map_err(|_| "original CCTP burn encoding failed")?;
        let mut body = self.seed.to_vec();
        body.extend(public_plan);
        if body.len() > MAX_BODY {
            body.fill(0);
            return Err("CCTP event archive exceeds bound");
        }
        let sealed = cipher.seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(aad),
            &mut body,
        );
        if sealed.is_err() {
            body.fill(0);
            return Err("event archive encryption failed");
        }
        Ok(BurnEventArchive {
            version: 1,
            encrypted_hex: hex(&[nonce.to_vec(), body].concat()),
        })
    }
}
/// Ciphertext alone has no signing authority. It authenticates against a
/// separately supplied exact journal context and its server-held encryption key.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurnEventArchive {
    version: u8,
    encrypted_hex: String,
}
pub struct RetainedBurnEvent {
    key: BurnEventKey,
    original: SolanaCctpBurn,
    context: BurnEventContext,
}
impl RetainedBurnEvent {
    /// Customer signature is verified before the event key is used. The result
    /// is one exact original transaction, not a renewed customer authorization.
    pub fn cosign(&self, customer_signature: &[u8]) -> Result<VerifiedTransaction> {
        self.context.matches(&self.original)?;
        self.original
            .verify_customer_signature(customer_signature)?;
        let event = self.key.pair()?.sign(&self.original.message()?);
        self.original
            .verify_signatures(customer_signature, event.as_ref())
    }
    pub fn metadata(&self) -> Value {
        json!({"environment":self.context.environment,"organization_id":self.context.organization_id,
            "workflow_id":self.context.workflow_id,"source_transfer_id":self.context.source_transfer_id,
            "unsigned_sha256":self.context.unsigned_sha256,"event_account":self.original.message_event_account,
            "authenticated_archive":true,"customer_signature_required":true,"customer_signature_retained":false,
            "fresh_provider_state":false,"customer_authorization_renewed":false,"financial_admission_authorized":false})
    }
}
fn key(secret: &[u8; 32]) -> Result<aead::LessSafeKey> {
    aead::UnboundKey::new(&aead::AES_256_GCM, secret)
        .map(aead::LessSafeKey::new)
        .map_err(|_| "event archive key unavailable")
}
impl BurnEventArchive {
    pub fn open(
        &self,
        secret: &[u8; 32],
        expected: &BurnEventContext,
    ) -> Result<RetainedBurnEvent> {
        if self.version != 1 || self.encrypted_hex.len() > 2 * (12 + 16 + MAX_BODY) {
            return Err("unsupported or oversized event archive");
        }
        let mut bytes = unhex(&self.encrypted_hex)?;
        if bytes.len() < 12 + 16 + 32 || hex(&bytes) != self.encrypted_hex {
            return Err("canonical bounded event archive required");
        }
        let nonce: [u8; 12] = bytes[..12]
            .try_into()
            .map_err(|_| "event archive nonce invalid")?;
        let plain = key(secret)?
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(expected.aad()?),
                &mut bytes[12..],
            )
            .map_err(|_| "event archive authentication failed")?;
        if plain.len() < 32 || plain.len() > MAX_BODY {
            plain.fill(0);
            return Err("event archive body invalid");
        }
        let mut seed = [0; 32];
        seed.copy_from_slice(&plain[..32]);
        let event = BurnEventKey { seed };
        let original = serde_json::from_slice::<SolanaCctpBurn>(&plain[32..]);
        plain.fill(0);
        let original = original.map_err(|_| "original event burn decoding failed")?;
        expected.matches(&original)?;
        if event.public_address()? != original.message_event_account {
            return Err("archived event signer identity differs");
        }
        Ok(RetainedBurnEvent {
            key: event,
            original,
            context: expected.clone(),
        })
    }
}
