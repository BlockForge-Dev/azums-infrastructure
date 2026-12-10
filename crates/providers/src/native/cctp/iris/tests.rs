//! Untrusted response vectors, never a genuine Circle attestation acceptance.
use super::*;
use crate::native::cctp::tests::{emitted, message, need, setup, signed};
fn fixture() -> (SourceBurn, Attesters, Value) {
    let (snapshot, keys) = setup();
    let raw = message();
    let signature = [signed(&raw, &keys[0]), signed(&raw, &keys[1])].concat();
    let source = SourceBurn {
        message: need(MessageBytes::parse(&emitted())),
        transaction_id: base58(&[51; 64]),
        evidence: json!({"isolated":true}),
    };
    let response = json!({"sourceTxHash":source.transaction_id(),"messages":[{"message":format!("0x{}",hex(&raw)),"attestation":format!("0x{}",hex(&signature)),"cctpVersion":2,"status":"complete","decodedMessage":{"amount":"9999999999","recipient":"untrusted"}}]});
    (source, snapshot, response)
}
#[test]
fn untrusted_decoded_fields_cannot_replace_original_bytes_or_current_quorum() {
    let (source, snapshot, value) = fixture();
    let AttestationState::Verified(proof) = need(parse(&value, &source, &snapshot, 1010)) else {
        panic!("native vector must verify");
    };
    assert_eq!(proof.message(), message());
    assert_eq!(proof.document()["destination_mint_verified"], false);
    assert_eq!(
        need(MessageBytes::parse(proof.message())).amount_raw(),
        Ok("1000001".into())
    );
    assert!(parse(&value, &source, &snapshot, 1061).is_err());
    let mut duplicate = value.clone();
    let row = duplicate["messages"][0].clone();
    need(duplicate["messages"].as_array_mut().ok_or("array")).push(row);
    assert!(parse(&duplicate, &source, &snapshot, 1010).is_err());
    for (pointer, wrong) in [
        ("/sourceTxHash", json!(base58(&[52; 64]))),
        ("/messages/0/cctpVersion", json!(1)),
        ("/messages/0/attestation", json!("0x01")),
        ("/messages/0/message", json!("0x01")),
        ("/messages/0/status", json!("forwarded")),
    ] {
        let mut changed = value.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(
            parse(&changed, &source, &snapshot, 1010).is_err(),
            "{pointer}"
        );
    }
}
#[test]
fn pending_or_missing_confirmation_never_becomes_mint_or_a_financial_success() {
    let (source, snapshot, mut value) = fixture();
    value["messages"][0]["status"] = json!("pending_confirmations");
    assert!(matches!(
        need(parse(&value, &source, &snapshot, 1010)),
        AttestationState::Pending
    ));
    value["messages"] = json!([]);
    assert!(matches!(
        need(parse(&value, &source, &snapshot, 1010)),
        AttestationState::Pending
    ));
    assert!(Iris::staging("production").is_err());
    assert!(transaction_hash(Network::BaseSepolia, "https://evil.invalid").is_err());
    assert!(transaction_hash(Network::SolanaDevnet, "../other").is_err());
    assert!(transaction_hash(Network::BaseSepolia, &format!("0x{}", "11".repeat(32))).is_ok());
}
