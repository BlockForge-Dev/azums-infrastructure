//! Protocol-only keys for disposable tests; never a customer credential or wallet.
use azums_providers::passkey::{Assertion, Attestation};
use ciborium::Value as Cbor;
use data_encoding::BASE64URL_NOPAD;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde_json::json;
use sha2::{Digest, Sha256};
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated public protocol fixture: {e:?}"))
}
fn cbor(v: &Cbor) -> Vec<u8> {
    let mut bytes = Vec::new();
    need(ciborium::ser::into_writer(v, &mut bytes));
    bytes
}
pub(crate) struct Passkey {
    key: EcdsaKeyPair,
    pub(crate) attestation: Attestation,
    origin: String,
}
impl Passkey {
    pub(crate) fn new(challenge: &str, origin: &str, id: &[u8]) -> Self {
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
        let num = |v: i64| Cbor::Integer(v.into());
        let cose = Cbor::Map(vec![
            (num(1), num(2)),
            (num(3), num(-7)),
            (num(-1), num(1)),
            (num(-2), Cbor::Bytes(point[1..33].to_vec())),
            (num(-3), Cbor::Bytes(point[33..].to_vec())),
        ]);
        let host = origin
            .strip_prefix("https://")
            .unwrap_or_else(|| panic!("test HTTPS origin"));
        let mut auth = Sha256::digest(host.as_bytes()).to_vec();
        auth.extend([69, 0, 0, 0, 0]);
        auth.extend([0u8; 16]);
        auth.extend(need(u16::try_from(id.len())).to_be_bytes());
        auth.extend(id);
        auth.extend(cbor(&cose));
        let object = Cbor::Map(vec![
            (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
            (Cbor::Text("authData".into()), Cbor::Bytes(auth)),
            (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
        ]);
        let attestation = Attestation {
            credential_id: BASE64URL_NOPAD.encode(id),
            client_data_json: BASE64URL_NOPAD.encode(
                json!({"type":"webauthn.create","origin":origin,"challenge":challenge})
                    .to_string()
                    .as_bytes(),
            ),
            attestation_object: BASE64URL_NOPAD.encode(&cbor(&object)),
            transports: vec!["AUTHENTICATOR_TRANSPORT_INTERNAL".into()],
        };
        Self {
            key,
            attestation,
            origin: origin.into(),
        }
    }
    pub(crate) fn assertion(&self, body: &[u8], counter: u32) -> Assertion {
        let rp = self
            .origin
            .strip_prefix("https://")
            .unwrap_or_else(|| panic!("test origin"));
        let client=json!({"type":"webauthn.get","origin":self.origin,"challenge":BASE64URL_NOPAD.encode(azums_providers::digest(body).as_bytes())}).to_string();
        let mut auth = Sha256::digest(rp.as_bytes()).to_vec();
        auth.push(5);
        auth.extend(counter.to_be_bytes());
        let message = [auth.clone(), Sha256::digest(client.as_bytes()).to_vec()].concat();
        Assertion {
            credential_id: self.attestation.credential_id.clone(),
            authenticator_data: BASE64URL_NOPAD.encode(&auth),
            client_data_json: BASE64URL_NOPAD.encode(client.as_bytes()),
            signature: BASE64URL_NOPAD
                .encode(need(self.key.sign(&SystemRandom::new(), &message)).as_ref()),
        }
    }
}
