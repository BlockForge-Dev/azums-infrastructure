//! Synthetic unsigned/signed protocol vectors; no financial provider requests.
use super::*;
use crate::native::cctp::tests::need;
use secp256k1::SecretKey;

pub(super) fn burn() -> BaseCctpBurn {
    let key = need(SecretKey::from_byte_array([41; 32]));
    BaseCctpBurn {
        sender: ethereum_public_address(&PublicKey::from_secret_key(
            &Secp256k1::signing_only(),
            &key,
        )),
        solana_token_account: base58(&[42; 32]),
        solana_destination_caller: Some(base58(&[43; 32])),
        amount_raw: "1000001".into(),
        max_protocol_fee_raw: "100".into(),
        fees: BaseCctpFees {
            nonce: 7,
            gas_price_wei: "10000000".into(),
            gas_limit: 500000,
        },
    }
}
pub(super) fn emitted(burn: &BaseCctpBurn) -> Vec<u8> {
    let mut raw = vec![0; 376];
    raw[..4].copy_from_slice(&1u32.to_be_bytes());
    raw[4..8].copy_from_slice(&6u32.to_be_bytes());
    raw[8..12].copy_from_slice(&5u32.to_be_bytes());
    raw[44..76].copy_from_slice(&need(address_word(BASE_MESSENGER)));
    raw[76..108].copy_from_slice(&need(solana_public(SOL_MESSENGER)));
    if let Some(v) = &burn.solana_destination_caller {
        raw[108..140].copy_from_slice(&need(solana_public(v)));
    }
    raw[140..144].copy_from_slice(&2000u32.to_be_bytes());
    raw[148..152].copy_from_slice(&1u32.to_be_bytes());
    raw[152..184].copy_from_slice(&need(address_word(crate::balances::BASE_USDC)));
    raw[184..216].copy_from_slice(&need(solana_public(&burn.solana_token_account)));
    raw[216..248].copy_from_slice(&uint_word(need(exact_units(&burn.amount_raw, false))));
    raw[248..280].copy_from_slice(&need(address_word(&burn.sender)));
    raw[280..312].copy_from_slice(&uint_word(need(exact_units(
        &burn.max_protocol_fee_raw,
        true,
    ))));
    raw
}
pub(super) fn signature(call: &BaseCctpCall) -> (String, String, u8, VerifiedTransaction) {
    let key = need(SecretKey::from_byte_array([41; 32]));
    let s = Secp256k1::signing_only()
        .sign_ecdsa_recoverable(Message::from_digest(keccak(&need(call.unsigned()))), &key);
    let (v, raw) = s.serialize_compact();
    let r = hex(&raw[..32]);
    let s = hex(&raw[32..]);
    let v = i32::from(v) as u8;
    let verified = need(call.verify_signature(&r, &s, v));
    (r, s, v, verified)
}
#[test]
fn finite_fixed_approval_burn_and_source_message_are_exact_customer_calls() {
    let burn = burn();
    let call = need(burn.call());
    let data = need(call.calldata());
    assert_eq!(data.len(), 4 + 7 * 32);
    assert_eq!(
        &data[..4],
        &keccak(b"depositForBurn(uint256,uint32,bytes32,address,bytes32,uint256,uint32)")[..4]
    );
    assert_eq!(need(uint64_word(&data[4..36])), 1000001);
    assert_eq!(need(uint64_word(&data[36..68])), 5);
    assert_eq!(
        &data[68..100],
        need(solana_public(&burn.solana_token_account))
    );
    assert_eq!(call.target(), BASE_MESSENGER);
    assert_eq!(
        need(call.document())["signing_authorization_granted"],
        false
    );
    need(burn.bind_message(&emitted(&burn)));
    let (r, s, v, signed) = signature(&call);
    assert_eq!(signed.network(), Network::BaseSepolia);
    for field in ["amount", "recipient", "caller", "fee", "nonce", "gas"] {
        let mut changed = burn.clone();
        match field {
            "amount" => changed.amount_raw = "1000002".into(),
            "recipient" => changed.solana_token_account = base58(&[44; 32]),
            "caller" => changed.solana_destination_caller = None,
            "fee" => changed.max_protocol_fee_raw = "101".into(),
            "nonce" => changed.fees.nonce += 1,
            _ => changed.fees.gas_limit += 1,
        }
        assert!(
            need(changed.call()).verify_signature(&r, &s, v).is_err(),
            "{field}"
        );
    }
    let approval = need(BaseCctpCall::approval(
        &burn.sender,
        "1000001",
        burn.fees.clone(),
    ));
    assert_eq!(approval.target(), crate::balances::BASE_USDC);
    let approve_data = need(approval.calldata());
    assert_eq!(approve_data.len(), 68);
    assert_eq!(&approve_data[..4], &[9, 94, 167, 179]);
    assert_eq!(&approve_data[4..36], need(address_word(BASE_MESSENGER)));
    assert_eq!(need(uint64_word(&approve_data[36..])), 1000001);
    assert!(approval.verify_signature(&r, &s, v).is_err());
    need(BaseCctpCall::approval(&burn.sender, "0", burn.fees.clone()));
    assert!(
        BaseCctpCall::approval(&burn.sender, &u64::MAX.to_string(), burn.fees.clone()).is_err()
    );
}
#[test]
fn source_message_binding_rejects_a_substitute_burn_and_invalid_financial_inputs() {
    let burn = burn();
    let original = emitted(&burn);
    for offset in [
        0, 4, 8, 12, 44, 76, 108, 140, 144, 152, 184, 216, 248, 280, 312, 344,
    ] {
        let mut raw = original.clone();
        raw[offset] ^= 255;
        // Version is checked against the trusted transmitter snapshot by the
        // observer, rather than assumed from the protocol's marketing name.
        if offset != 0 {
            assert!(burn.bind_message(&raw).is_err(), "{offset}");
        }
    }
    for (amount, fee) in [
        ("0", "0"),
        ("010", "0"),
        ("100000001", "0"),
        ("10", "10"),
        ("10", "11"),
    ] {
        let mut b = burn.clone();
        b.amount_raw = amount.into();
        b.max_protocol_fee_raw = fee.into();
        assert!(b.call().is_err());
    }
    let mut b = burn.clone();
    b.fees.gas_limit = 2_000_001;
    assert!(b.call().is_err());
    let mut b = burn;
    b.fees.gas_price_wei = "1000000000001".into();
    assert!(b.call().is_err());
}
#[test]
fn mint_abi_binds_verified_message_and_attestation_without_claiming_source_or_credit() {
    let b = burn();
    // An isolated verified protocol vector, never an externally accepted burn.
    let mut message = crate::native::cctp::tests::message();
    message[108..140].copy_from_slice(&need(address_word(&b.sender)));
    let verified = VerifiedAttestation {
        message: need(MessageBytes::parse(&message)),
        attestation: vec![5; 130],
        emitted_sha256: "isolated".into(),
        destination_snapshot: json!({"isolated":true}),
    };
    let call = need(BaseCctpCall::mint(&b.sender, &verified, b.fees.clone()));
    assert_eq!(call.target(), BASE_TRANSMITTER);
    let data = need(call.calldata());
    assert_eq!(&data[..4], &keccak(b"receiveMessage(bytes,bytes)")[..4]);
    assert_eq!(need(uint64_word(&data[4..36])), 64);
    assert_eq!(need(uint64_word(&data[36..68])), 480);
    assert_eq!(need(uint64_word(&data[68..100])), 376);
    assert_eq!(&data[100..476], verified.message());
    assert!(data[476..484].iter().all(|v| *v == 0));
    assert_eq!(need(uint64_word(&data[484..516])), 130);
    assert_eq!(&data[516..646], verified.attestation());
    let _ = signature(&call);
    assert!(
        BaseCctpCall::mint(
            "0x1111111111111111111111111111111111111111",
            &verified,
            b.fees.clone()
        )
        .is_err()
    );
    assert_eq!(need(call.document())["destination_mint_verified"], false);
}
