//! Retain a genuinely prepared unsigned original before asking the customer to
//! sign. Recovering a late proof does not recreate current submission authority.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prepared {
    operation: SponsoredUsdcOperation,
    original_code_review: String,
    original_code_review_sha256: String,
    owner_observation_sha256: String,
    owner_observation_position: u64,
    captured_at_epoch: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationAdmissionArchive {
    version: u8,
    encrypted_hex: String,
}
fn aad(context: &OperationArchiveContext) -> Result<Vec<u8>> {
    Ok([b"AZUMS-BASE-USEROP-ADMISSION-V1\n".to_vec(), context.aad()?].concat())
}
impl SponsoredOperationQuote {
    pub fn capture_admission(
        &self,
        secret: &[u8; 32],
        context: &OperationArchiveContext,
        code: &ApprovedAccountCode,
        policy: &GasManagerPolicy,
        owned: &OwnedLightAccount,
        now: u64,
    ) -> Result<OperationAdmissionArchive> {
        self.validate(code, policy, owned, now)?;
        let operation = self.original_operation();
        if context.user_operation_hash != format!("0x{}", hex(&operation.hash()?)) {
            return Err("admission differs from its immutable operation context");
        }
        let owner = owned.document();
        let code_document = code.original_document()?;
        let prepared = Prepared {
            operation: operation.clone(),
            original_code_review_sha256: crate::digest(code_document.as_bytes()),
            original_code_review: code_document,
            owner_observation_sha256: crate::digest(
                &serde_json::to_vec(&owner).map_err(|_| "owner evidence encoding failed")?,
            ),
            owner_observation_position: owner["position"]
                .as_u64()
                .ok_or("owner evidence position missing")?,
            captured_at_epoch: now,
        };
        let mut bytes =
            serde_json::to_vec(&prepared).map_err(|_| "admission evidence encoding failed")?;
        if bytes.len() > MAX_BODY {
            return Err("admission evidence exceeds bound");
        }
        let mut nonce = [0; 12];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| "admission randomness unavailable")?;
        key(secret)?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad(context)?),
                &mut bytes,
            )
            .map_err(|_| "admission encryption failed")?;
        Ok(OperationAdmissionArchive {
            version: 1,
            encrypted_hex: hex(&[nonce.as_slice(), bytes.as_slice()].concat()),
        })
    }
}
impl OperationAdmissionArchive {
    /// An exact original customer proof may arrive after the admission review
    /// expires. Preserve it for original reconciliation; this returns no fresh
    /// owner snapshot, provider quote, financial admission or submission permit.
    pub fn accept_original_signature(
        &self,
        secret: &[u8; 32],
        context: &OperationArchiveContext,
        r: &str,
        s: &str,
        parity: u8,
    ) -> Result<RetainedUserOperation> {
        if self.version != 1
            || !(56..=2 * (MAX_BODY + 28)).contains(&self.encrypted_hex.len())
            || !self
                .encrypted_hex
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        {
            return Err("bounded canonical admission archive required");
        }
        let mut bytes = unhex(&self.encrypted_hex)?;
        let nonce: [u8; 12] = bytes[..12]
            .try_into()
            .map_err(|_| "admission nonce missing")?;
        let plaintext = key(secret)?
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad(context)?),
                &mut bytes[12..],
            )
            .map_err(|_| "admission archive authentication failed")?;
        let original: Prepared =
            serde_json::from_slice(plaintext).map_err(|_| "admission evidence invalid")?;
        let signature = original.operation.verify_signature(r, s, parity)?;
        if signature.hash() != context.user_operation_hash {
            return Err("original signature context differs");
        }
        let retained = RetainedUserOperation::recover(Body {
            operation: original.operation,
            signature_hex: hex(&signature.signature),
            original_code_review: original.original_code_review,
            original_code_review_sha256: original.original_code_review_sha256,
            owner_observation_sha256: original.owner_observation_sha256,
            owner_observation_position: original.owner_observation_position,
            captured_at_epoch: original.captured_at_epoch,
        })?;
        context.matches(&retained)?;
        Ok(retained)
    }
}

#[cfg(test)]
mod tests;
