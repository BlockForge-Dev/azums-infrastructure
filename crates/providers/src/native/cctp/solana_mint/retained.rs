//! Untrusted original-call data for encrypted/database retention. This is not a
//! fresh RPC observation, attester proof, financial admission or signing grant.
//! Actual settlement still requires the exact signed transaction and live RPC.
use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedSolanaMint {
    owner: String,
    message_hex: String,
    attestation_hex: String,
    fee_owner: String,
    recent_blockhash: String,
    last_valid_block_height: u64,
    prepared_slot: u64,
    prepared_at: u64,
    preparation_sha256: String,
}
impl SolanaCctpMint {
    pub fn retain_original(&self) -> RetainedSolanaMint {
        RetainedSolanaMint {
            owner: self.owner.clone(),
            message_hex: hex(self.message.bytes()),
            attestation_hex: hex(&self.attestation),
            fee_owner: self.fee.owner.clone(),
            recent_blockhash: self.recent_blockhash.clone(),
            last_valid_block_height: self.last_valid_block_height,
            prepared_slot: self.observed_slot,
            prepared_at: self.observed_at,
            preparation_sha256: self.state_sha256.clone(),
        }
    }
}
impl RetainedSolanaMint {
    // Rebuilds deterministic ORIGINAL bytes, without refreshing their blockhash,
    // querying a new owner or promoting retained balances to current liquidity.
    // The frame is private and never usable as a fresh financial quote by callers.
    fn original_frame(&self) -> Result<SolanaCctpMint> {
        let message = MessageBytes::parse(&unhex(&self.message_hex)?)?;
        let attestation = unhex(&self.attestation_hex)?;
        if message.destination != Network::SolanaDevnet
            || self.prepared_slot == 0
            || self.prepared_at == 0
            || self.preparation_sha256.len() != 64
            || unhex(&self.preparation_sha256)?.len() != 32
            || attestation.len() > 16 * 65
        {
            return Err("bounded exact retained CCTP mint call required");
        }
        let addresses = Addresses::derive(&message, &self.fee_owner)?;
        let plan = SolanaCctpMint {
            owner: self.owner.clone(),
            message,
            attestation,
            recipient: Token {
                address: addresses.recipient.clone(),
                owner: self.owner.clone(),
                amount: 0,
            },
            fee: Token {
                address: addresses.fee.clone(),
                owner: self.fee_owner.clone(),
                amount: 0,
            },
            custody: Token {
                address: addresses.custody.clone(),
                owner: addresses.minter.clone(),
                amount: 0,
            },
            addresses,
            recent_blockhash: self.recent_blockhash.clone(),
            last_valid_block_height: self.last_valid_block_height,
            observed_slot: self.prepared_slot,
            observed_at: self.prepared_at,
            state_sha256: self.preparation_sha256.clone(),
            payer_balance: 0,
        };
        plan.message()?;
        Ok(plan)
    }
    pub fn message(&self) -> Result<Vec<u8>> {
        self.original_frame()?.message()
    }
    pub fn verify_signature(&self, signature: &[u8]) -> Result<VerifiedTransaction> {
        self.original_frame()?.verify_signature(signature)
    }
    pub fn description(&self) -> Result<Value> {
        let plan = self.original_frame()?;
        Ok(
            json!({"network":"solana_devnet","sender":self.owner,"recipient_token_account":plan.addresses.recipient,"amount_raw":plan.message.net_amount_raw()?,"asset":"USDC","decimals":6,"purpose":"cctp_mint","unsigned_sha256":crate::digest(&plan.message()?),"recorded_preparation_slot":self.prepared_slot,"fresh_provider_state":false,"financial_admission_authorized":false,"signing_authorization_granted":false}),
        )
    }
}
impl Alchemy {
    pub async fn observe_retained_solana_cctp_original(
        &self,
        original: &RetainedSolanaMint,
        signed: &VerifiedTransaction,
    ) -> Result<SolanaCallObservation> {
        self.observe_solana_cctp_destination_original(&original.original_frame()?, signed)
            .await
    }
    pub async fn observe_retained_solana_cctp_mint(
        &self,
        original: &RetainedSolanaMint,
        signed: &VerifiedTransaction,
    ) -> Result<DestinationMint> {
        self.observe_solana_cctp_mint(&original.original_frame()?, signed)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::cctp::{solana_mint::accounts::tests::fixture, tests::need};
    #[test]
    fn retained_original_binds_exact_signatures_without_requiring_new_liquidity_or_authorization() {
        let fixture = fixture();
        let message = need(fixture.plan.message());
        let signature = fixture.key.sign(&message);
        let original = fixture.plan.retain_original();
        let encoded = need(serde_json::to_string(&original));
        let decoded: RetainedSolanaMint = need(serde_json::from_str(&encoded));
        assert_eq!(need(decoded.message()), message);
        let old = need(fixture.plan.verify_signature(signature.as_ref()));
        assert_eq!(
            need(decoded.verify_signature(signature.as_ref())).bytes(),
            old.bytes()
        );
        let document = need(decoded.description());
        assert_eq!(document["fresh_provider_state"], false);
        assert_eq!(document["financial_admission_authorized"], false);
        assert!(!encoded.contains("payer_balance"));
        let mut changed = decoded;
        changed.recent_blockhash = base58(&[97; 32]);
        assert_ne!(need(changed.message()), message);
        assert!(changed.verify_signature(signature.as_ref()).is_err());
    }
}
