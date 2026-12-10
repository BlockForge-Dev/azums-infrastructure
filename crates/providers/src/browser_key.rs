//! Customer-held WebCrypto P-256 proofs. Only public keys and signatures cross
//! the API boundary; no customer private key or platform signing key is used.
use crate::{Result, bounded_json, client, native, test_environment};
use data_encoding::BASE64URL_NOPAD;
use ring::{
    agreement,
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BrowserProof {
    pub public_key: String,
    pub signature: String,
}

/// Canonical uncompressed SEC1 input; standard ring ECDH validates that the
/// point is on P-256 and is not infinity. The fresh verifier key and ECDH result
/// are never wallet credentials, retained, exported or used to authorize work.
pub fn validate_public_key(public_key: &str) -> Result<String> {
    if public_key.len() != 130 {
        return Err("exact uncompressed browser P256 public key required");
    }
    let raw = native::unhex(public_key)?;
    if raw.len() != 65 || raw[0] != 4 || native::hex(&raw) != public_key {
        return Err("canonical uncompressed browser P256 public key required");
    }
    let verifier =
        agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &SystemRandom::new())
            .map_err(|_| "browser public key validation unavailable")?;
    let peer = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &raw);
    agreement::agree_ephemeral(verifier, &peer, |_| ())
        .map_err(|_| "browser public key is not a valid P256 point")?;
    let mut compressed = vec![2 + (raw[64] & 1)];
    compressed.extend_from_slice(&raw[1..33]);
    Ok(native::hex(&compressed))
}

fn raw_signature(signature: &str) -> Result<Vec<u8>> {
    if signature.len() != 86 {
        return Err("exact browser raw64 signature encoding required");
    }
    let raw = BASE64URL_NOPAD
        .decode(signature.as_bytes())
        .map_err(|_| "canonical browser base64url signature required")?;
    if raw.len() != 64 || BASE64URL_NOPAD.encode(&raw) != signature {
        return Err("canonical browser raw64 signature required");
    }
    // Scalar bounds only: no custom elliptic-curve arithmetic. ring performs
    // the actual signature verification over the exact persisted message.
    let order = native::unhex("ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551")?;
    for scalar in [&raw[..32], &raw[32..]] {
        if scalar.iter().all(|v| *v == 0) || scalar >= order.as_slice() {
            return Err("browser signature scalar outside P256 range");
        }
    }
    Ok(raw)
}

pub fn verify(original: &[u8], expected_uncompressed: &str, proof: &BrowserProof) -> Result<()> {
    if original.is_empty() || original.len() > 32768 || proof.public_key != expected_uncompressed {
        return Err("browser proof differs from the original customer key or message");
    }
    validate_public_key(expected_uncompressed)?;
    let public = native::unhex(expected_uncompressed)?;
    let signature = raw_signature(&proof.signature)?;
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public)
        .verify(original, &signature)
        .map_err(|_| "browser proof signature does not verify")
}

fn der_integer(scalar: &[u8]) -> Vec<u8> {
    let first = scalar
        .iter()
        .position(|v| *v != 0)
        .unwrap_or(scalar.len() - 1);
    let value = &scalar[first..];
    let padding = usize::from(value[0] & 0x80 != 0);
    let mut encoded = vec![2, (value.len() + padding) as u8];
    if padding != 0 {
        encoded.push(0);
    }
    encoded.extend_from_slice(value);
    encoded
}

/// Convert WebCrypto IEEE-P1363 r||s into Turnkey's P256 ASN.1 DER X-Stamp.
/// Callers must verify against the retained key/message before submission.
pub fn stamp(public_key: &str, signature: &str) -> Result<String> {
    let public = validate_public_key(public_key)?;
    let raw = raw_signature(signature)?;
    let r = der_integer(&raw[..32]);
    let s = der_integer(&raw[32..]);
    let mut der = vec![0x30, (r.len() + s.len()) as u8];
    der.extend(r);
    der.extend(s);
    let value = json!({"publicKey":public,"signature":native::hex(&der),"scheme":"SIGNATURE_SCHEME_TK_API_P256"});
    let bytes = serde_json::to_vec(&value).map_err(|_| "browser API stamp encoding failed")?;
    Ok(BASE64URL_NOPAD.encode(&bytes))
}

