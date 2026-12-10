//! Isolated accepted-observation archive vectors, no RPC or financial execution.
use super::*;
use crate::native::cctp::tests::{emitted, message, need, setup, signed};
fn fixture() -> (SourceBurn, SourceArchiveContext) {
    let transaction_id = base58(&[71; 64]);
    let source = SourceBurn {
        message: need(MessageBytes::parse(&emitted())),
        transaction_id: transaction_id.clone(),
        evidence: json!({"basis":"isolated_protocol_vector","slot":100,"genuine_provider_acceptance":false}),
    };
    let context = SourceArchiveContext {
        environment: "staging".into(),
        organization_id: Uuid::new_v4(),
        workflow_id: Uuid::new_v4(),
        source_transfer_id: Uuid::new_v4(),
        source_network: Network::SolanaDevnet,
        source_transaction_id: transaction_id,
    };
    (source, context)
}
#[test]
fn recovered_source_preserves_its_exact_original_document_without_refreshing_attesters() {
    let (source, context) = fixture();
    let secret = [7u8; 32];
    let archive = need(source.archive(&secret, &context));
    let decoded: SourceArchive = need(serde_json::from_slice(&need(serde_json::to_vec(&archive))));
    let recovered = need(decoded.open(&secret, &context));
    assert_eq!(recovered.original().document(), source.document());
    assert_eq!(
        recovered.original().message().bytes(),
        source.message().bytes()
    );
    assert_eq!(recovered.metadata()["fresh_provider_state"], false);
    assert_eq!(
        recovered.metadata()["financial_authorization_granted"],
        false
    );
    let (attesters, keys) = setup();
    let raw = message();
    let bound = need(need(MessageBytes::parse(&raw)).bind_source(recovered.original().message()));
    let proof = [signed(&raw, &keys[0]), signed(&raw, &keys[1])].concat();
    need(attesters.verify(&bound, &proof, 1010));
    assert!(
        attesters.verify(&bound, &proof, 1061).is_err(),
        "archived source does not refresh a destination quorum"
    );
}
#[test]
fn altered_keys_contexts_records_and_unaccepted_source_shapes_cannot_recover_proof() {
    let (source, context) = fixture();
    let secret = [8u8; 32];
    let archive = need(source.archive(&secret, &context));
    assert!(archive.open(&[9u8; 32], &context).is_err());
    for field in 0..7 {
        let mut other = context.clone();
        match field {
            0 => other.organization_id = Uuid::new_v4(),
            1 => other.workflow_id = Uuid::new_v4(),
            2 => other.source_transfer_id = Uuid::new_v4(),
            3 => other.environment = "production".into(),
            4 => other.source_transaction_id = base58(&[72; 64]),
            5 => other.source_network = Network::BaseSepolia,
            _ => other.organization_id = Uuid::nil(),
        }
        assert!(archive.open(&secret, &other).is_err(), "{field}");
    }
    let mut value = need(serde_json::to_value(&archive));
    value["version"] = json!(2);
    assert!(
        need(serde_json::from_value::<SourceArchive>(value))
            .open(&secret, &context)
            .is_err()
    );
    let mut changed = need(serde_json::to_value(&archive));
    let mut bytes = need(unhex(need(
        changed["encrypted_hex"].as_str().ok_or("archive"),
    )));
    let end = bytes.len() - 1;
    bytes[end] ^= 1;
    changed["encrypted_hex"] = json!(hex(&bytes));
    assert!(
        need(serde_json::from_value::<SourceArchive>(changed))
            .open(&secret, &context)
            .is_err()
    );
    let second = need(source.archive(&secret, &context));
    assert_ne!(archive.encrypted_hex, second.encrypted_hex);
    let mut unaccepted = source;
    unaccepted.message.raw[12] = 1;
    assert!(
        unaccepted.archive(&secret, &context).is_err(),
        "attested bytes are not original source inclusion"
    );
}

#[test]
fn base_archive_requires_its_exact_original_binding_and_rejects_oversized_or_malformed_records() {
    let (_, mut context) = fixture();
    let mut raw = emitted();
    raw[4..8].copy_from_slice(&6u32.to_be_bytes());
    raw[8..12].copy_from_slice(&5u32.to_be_bytes());
    raw[44..76].copy_from_slice(&need(messenger(Network::BaseSepolia)));
    raw[76..108].copy_from_slice(&need(messenger(Network::SolanaDevnet)));
    raw[152..184].copy_from_slice(&need(base::address_word(crate::balances::BASE_USDC)));
    raw[184..216].fill(73);
    raw[248..280].copy_from_slice(&need(base::address_word(&format!("0x{}", "74".repeat(20)))));
    let transaction_id = format!("0x{}", "ab".repeat(32));
    let mut source = SourceBurn {
        message: need(MessageBytes::parse(&raw)),
        transaction_id: transaction_id.clone(),
        evidence: json!({"basis":"isolated_protocol_vector","genuine_provider_acceptance":false}),
    };
    context.source_network = Network::BaseSepolia;
    context.source_transaction_id = transaction_id;
    let secret = [10; 32];
    let archive = need(source.archive(&secret, &context));
    assert_eq!(
        need(archive.open(&secret, &context)).original().document(),
        source.document()
    );
    let mut other = context.clone();
    other.source_transaction_id = format!("0x{}", "AB".repeat(32));
    assert!(archive.open(&secret, &other).is_err());
    source.evidence["oversized"] = json!("x".repeat(MAX_PAYLOAD));
    assert!(source.archive(&secret, &context).is_err());
    for encrypted_hex in [
        "00".repeat(27),
        "0x00".into(),
        "z".repeat(56),
        "00".repeat(MAX_PAYLOAD + 29),
    ] {
        assert!(
            SourceArchive {
                version: 1,
                encrypted_hex
            }
            .open(&secret, &context)
            .is_err()
        );
    }
    let mut record = need(serde_json::to_value(&archive));
    record["organization_id"] = json!(context.organization_id);
    assert!(
        serde_json::from_value::<SourceArchive>(record).is_err(),
        "an archive cannot supply its trusted tenant context"
    );
}
