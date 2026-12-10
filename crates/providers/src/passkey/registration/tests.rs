use super::*;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};
const ORIGIN: &str = "https://staging.getazums.com";
const RP: &str = "staging.getazums.com";
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated credential test: {e:?}"))
}
fn encoded(v: &Cbor) -> Vec<u8> {
    let mut out = Vec::new();
    need(ciborium::ser::into_writer(v, &mut out));
    out
}
fn credential() -> (Attestation, EcdsaKeyPair, Vec<u8>) {
    let rng = SystemRandom::new();
    let pkcs8 = need(EcdsaKeyPair::generate_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        &rng,
    ));
    let key = need(EcdsaKeyPair::from_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        pkcs8.as_ref(),
        &rng,
    ));
    let point = key.public_key().as_ref();
    let cose = Cbor::Map(vec![
        (number(1), number(2)),
        (number(3), number(-7)),
        (number(-1), number(1)),
        (number(-2), Cbor::Bytes(point[1..33].to_vec())),
        (number(-3), Cbor::Bytes(point[33..].to_vec())),
    ]);
    let mut auth = Sha256::digest(RP.as_bytes()).to_vec();
    auth.extend([69, 0, 0, 0, 0]);
    auth.extend([0u8; 16]);
    auth.extend([0, 32]);
    auth.extend([7u8; 32]);
    auth.extend(encoded(&cose));
    let a=Attestation{credential_id:BASE64URL_NOPAD.encode(&[7u8;32]),client_data_json:BASE64URL_NOPAD.encode(json!({"type":"webauthn.create","origin":ORIGIN,"challenge":BASE64URL_NOPAD.encode(&[8u8;32])}).to_string().as_bytes()),attestation_object:BASE64URL_NOPAD.encode(&object(&auth)),transports:vec!["AUTHENTICATOR_TRANSPORT_INTERNAL".into()]};
    (a, key, auth)
}
fn object(auth: &[u8]) -> Vec<u8> {
    encoded(&Cbor::Map(vec![
        (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
        (Cbor::Text("authData".into()), Cbor::Bytes(auth.to_vec())),
        (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
    ]))
}
fn assertion(a: &Attestation, key: &EcdsaKeyPair, body: &[u8], count: u32, flags: u8) -> Assertion {
    let client=json!({"type":"webauthn.get","origin":ORIGIN,"challenge":BASE64URL_NOPAD.encode(digest(body).as_bytes())}).to_string();
    let mut auth = Sha256::digest(RP.as_bytes()).to_vec();
    auth.push(flags);
    auth.extend(count.to_be_bytes());
    let signed = [auth.clone(), Sha256::digest(client.as_bytes()).to_vec()].concat();
    Assertion {
        credential_id: a.credential_id.clone(),
        authenticator_data: BASE64URL_NOPAD.encode(&auth),
        client_data_json: BASE64URL_NOPAD.encode(client.as_bytes()),
        signature: BASE64URL_NOPAD.encode(need(key.sign(&SystemRandom::new(), &signed)).as_ref()),
    }
}
#[test]
fn registration_rejects_wrong_rp_unverified_or_substituted_public_credential() {
    let (a, _, auth) = credential();
    let challenge = BASE64URL_NOPAD.encode(&[8u8; 32]);
    assert!(a.validate(&challenge, ORIGIN).is_ok());
    for index in [0, 32, 54, 55, 89] {
        let mut other = a.clone();
        let mut bad = auth.clone();
        bad[index] ^= 1;
        other.attestation_object = BASE64URL_NOPAD.encode(&object(&bad));
        assert!(
            other.validate(&challenge, ORIGIN).is_err(),
            "changed credential byte {index}"
        );
    }
    let mut other = a;
    other.attestation_object = BASE64URL_NOPAD.encode(&[9u8; 64]);
    assert!(other.validate(&challenge, ORIGIN).is_err());
}
#[test]
fn registration_rejects_duplicate_cbor_deep_nesting_and_trailing_data() {
    let (a, _, auth) = credential();
    let challenge = BASE64URL_NOPAD.encode(&[8u8; 32]);
    let duplicate = Cbor::Map(vec![
        (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
        (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
        (Cbor::Text("authData".into()), Cbor::Bytes(auth)),
    ]);
    let mut trailing = need(BASE64URL_NOPAD.decode(a.attestation_object.as_bytes()));
    trailing.push(0);
    let mut deep = vec![0x81; 20];
    deep.push(0);
    for raw in [encoded(&duplicate), trailing, deep] {
        let mut bad = a.clone();
        bad.attestation_object = BASE64URL_NOPAD.encode(&raw);
        assert!(bad.validate(&challenge, ORIGIN).is_err());
    }
}
#[test]
fn ownership_requires_a_valid_signature_for_the_exact_purpose_and_registered_key() {
    let (a, key, _) = credential();
    let reg = need(a.public_credential(&BASE64URL_NOPAD.encode(&[8u8; 32]), ORIGIN));
    let body = br#"{"purpose":"AZUMS_WALLET_OWNERSHIP_V1","nonce":"server-generated"}"#;
    let proof = assertion(&a, &key, body, 1, 5);
    need(proof.verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 0));
    assert!(
        proof
            .verify_registered(b"another purpose", ORIGIN, RP, &a.credential_id, &reg, 0)
            .is_err()
    );
    let (_, wrong, _) = credential();
    let forged = assertion(&a, &wrong, body, 1, 5);
    assert!(
        forged
            .verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 0)
            .is_err()
    );
    let mut bad = proof.clone();
    let mut signature = need(BASE64URL_NOPAD.decode(bad.signature.as_bytes()));
    let last = signature.len() - 1;
    signature[last] ^= 1;
    bad.signature = BASE64URL_NOPAD.encode(&signature);
    assert!(
        bad.verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 0)
            .is_err()
    );
}
#[test]
fn replay_counter_and_backup_flags_are_checked_without_rejecting_zero_counter_passkeys() {
    let (a, key, _) = credential();
    let reg = need(a.public_credential(&BASE64URL_NOPAD.encode(&[8u8; 32]), ORIGIN));
    let body = b"purpose-bound ownership check";
    let zero = assertion(&a, &key, body, 0, 5);
    need(zero.verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 0));
    let once = assertion(&a, &key, body, 3, 5);
    assert!(
        once.verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 3)
            .is_err()
    );
    assert!(
        zero.verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 3)
            .is_err()
    );
    for flags in [1, 21, 13, 69] {
        let bad = assertion(&a, &key, body, 4, flags);
        assert!(
            bad.verify_registered(body, ORIGIN, RP, &a.credential_id, &reg, 0)
                .is_err()
        );
    }
}
