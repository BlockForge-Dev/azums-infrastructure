//! Synthetic native protocol vectors only. No Circle/Alchemy request or funds.
use super::*;
use secp256k1::SecretKey;

#[track_caller]
pub(super) fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("isolated CCTP protocol vector: {e:?}"),
    }
}
fn write_u32(raw: &mut [u8], offset: usize, n: u32) {
    raw[offset..offset + 4].copy_from_slice(&n.to_be_bytes());
}
fn write_u64_word(raw: &mut [u8], offset: usize, n: u64) {
    raw[offset..offset + 32].fill(0);
    raw[offset + 24..offset + 32].copy_from_slice(&n.to_be_bytes());
}
pub(super) fn emitted() -> Vec<u8> {
    let mut raw = vec![0; 376];
    write_u32(&mut raw, 0, 1);
    write_u32(&mut raw, 4, 5);
    write_u32(&mut raw, 8, 6);
    raw[44..76].copy_from_slice(&need(solana_public(SOL_MESSENGER)));
    raw[88..108].copy_from_slice(&need(evm_address(BASE_MESSENGER)));
    write_u32(&mut raw, 140, 2000);
    write_u32(&mut raw, 148, 1);
    raw[152..184].copy_from_slice(&need(solana_public(crate::balances::SOL_USDC)));
    raw[196..216].fill(11);
    write_u64_word(&mut raw, 216, 1_000_001);
    raw[248..280].fill(12);
    write_u64_word(&mut raw, 280, 100);
    raw
}
pub(super) fn message() -> Vec<u8> {
    let mut raw = emitted();
    raw[12..44].fill(13);
    write_u32(&mut raw, 144, 2000);
    write_u64_word(&mut raw, 312, 9);
    raw
}
fn bound() -> BoundMessage {
    need(need(MessageBytes::parse(&message())).bind_source(&need(MessageBytes::parse(&emitted()))))
}
fn signer(n: u8) -> SecretKey {
    need(SecretKey::from_byte_array([n; 32]))
}
fn address(k: &SecretKey) -> Vec<u8> {
    let key = PublicKey::from_secret_key(&Secp256k1::signing_only(), k);
    let point = key.serialize_uncompressed();
    keccak(&point[1..])[12..].to_vec()
}
pub(super) fn signed(raw: &[u8], key: &SecretKey) -> Vec<u8> {
    let s =
        Secp256k1::signing_only().sign_ecdsa_recoverable(Message::from_digest(keccak(raw)), key);
    let (v, bytes) = s.serialize_compact();
    let mut result = bytes.to_vec();
    result.push(27 + i32::from(v) as u8);
    result
}
pub(super) fn setup() -> (Attesters, Vec<SecretKey>) {
    let mut keys = vec![signer(21), signer(22), signer(23)];
    keys.sort_by_key(address);
    let snapshot = Attesters {
        network: Network::BaseSepolia,
        version: 1,
        threshold: 2,
        keys: keys.iter().map(address).collect(),
        observed_at: 1000,
        evidence: json!({"isolated_protocol_vector":true,"genuine_provider_acceptance":false}),
    };
    (snapshot, keys)
}
#[test]
fn native_message_preserves_exact_units_and_iris_placeholder_changes() {
    let source = need(MessageBytes::parse(&emitted()));
    let attested = need(MessageBytes::parse(&message()));
    assert_eq!(need(attested.amount_raw()), "1000001");
    assert_eq!(need(attested.net_amount_raw()), "999992");
    assert_ne!(
        crate::digest(source.bytes()),
        crate::digest(attested.bytes())
    );
    need(attested.bind_source(&source));
    assert!(
        source.bind_source(&source).is_err(),
        "an emitted zero nonce is not an attested nonce"
    );
    assert!(
        attested.bind_source(&attested).is_err(),
        "an attested response cannot replace original source evidence"
    );
}
#[test]
fn exact_route_mint_decimals_width_finality_and_hook_bounds_are_not_fixture_json() {
    let original = message();
    for size in 0..376 {
        assert!(MessageBytes::parse(&original[..size]).is_err());
    }
    let mut hook = original.clone();
    hook.push(0);
    assert!(MessageBytes::parse(&hook).is_err());
    assert!(MessageBytes::parse(br#"{"protocol":"azums-cctp-v2-fixture-v1"}"#).is_err());
    for offset in [4, 8, 44, 76, 140, 152, 184, 216, 280, 312, 344] {
        let mut changed = original.clone();
        changed[offset] ^= 255;
        assert!(
            MessageBytes::parse(&changed).is_err(),
            "invalid native field at {offset}"
        );
    }
    let mut zero_fee = emitted();
    write_u64_word(&mut zero_fee, 280, 0);
    need(MessageBytes::parse(&zero_fee));
    let mut fast = message();
    write_u32(&mut fast, 140, 1000);
    assert!(MessageBytes::parse(&fast).is_err());
    let mut fee = message();
    write_u64_word(&mut fee, 312, 101);
    assert!(MessageBytes::parse(&fee).is_err());
    let mut zero_amount = message();
    write_u64_word(&mut zero_amount, 216, 0);
    assert!(MessageBytes::parse(&zero_amount).is_err());
}
#[test]
fn attested_immutable_fields_cannot_borrow_an_original_source_message() {
    let source = need(MessageBytes::parse(&emitted()));
    for offset in [0, 108, 148, 200, 246, 248, 270, 310] {
        let mut raw = message();
        raw[offset] ^= 1;
        if let Ok(value) = MessageBytes::parse(&raw) {
            assert!(
                value.bind_source(&source).is_err(),
                "changed bound field at {offset}"
            );
        }
    }
    let mut not_final = message();
    write_u32(&mut not_final, 144, 1999);
    assert!(
        need(MessageBytes::parse(&not_final))
            .bind_source(&source)
            .is_err()
    );
}
#[test]
fn attestation_requires_enabled_sorted_distinct_exact_quorum_and_raw_keccak() {
    let (snapshot, keys) = setup();
    let bound = bound();
    let first = signed(bound.message.bytes(), &keys[0]);
    let second = signed(bound.message.bytes(), &keys[1]);
    let valid = [first.clone(), second.clone()].concat();
    let verified = need(snapshot.verify(&bound, &valid, 1010));
    assert_eq!(verified.message(), message());
    assert_eq!(verified.attestation(), valid);
    let document = verified.document();
    for flag in [
        "source_burn_verified",
        "destination_mint_verified",
        "financial_execution_authorized",
        "independent_finality_certified",
    ] {
        assert_eq!(document[flag], false);
    }
    for invalid in [
        first.clone(),
        [second.clone(), first.clone()].concat(),
        [first.clone(), first.clone()].concat(),
        [
            first.clone(),
            second.clone(),
            signed(bound.message.bytes(), &keys[2]),
        ]
        .concat(),
        [first, signed(bound.message.bytes(), &signer(90))].concat(),
    ] {
        assert!(snapshot.verify(&bound, &invalid, 1010).is_err());
    }
    let mut changed = message();
    changed[43] ^= 1;
    let changed = need(
        need(MessageBytes::parse(&changed)).bind_source(&need(MessageBytes::parse(&emitted()))),
    );
    assert!(
        snapshot.verify(&changed, &valid, 1010).is_err(),
        "a different Iris nonce changes the attestation hash"
    );
    assert!(snapshot.verify(&bound, &valid, 1061).is_err());
    assert!(snapshot.verify(&bound, &valid, 999).is_err());
    let mut wrong_version = snapshot;
    wrong_version.version = 2;
    assert!(wrong_version.verify(&bound, &valid, 1010).is_err());
}
#[test]
fn invalid_recovery_and_malleable_high_s_do_not_become_attester_proof() {
    let (snapshot, keys) = setup();
    let bound = bound();
    let mut first = signed(bound.message.bytes(), &keys[0]);
    let second = signed(bound.message.bytes(), &keys[1]);
    first[64] = 0;
    assert!(
        snapshot
            .verify(&bound, &[first.clone(), second.clone()].concat(), 1010)
            .is_err()
    );
    first = signed(bound.message.bytes(), &keys[0]);
    // Valid secp256k1 order minus the original low-s scalar gives a high-s twin.
    let order = need(unhex(
        "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141",
    ));
    let mut borrow = 0i16;
    for i in (0..32).rev() {
        let n = i16::from(order[i]) - i16::from(first[32 + i]) - borrow;
        first[32 + i] = n.rem_euclid(256) as u8;
        borrow = i16::from(n < 0);
    }
    first[64] = if first[64] == 27 { 28 } else { 27 };
    assert!(
        snapshot
            .verify(&bound, &[first, second].concat(), 1010)
            .is_err()
    );
}