fn checked_submission(
    environment: &str,
    original: &[u8],
    expected: &str,
    proof: &BrowserProof,
) -> Result<String> {
    test_environment(environment)?;
    verify(original, expected, proof)?;
    let body: Value = serde_json::from_slice(original)
        .map_err(|_| "invalid original browser authorization body")?;
    if body.as_object().is_none_or(|v| v.len() != 4)
        || body["type"] != "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2"
        || body["organizationId"]
            .as_str()
            .and_then(|v| uuid::Uuid::parse_str(v).ok())
            .is_none_or(|v| v.is_nil())
        || body["timestampMs"]
            .as_str()
            .and_then(|v| v.parse::<u64>().ok())
            .is_none_or(|v| v == 0)
        || !body["parameters"].is_object()
    {
        return Err("only an original bounded customer raw signing activity is permitted");
    }
    let params = &body["parameters"];
    let signer = params["signWith"]
        .as_str()
        .ok_or("original customer signer missing")?;
    if params.as_object().is_none_or(|v| v.len() != 4)
        || params["encoding"] != "PAYLOAD_ENCODING_HEXADECIMAL"
        || params["payload"]
            .as_str()
            .is_none_or(|v| v.is_empty() || v.len() > 32768 || native::unhex(v).is_err())
    {
        return Err("original customer signing parameters differ");
    }
    if signer.starts_with("0x") {
        native::evm_address(signer)?;
        if params["hashFunction"] != "HASH_FUNCTION_KECCAK256" {
            return Err("original EVM signing hash differs");
        }
    } else {
        native::solana_public(signer)?;
        if params["hashFunction"] != "HASH_FUNCTION_NOT_APPLICABLE" {
            return Err("original Solana signing hash differs");
        }
    }
    stamp(expected, &proof.signature)
}

/// Relay only a verified proof over the exact stored request. Transaction
/// network, policy, tenant and durable dispatch admission belong to the caller.
pub async fn submit_customer_proof(
    environment: &str,
    original: &[u8],
    expected_uncompressed: &str,
    proof: &BrowserProof,
) -> Result<Value> {
    let stamp = checked_submission(environment, original, expected_uncompressed, proof)?;
    let response = client()?
        .post("https://api.turnkey.com/public/v1/submit/sign_raw_payload")
        .header("X-Stamp", stamp)
        .header("content-type", "application/json")
        .body(original.to_vec())
        .send()
        .await
        .map_err(|_| "browser customer signing outcome unknown")?;
    bounded_json(response).await
}

