//! Backend-authenticated recovery of an already accepted source observation.
//! An archive grants no new financial authority and cannot refresh chain state.
use super::*;
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use uuid::Uuid;

const DOMAIN: &[u8] = b"AZUMS-NATIVE-CCTP-SOURCE-ARCHIVE-V1\n";
const MAX_PAYLOAD: usize = 8192;

/// Obtain this expected context from the authorized immutable financial journal,
/// never from a browser body or from the archive being opened.
#[derive(Clone, Serialize)]
pub struct SourceArchiveContext {
    pub environment: String,
    pub organization_id: Uuid,
    pub workflow_id: Uuid,
    pub source_transfer_id: Uuid,
    pub source_network: Network,
    pub source_transaction_id: String,
}
impl SourceArchiveContext {
    fn aad(&self) -> Result<Vec<u8>> {
        if self.environment != "staging"
            || self.organization_id.is_nil()
            || self.workflow_id.is_nil()
            || self.source_transfer_id.is_nil()
        {
            return Err("exact staging source archive context required");
        }
        match self.source_network {
            Network::BaseSepolia => {
                let canonical = azums_base::hex(&self.source_transaction_id, 32)?;
                if self.source_transaction_id != canonical {
                    return Err("canonical source transaction hash required");
                }
            }
            Network::SolanaDevnet => {
                let bytes = azums_solana::base58(&self.source_transaction_id, 64)?;
                if base58(&bytes) != self.source_transaction_id {
                    return Err("canonical source signature required");
                }
            }
        }
        let mut aad = DOMAIN.to_vec();
        aad.extend(serde_json::to_vec(self).map_err(|_| "source archive context encoding failed")?);
        Ok(aad)
    }
    fn matches(&self, source: &SourceBurn) -> Result<()> {
        if source.message.source != self.source_network
            || source.transaction_id != self.source_transaction_id
            || !source.evidence.is_object()
            || !zero(&source.message.raw[12..44])
            || !zero(&source.message.raw[144..148])
            || !zero(&source.message.raw[312..376])
        {
            return Err("accepted source differs from original archive context");
        }
        Ok(())
    }
}

/// Ciphertext only. Deserialization alone can never construct a SourceBurn.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceArchive {
    version: u8,
    encrypted_hex: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    message_hex: String,
    transaction_id: String,
    evidence: Value,
    source_document_sha256: String,
}
/// The exact original as-of observation, distinct from a fresh provider read.
pub struct RecoveredSource {
    original: SourceBurn,
    context: SourceArchiveContext,
    source_document_sha256: String,
}
impl RecoveredSource {
    pub fn original(&self) -> &SourceBurn {
        &self.original
    }
    pub fn metadata(&self) -> Value {
        json!({"organization_id":self.context.organization_id,"workflow_id":self.context.workflow_id,"source_transfer_id":self.context.source_transfer_id,"environment":self.context.environment,"source_document_sha256":self.source_document_sha256,"authenticated_archive":true,"fresh_provider_state":false,"financial_authorization_granted":false,"destination_settlement_verified":false,"independent_finality_certified":false})
    }
}
fn key(bytes: &[u8; 32]) -> Result<aead::LessSafeKey> {
    aead::UnboundKey::new(&aead::AES_256_GCM, bytes)
        .map(aead::LessSafeKey::new)
        .map_err(|_| "source archive encryption configuration failed")
}
fn document_digest(source: &SourceBurn) -> Result<String> {
    Ok(crate::digest(
        &serde_json::to_vec(&source.document())
            .map_err(|_| "source archive evidence encoding failed")?,
    ))
}
impl SourceBurn {
    pub fn archive(
        &self,
        secret: &[u8; 32],
        context: &SourceArchiveContext,
    ) -> Result<SourceArchive> {
        let aad = context.aad()?;
        context.matches(self)?;
        let mut plaintext = serde_json::to_vec(&Body {
            message_hex: hex(self.message.bytes()),
            transaction_id: self.transaction_id.clone(),
            evidence: self.evidence.clone(),
            source_document_sha256: document_digest(self)?,
        })
        .map_err(|_| "source archive encoding failed")?;
        if plaintext.len() > MAX_PAYLOAD {
            return Err("source archive exceeds its finite bound");
        }
        let mut nonce = [0u8; 12];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| "source archive randomness unavailable")?;
        key(secret)?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad),
                &mut plaintext,
            )
            .map_err(|_| "source archive encryption failed")?;
        Ok(SourceArchive {
            version: 1,
            encrypted_hex: hex(&[nonce.as_slice(), plaintext.as_slice()].concat()),
        })
    }
}
impl SourceArchive {
    /// The caller supplies the private backend key and expected journal binding.
    /// A callback, frontend redirect or supplied JSON proof cannot call its way
    /// around authentication. This never contacts a provider or moves funds.
    pub fn open(
        &self,
        secret: &[u8; 32],
        expected: &SourceArchiveContext,
    ) -> Result<RecoveredSource> {
        let aad = expected.aad()?;
        if self.version != 1
            || self.encrypted_hex.len() < 56
            || self.encrypted_hex.len() > 2 * (MAX_PAYLOAD + 28)
            || !self
                .encrypted_hex
                .bytes()
                .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
        {
            return Err("bounded canonical source archive required");
        }
        let mut encrypted = unhex(&self.encrypted_hex)?;
        let nonce: [u8; 12] = encrypted[..12]
            .try_into()
            .map_err(|_| "source archive nonce missing")?;
        let plaintext = key(secret)?
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad),
                &mut encrypted[12..],
            )
            .map_err(|_| "source archive could not be authenticated")?;
        let body: Body =
            serde_json::from_slice(plaintext).map_err(|_| "source archive payload invalid")?;
        let source = SourceBurn {
            message: MessageBytes::parse(&unhex(&body.message_hex)?)?,
            transaction_id: body.transaction_id,
            evidence: body.evidence,
        };
        expected.matches(&source)?;
        if body.source_document_sha256 != document_digest(&source)? {
            return Err("original accepted source document changed");
        }
        Ok(RecoveredSource {
            original: source,
            context: expected.clone(),
            source_document_sha256: body.source_document_sha256,
        })
    }
}

#[cfg(test)]
mod tests;
