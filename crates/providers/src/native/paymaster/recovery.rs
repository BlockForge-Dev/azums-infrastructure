//! Authenticated original-operation recovery. This capability can observe an
//! existing hash; it cannot submit, sign, refresh authority or admit new work.
use super::*;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use uuid::Uuid;

mod admission;
pub use admission::OperationAdmissionArchive;

const DOMAIN: &[u8] = b"AZUMS-BASE-USEROP-ORIGINAL-V1\n";
const MAX_BODY: usize = 12288;

/// Supply this expected binding from the immutable authorized financial journal.
/// Neither a client body nor the encrypted archive supplies its own tenant.
#[derive(Clone, Serialize)]
pub struct OperationArchiveContext {
    pub environment: String,
    pub organization_id: Uuid,
    pub transfer_id: Uuid,
    pub user_operation_hash: String,
}
impl OperationArchiveContext {
    fn aad(&self) -> Result<Vec<u8>> {
        if self.environment != "staging"
            || self.organization_id.is_nil()
            || self.transfer_id.is_nil()
            || azums_base::hex(&self.user_operation_hash, 32)? != self.user_operation_hash
            || unhex(&self.user_operation_hash)?.iter().all(|v| *v == 0)
        {
            return Err("exact staging original-operation context required");
        }
        Ok([
            DOMAIN.to_vec(),
            serde_json::to_vec(self).map_err(|_| "original-operation context encoding failed")?,
        ]
        .concat())
    }
    fn matches(&self, original: &RetainedUserOperation) -> Result<()> {
        if self.user_operation_hash != original.hash() {
            return Err("original operation differs from immutable journal identity");
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    operation: SponsoredUsdcOperation,
    signature_hex: String,
    original_code_review: String,
    original_code_review_sha256: String,
    owner_observation_sha256: String,
    owner_observation_position: u64,
    captured_at_epoch: u64,
}
/// Deliberately has no Deserialize, signing or submission method. Historical
/// code pins remain usable solely for checking the original finalized event.
pub struct RetainedUserOperation {
    pub(super) signed: VerifiedUserOperation,
    pub(super) entry_code_sha256: String,
    body: Body,
}
impl RetainedUserOperation {
    pub fn capture(
        code: &ApprovedAccountCode,
        owned: &OwnedLightAccount,
        signed: &VerifiedUserOperation,
        now: u64,
    ) -> Result<Self> {
        let op = &signed.operation;
        owned.validate(code, &op.owner, &op.account, now)?;
        if owned.nonce() != op.nonce {
            return Err("signed operation differs from the original observed nonce");
        }
        let body = Body {
            operation: op.clone(),
            signature_hex: hex(&signed.signature),
            original_code_review: code.original_document()?,
            original_code_review_sha256: code.fingerprint()?,
            owner_observation_sha256: crate::digest(
                &serde_json::to_vec(&owned.document())
                    .map_err(|_| "owner evidence encoding failed")?,
            ),
            captured_at_epoch: now,
            owner_observation_position: owned.document()["position"]
                .as_u64()
                .ok_or("original owner position missing")?,
        };
        let retained = Self::recover(body)?;
        if retained.entry_code_sha256 != code.entry_code_pin() {
            return Err("original entry code pin changed");
        }
        Ok(retained)
    }
    fn recover(body: Body) -> Result<Self> {
        let bytes = unhex(&body.signature_hex)?;
        if bytes.len() != 66 || bytes[0] != 0 || !matches!(bytes[65], 27 | 28) {
            return Err("exact original LightAccount customer signature required");
        }
        let signed = body.operation.verify_signature(
            &hex(&bytes[1..33]),
            &hex(&bytes[33..65]),
            bytes[65] - 27,
        )?;
        let pin = ApprovedAccountCode::retained_entry_code_pin(
            &body.original_code_review,
            &body.original_code_review_sha256,
            body.captured_at_epoch,
        )?;
        if body.owner_observation_position == 0
            || body.owner_observation_sha256.len() != 64
            || !body
                .owner_observation_sha256
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        {
            return Err("original owner evidence digest required");
        }
        Ok(Self {
            signed,
            entry_code_sha256: pin,
            body,
        })
    }
    pub fn hash(&self) -> String {
        self.signed.hash()
    }
    pub(super) fn owner_position(&self) -> u64 {
        self.body.owner_observation_position
    }
    /// No signature, paymaster data, provider policy or executable RPC body.
    pub fn document(&self) -> Result<Value> {
        Ok(json!({
            "network":"base_sepolia","user_operation_hash":self.hash(),
            "operation":self.signed.operation.document()?,
            "original_code_review_sha256":self.body.original_code_review_sha256,
            "original_owner_observation_sha256":self.body.owner_observation_sha256,
            "captured_at_epoch":self.body.captured_at_epoch,
            "original_document_sha256":crate::digest(&serde_json::to_vec(&self.body).map_err(|_| "original evidence encoding failed")?),
            "fresh_owner_state":false,"financial_authorization_granted":false,
            "signing_authorization_granted":false,"submission_authorized":false,
            "transaction_settlement_verified":false
        }))
    }
    pub fn archive(
        &self,
        secret: &[u8; 32],
        context: &OperationArchiveContext,
    ) -> Result<OperationArchive> {
        let aad = context.aad()?;
        context.matches(self)?;
        let mut body =
            serde_json::to_vec(&self.body).map_err(|_| "original archive encoding failed")?;
        if body.len() > MAX_BODY {
            return Err("original archive exceeds bound");
        }
        let mut nonce = [0; 12];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| "original archive randomness unavailable")?;
        key(secret)?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad),
                &mut body,
            )
            .map_err(|_| "original archive encryption failed")?;
        Ok(OperationArchive {
            version: 1,
            encrypted_hex: hex(&[nonce.as_slice(), body.as_slice()].concat()),
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationArchive {
    version: u8,
    encrypted_hex: String,
}
fn key(secret: &[u8; 32]) -> Result<aead::LessSafeKey> {
    aead::UnboundKey::new(&aead::AES_256_GCM, secret)
        .map(aead::LessSafeKey::new)
        .map_err(|_| "original archive key invalid")
}
impl OperationArchive {
    /// Opening an authenticated historical original does not renew the expired
    /// code review or create a fresh ownership/signature/submission capability.
    pub fn open(
        &self,
        secret: &[u8; 32],
        expected: &OperationArchiveContext,
    ) -> Result<RetainedUserOperation> {
        let aad = expected.aad()?;
        if self.version != 1
            || self.encrypted_hex.len() < 56
            || self.encrypted_hex.len() > 2 * (MAX_BODY + 28)
            || !self
                .encrypted_hex
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        {
            return Err("bounded canonical original archive required");
        }
        let mut bytes = unhex(&self.encrypted_hex)?;
        let nonce: [u8; 12] = bytes[..12]
            .try_into()
            .map_err(|_| "original archive nonce missing")?;
        let plain = key(secret)?
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad),
                &mut bytes[12..],
            )
            .map_err(|_| "original archive authentication failed")?;
        let original = RetainedUserOperation::recover(
            serde_json::from_slice(plain).map_err(|_| "original archive body invalid")?,
        )?;
        expected.matches(&original)?;
        Ok(original)
    }
}

#[cfg(test)]
pub(super) mod tests;