#[cfg(feature = "local-lab")]
pub async fn submit_isolated_customer_proof(
    endpoint: &crate::local_lab::LocalEndpoint,
    original: &[u8],
    expected_uncompressed: &str,
    proof: &BrowserProof,
) -> Result<Value> {
    checked_submission("staging", original, expected_uncompressed, proof)?;
    let original =
        std::str::from_utf8(original).map_err(|_| "isolated browser original UTF8 required")?;
    endpoint
        .request(
            "/turnkey",
            None,
            json!({"mode":"browser_customer","original_body":original,
        "public_key":expected_uncompressed,"signature":proof.signature}),
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{
        ECDSA_P256_SHA256_ASN1, ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair,
    };

    fn new_key() -> EcdsaKeyPair {
        let rng = SystemRandom::new();
        let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
            .unwrap_or_else(|_| panic!("test key"));
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, document.as_ref(), &rng)
            .unwrap_or_else(|_| panic!("test key parse"))
    }
    fn proof(key: &EcdsaKeyPair, body: &[u8]) -> BrowserProof {
        let signature = key
            .sign(&SystemRandom::new(), body)
            .unwrap_or_else(|_| panic!("test signature"));
        BrowserProof {
            public_key: native::hex(key.public_key().as_ref()),
            signature: BASE64URL_NOPAD.encode(signature.as_ref()),
        }
    }
    fn request() -> Vec<u8> {
        json!({"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","organizationId":uuid::Uuid::from_u128(1),"timestampMs":"1795510000000","parameters":{"signWith":"0x1111111111111111111111111111111111111111","payload":"1234","encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":"HASH_FUNCTION_KECCAK256"}}).to_string().into_bytes()
    }
    #[test]
    fn actual_p256_browser_signature_binds_exact_key_and_original_bytes() {
        let key = new_key();
        let body = request();
        let valid = proof(&key, &body);
        assert!(verify(&body, &valid.public_key, &valid).is_ok());
        assert!(verify(b"different original", &valid.public_key, &valid).is_err());
        let other = proof(&new_key(), &body);
        assert!(verify(&body, &other.public_key, &valid).is_err());
        let substituted = BrowserProof {
            public_key: other.public_key.clone(),
            signature: valid.signature.clone(),
        };
        assert!(verify(&body, &other.public_key, &substituted).is_err());
        assert!(verify(b"", &valid.public_key, &proof(&key, b"")).is_err());
        assert!(verify(&vec![0; 32769], &valid.public_key, &valid).is_err());
    }
    #[test]
    fn point_validation_rejects_off_curve_and_noncanonical_inputs() {
        let key = new_key();
        let public = native::hex(key.public_key().as_ref());
        let compressed = validate_public_key(&public).unwrap_or_else(|_| panic!("point"));
        assert_eq!(compressed.len(), 66);
        assert!(compressed.starts_with("02") || compressed.starts_with("03"));
        for bad in [
            "04".to_owned() + &"00".repeat(64),
            public.to_uppercase(),
            "0x".to_owned() + &public,
            compressed,
        ] {
            assert!(validate_public_key(&bad).is_err());
        }
    }
    #[test]
    fn api_stamp_der_verifies_with_standard_asn1_verifier() {
        let key = new_key();
        let body = request();
        let proof = proof(&key, &body);
        let stamp = stamp(&proof.public_key, &proof.signature).unwrap_or_else(|_| panic!("stamp"));
        let value: Value = serde_json::from_slice(
            &BASE64URL_NOPAD
                .decode(stamp.as_bytes())
                .unwrap_or_else(|_| panic!("decode")),
        )
        .unwrap_or_else(|_| panic!("json"));
        assert_eq!(value["scheme"], "SIGNATURE_SCHEME_TK_API_P256");
        let signature = native::unhex(value["signature"].as_str().unwrap_or_default())
            .unwrap_or_else(|_| panic!("DER"));
        assert!(
            UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key.public_key().as_ref())
                .verify(&body, &signature)
                .is_ok()
        );
    }
    #[test]
    fn der_integer_encodes_positive_minimal_integers() {
        let mut high = [0u8; 32];
        high[31] = 0x80;
        assert_eq!(der_integer(&high), vec![2, 2, 0, 0x80]);
        high[31] = 0x7f;
        assert_eq!(der_integer(&high), vec![2, 1, 0x7f]);
        high[0] = 0x80;
        let encoded = der_integer(&high);
        assert_eq!(&encoded[..3], &[2, 33, 0]);
    }
    #[test]
    fn signature_encoding_and_scalar_ranges_are_strict() {
        assert!(raw_signature(&BASE64URL_NOPAD.encode(&[0u8; 64])).is_err());
        assert!(raw_signature(&BASE64URL_NOPAD.encode(&[255u8; 64])).is_err());
        let key = new_key();
        let proof = proof(&key, b"body");
        assert!(raw_signature(&(proof.signature.clone() + "=")).is_err());
        let raw = BASE64URL_NOPAD
            .decode(proof.signature.as_bytes())
            .unwrap_or_default();
        assert!(raw_signature(&BASE64URL_NOPAD.encode(&raw[..63])).is_err());
    }
    #[test]
    fn malformed_privileged_or_production_request_never_reaches_transport() {
        let key = new_key();
        let body = request();
        let p = proof(&key, &body);
        assert!(checked_submission("staging", &body, &p.public_key, &p).is_ok());
        assert!(checked_submission("production", &body, &p.public_key, &p).is_err());
        let mut value: Value = serde_json::from_slice(&body).unwrap_or_else(|_| panic!("request"));
        for invalid in [
            json!("ACTIVITY_TYPE_EXPORT_WALLET"),
            json!("ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"),
        ] {
            value["type"] = invalid;
            let bytes = value.to_string().into_bytes();
            let p = proof(&key, &bytes);
            assert!(checked_submission("staging", &bytes, &p.public_key, &p).is_err());
        }
    }
    #[test]
    fn proof_rejects_private_material_or_unknown_fields() {
        assert!(
            serde_json::from_value::<BrowserProof>(
                json!({"public_key":"public","signature":"signature","private_key":"forbidden"})
            )
            .is_err()
        );
    }
}
