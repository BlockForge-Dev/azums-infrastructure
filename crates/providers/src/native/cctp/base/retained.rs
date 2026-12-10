//! Serializable original-call data, never a new attestation or admission proof.
use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "operation",
    content = "call",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum RetainedBaseCall {
    Approval {
        sender: String,
        amount_raw: String,
        fees: BaseCctpFees,
    },
    Burn(BaseCctpBurn),
    Mint {
        sender: String,
        fees: BaseCctpFees,
        message_hex: String,
        attestation_hex: String,
    },
}
impl BaseCctpCall {
    pub fn retain_original(&self) -> RetainedBaseCall {
        match &self.purpose {
            Purpose::Approval { amount } => RetainedBaseCall::Approval {
                sender: self.sender.clone(),
                amount_raw: amount.to_string(),
                fees: self.fees.clone(),
            },
            Purpose::Burn(burn) => RetainedBaseCall::Burn(burn.clone()),
            Purpose::Mint {
                message,
                attestation,
            } => RetainedBaseCall::Mint {
                sender: self.sender.clone(),
                fees: self.fees.clone(),
                message_hex: hex(message.bytes()),
                attestation_hex: hex(attestation),
            },
        }
    }
}
impl RetainedBaseCall {
    // Private deterministic reconstruction cannot be borrowed as a fresh
    // provider quote by the financial engine. Actual observation still queries
    // and verifies the original signed transaction and canonical receipt.
    pub(in crate::native::cctp) fn original_call(&self) -> Result<BaseCctpCall> {
        match self {
            Self::Approval {
                sender,
                amount_raw,
                fees,
            } => BaseCctpCall::approval(sender, amount_raw, fees.clone()),
            Self::Burn(burn) => burn.call(),
            Self::Mint {
                sender,
                fees,
                message_hex,
                attestation_hex,
            } => {
                let message = MessageBytes::parse(&unhex(message_hex)?)?;
                let attestation = unhex(attestation_hex)?;
                if message.destination != Network::BaseSepolia
                    || attestation.is_empty()
                    || attestation.len() > 16 * 65
                    || !attestation.len().is_multiple_of(65)
                {
                    return Err("bounded original Base CCTP mint required");
                }
                if !zero(&message.raw[108..140]) && message.raw[108..140] != address_word(sender)? {
                    return Err("original CCTP destination caller differs");
                }
                let call = BaseCctpCall {
                    sender: sender.clone(),
                    fees: fees.clone(),
                    purpose: Purpose::Mint {
                        message,
                        attestation,
                    },
                };
                call.unsigned()?;
                Ok(call)
            }
        }
    }
    /// Verify the attestation encoded in these exact original mint bytes with a
    /// fresh destination quorum and the separately accepted source observation.
    /// This cannot replace it with a new Iris message or grant spending authority.
    pub fn verify_original_mint_attestation(
        &self,
        source: &SourceBurn,
        destination: &Attesters,
        now: u64,
    ) -> Result<VerifiedAttestation> {
        let (message_hex, attestation_hex) = match self {
            Self::Mint {
                message_hex,
                attestation_hex,
                ..
            } => (message_hex, attestation_hex),
            _ => return Err("an exact original Base mint is required"),
        };
        self.original_call()?;
        let message = MessageBytes::parse(&unhex(message_hex)?)?;
        let bound = message.bind_source(source.message())?;
        destination.verify(&bound, &unhex(attestation_hex)?, now)
    }
    pub fn unsigned(&self) -> Result<Vec<u8>> {
        self.original_call()?.unsigned()
    }
    pub fn verify_signature(&self, r: &str, s: &str, v: u8) -> Result<VerifiedTransaction> {
        self.original_call()?.verify_signature(r, s, v)
    }
    pub fn nonce(&self) -> u64 {
        match self {
            Self::Approval { fees, .. } | Self::Mint { fees, .. } => fees.nonce,
            Self::Burn(burn) => burn.fees.nonce,
        }
    }
    pub fn description(&self) -> Result<Value> {
        let call = self.original_call()?;
        let mut doc = call.document()?;
        doc["retained_original"] = json!(true);
        doc["fresh_provider_state"] = json!(false);
        Ok(doc)
    }
}
impl Alchemy {
    pub async fn observe_retained_base_cctp_fee(
        &self,
        original: &RetainedBaseCall,
        signed: &VerifiedTransaction,
    ) -> Result<crate::native::usdc::BaseFeeObservation> {
        self.observe_base_cctp_fee(&original.original_call()?, signed)
            .await
    }
    pub async fn observe_retained_base_cctp_original(
        &self,
        original: &RetainedBaseCall,
        signed: &VerifiedTransaction,
    ) -> Result<BaseCallObservation> {
        self.observe_base_cctp_original(&original.original_call()?, signed)
            .await
    }
    pub async fn observe_retained_base_cctp_burn(
        &self,
        original: &RetainedBaseCall,
        signed: &VerifiedTransaction,
    ) -> Result<SourceBurn> {
        self.observe_base_cctp_burn(&original.original_call()?, signed)
            .await
    }
    pub async fn observe_retained_base_cctp_mint(
        &self,
        original: &RetainedBaseCall,
        signed: &VerifiedTransaction,
    ) -> Result<DestinationMint> {
        self.observe_base_cctp_mint(&original.original_call()?, signed)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::cctp::{
        base::tests::{burn, signature},
        tests::need,
    };
    #[test]
    fn retained_calls_preserve_original_nonce_and_signatures_without_becoming_fresh_provider_proofs()
     {
        let burn = burn();
        let call = need(burn.call());
        let (r, s, v, signed) = signature(&call);
        let original = call.retain_original();
        let decoded: RetainedBaseCall = need(serde_json::from_str(&need(serde_json::to_string(
            &original,
        ))));
        assert_eq!(need(decoded.unsigned()), need(call.unsigned()));
        assert_eq!(
            need(decoded.verify_signature(&r, &s, v)).bytes(),
            signed.bytes()
        );
        assert_eq!(decoded.nonce(), burn.fees.nonce);
        assert_eq!(need(decoded.description())["fresh_provider_state"], false);
        let mut changed = decoded;
        if let RetainedBaseCall::Burn(b) = &mut changed {
            b.fees.nonce += 1;
        }
        assert!(changed.verify_signature(&r, &s, v).is_err());
        let approval = need(BaseCctpCall::approval(&burn.sender, "1000001", burn.fees));
        assert!(
            approval
                .retain_original()
                .verify_signature(&r, &s, v)
                .is_err()
        );
    }
    #[test]
    fn original_mint_recheck_preserves_nonce_and_exact_bytes_and_rejects_stale_or_changed_quorum() {
        use crate::native::cctp::tests::{emitted, message, setup, signed};
        let (attesters, keys) = setup();
        let burn = burn();
        let mut emitted = emitted();
        let mut raw = message();
        let caller = need(address_word(&burn.sender));
        emitted[108..140].copy_from_slice(&caller);
        raw[108..140].copy_from_slice(&caller);
        let source = SourceBurn {
            message: need(MessageBytes::parse(&emitted)),
            transaction_id: base58(&[55; 64]),
            evidence: json!({"genuine_provider_acceptance":false}),
        };
        let bound = need(need(MessageBytes::parse(&raw)).bind_source(source.message()));
        let sigs = [signed(&raw, &keys[0]), signed(&raw, &keys[1])].concat();
        let proof = need(attesters.verify(&bound, &sigs, 1000));
        let call = need(BaseCctpCall::mint(&burn.sender, &proof, burn.fees.clone()));
        let original = call.retain_original();
        let bytes = need(original.unsigned());
        let checked = need(original.verify_original_mint_attestation(&source, &attesters, 1060));
        assert_eq!(checked.message(), raw);
        assert_eq!(checked.attestation(), sigs);
        assert_eq!(need(original.unsigned()), bytes);
        assert_eq!(original.nonce(), burn.fees.nonce);
        let description = need(original.description());
        assert_eq!(description["asset"], "USDC");
        assert_eq!(description["amount_raw"], "999992");
        assert_eq!(description["gross_amount_raw"], "1000001");
        assert_eq!(description["protocol_fee_raw"], "9");
        assert!(
            original
                .verify_original_mint_attestation(&source, &attesters, 1061)
                .is_err()
        );
        let (mut changed, _) = setup();
        changed
            .keys
            .remove(&changed.keys.iter().next().cloned().unwrap_or_default());
        assert!(
            original
                .verify_original_mint_attestation(&source, &changed, 1000)
                .is_err()
        );
        assert!(
            call.retain_original()
                .verify_original_mint_attestation(&source, &attesters, 999)
                .is_err()
        );
        let approval = need(BaseCctpCall::approval(&burn.sender, "1000000", burn.fees));
        assert!(
            approval
                .retain_original()
                .verify_original_mint_attestation(&source, &attesters, 1000)
                .is_err()
        );
    }
}
