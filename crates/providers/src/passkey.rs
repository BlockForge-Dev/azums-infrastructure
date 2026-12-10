//! Turnkey passkey wire contracts. Customer private credentials never reach Azums.
use crate::{Result, bounded_json, client, digest, native::hex, test_environment};
use data_encoding::BASE64URL_NOPAD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
mod registration;
pub use registration::RegisteredCredential;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Attestation {
    pub credential_id: String,
    pub client_data_json: String,
    pub attestation_object: String,
    pub transports: Vec<String>,
}
fn decode(value: &str, min: usize, max: usize) -> Result<Vec<u8>> {
    if value.len() > max.saturating_mul(2) {
        return Err("bounded base64url credential field required");
    }
    let raw = BASE64URL_NOPAD
        .decode(value.as_bytes())
        .map_err(|_| "canonical base64url required")?;
    if raw.len() < min || raw.len() > max || BASE64URL_NOPAD.encode(&raw) != value {
        return Err("credential field size or canonical encoding invalid");
    }
    Ok(raw)
}
fn client_data(value: &str, kind: &str, challenge: &str, origin: &str) -> Result<()> {
    let raw = decode(value, 16, 8192)?;
    let data: Value = serde_json::from_slice(&raw).map_err(|_| "invalid WebAuthn client data")?;
    if data["type"] != kind
        || data["challenge"] != challenge
        || data["origin"] != origin
        || data.get("crossOrigin").is_some_and(|v| v != false)
        || data.get("topOrigin").is_some_and(|v| v != origin)
    {
        return Err("WebAuthn context does not match the original request");
    }
    Ok(())
}
impl Attestation {
    /// Preserve the original typed field order used for retained registration
    /// digests and sealed records. An exported JSON object may reorder fields;
    /// deserialize it before comparing with an existing registration digest.
    pub fn registration_json(&self) -> Result<String> {
        serde_json::to_string(self).map_err(|_| "customer registration encoding failed")
    }
    pub fn validate(&self, challenge: &str, origin: &str) -> Result<()> {
        decode(&self.credential_id, 16, 1024)?;
        decode(&self.attestation_object, 32, 16384)?;
        decode(challenge, 32, 32)?;
        client_data(&self.client_data_json, "webauthn.create", challenge, origin)?;
        let valid = [
            "AUTHENTICATOR_TRANSPORT_BLE",
            "AUTHENTICATOR_TRANSPORT_INTERNAL",
            "AUTHENTICATOR_TRANSPORT_NFC",
            "AUTHENTICATOR_TRANSPORT_USB",
            "AUTHENTICATOR_TRANSPORT_HYBRID",
            "AUTHENTICATOR_TRANSPORT_SMART_CARD",
        ];
        let mut distinct = std::collections::BTreeSet::new();
        if self.transports.len() > valid.len()
            || self
                .transports
                .iter()
                .any(|v| !valid.contains(&v.as_str()) || !distinct.insert(v))
        {
            return Err("unsupported or duplicate authenticator transport");
        }
        registration::parse(self, origin)?;
        Ok(())
    }
    pub fn public_credential(&self, challenge: &str, origin: &str) -> Result<RegisteredCredential> {
        self.validate(challenge, origin)?;
        registration::parse(self, origin)
    }
    pub fn root_authenticator(&self, challenge: &str) -> Result<Value> {
        let challenge = decode(challenge, 32, 32)?;
        Ok(
            json!({"authenticatorName":"Customer wallet passkey","challenge":hex(&challenge),"attestation":self}),
        )
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Assertion {
    pub credential_id: String,
    pub authenticator_data: String,
    pub client_data_json: String,
    pub signature: String,
}
impl Assertion {
    /// Verifies possession of the registered customer key, not merely wire shape.
    /// `original_body` must be the server's immutable, purpose-bound request.
    pub fn verify_registered(
        &self,
        original_body: &[u8],
        origin: &str,
        rp_id: &str,
        credential: &str,
        registered: &RegisteredCredential,
        previous_counter: u32,
    ) -> Result<u32> {
        let counter = self.validate(original_body, origin, rp_id, credential)?;
        registration::verify(self, registered, previous_counter)?;
        Ok(counter)
    }
    pub fn validate(
        &self,
        original_body: &[u8],
        origin: &str,
        rp_id: &str,
        credential: &str,
    ) -> Result<u32> {
        if self.credential_id != credential || original_body.len() > 32768 {
            return Err("customer credential or original authorization body mismatch");
        }
        decode(&self.credential_id, 16, 1024)?;
        decode(&self.signature, 8, 160)?;
        // Turnkey's official stamper signs UTF-8 bytes of the hex SHA256 digest.
        let expected = BASE64URL_NOPAD.encode(digest(original_body).as_bytes());
        client_data(&self.client_data_json, "webauthn.get", &expected, origin)?;
        let auth = decode(&self.authenticator_data, 37, 2048)?;
        if auth[..32] != Sha256::digest(rp_id.as_bytes())[..] || auth[32] & 5 != 5 {
            return Err(
                "wallet signing requires the correct RP, user presence and user verification",
            );
        }
        Ok(u32::from_be_bytes(
            auth[33..37]
                .try_into()
                .map_err(|_| "authenticator counter missing")?,
        ))
    }
}

/// Only an exact, previously persisted customer-authorized activity is submitted.
/// The platform API key is deliberately absent from this transport.
pub async fn submit_customer_assertion(
    environment: &str,
    original_body: &[u8],
    assertion: &Assertion,
) -> Result<Value> {
    test_environment(environment)?;
    let body: Value =
        serde_json::from_slice(original_body).map_err(|_| "invalid original authorization body")?;
    if body["type"] != "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2" || original_body.len() > 32768 {
        return Err("only the original bounded customer signing activity is allowed");
    }
    let stamp =
        serde_json::to_string(assertion).map_err(|_| "customer assertion encoding failed")?;
    let response = client()?
        .post("https://api.turnkey.com/public/v1/submit/sign_raw_payload")
        .header("X-Stamp-Webauthn", stamp)
        .header("content-type", "application/json")
        .body(original_body.to_vec())
        .send()
        .await
        .map_err(|_| "customer signing outcome unknown")?;
    bounded_json(response).await
}

#[cfg(feature = "local-lab")]
pub async fn submit_isolated_customer_assertion(
    endpoint: &crate::local_lab::LocalEndpoint,
    original_body: &[u8],
    assertion: &Assertion,
) -> Result<Value> {
    let body: Value =
        serde_json::from_slice(original_body).map_err(|_| "invalid isolated original activity")?;
    if body["type"] != "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2" || original_body.len() > 32768 {
        return Err("only the bounded original customer request is permitted in the lab");
    }
    let exact =
        std::str::from_utf8(original_body).map_err(|_| "isolated original UTF-8 required")?;
    endpoint.request("/turnkey",None,serde_json::json!({"mode":"customer_assertion","original_body":exact,"assertion":assertion})).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exported_public_registration_preserves_original_digest_after_object_reordering() {
        let registration = Attestation {
            credential_id: "public-credential".into(),
            client_data_json: "public-context".into(),
            attestation_object: "public-object".into(),
            transports: vec![],
        };
        let retained = registration
            .registration_json()
            .unwrap_or_else(|_| panic!("registration"));
        assert_eq!(
            retained,
            r#"{"credentialId":"public-credential","clientDataJson":"public-context","attestationObject":"public-object","transports":[]}"#
        );
        let exported = serde_json::to_value(&registration).unwrap_or_else(|_| panic!("export"));
        assert_ne!(
            digest(retained.as_bytes()),
            digest(exported.to_string().as_bytes())
        );
        let restored: Attestation =
            serde_json::from_value(exported.clone()).unwrap_or_else(|_| panic!("restore"));
        assert_eq!(
            retained,
            restored
                .registration_json()
                .unwrap_or_else(|_| panic!("restore"))
        );
        let mut changed = exported.clone();
        changed["credentialId"] = json!("changed-public-credential");
        let changed: Attestation =
            serde_json::from_value(changed).unwrap_or_else(|_| panic!("changed"));
        assert_ne!(
            digest(retained.as_bytes()),
            digest(
                changed
                    .registration_json()
                    .unwrap_or_else(|_| panic!("changed"))
                    .as_bytes()
            )
        );
        let mut injected = exported;
        injected["extra"] = json!(true);
        assert!(serde_json::from_value::<Attestation>(injected).is_err());
    }
    fn assertion(body: &[u8], origin: &str, rp: &str) -> Assertion {
        let mut auth = Sha256::digest(rp.as_bytes()).to_vec();
        auth.extend([5, 0, 0, 0, 1]);
        Assertion { credential_id: BASE64URL_NOPAD.encode(&[7;32]),authenticator_data:BASE64URL_NOPAD.encode(&auth),
            client_data_json:BASE64URL_NOPAD.encode(json!({"type":"webauthn.get","origin":origin,"challenge":BASE64URL_NOPAD.encode(digest(body).as_bytes())}).to_string().as_bytes()),signature:BASE64URL_NOPAD.encode(&[8;72]) }
    }
    #[test]
    fn preflight_binds_original_body_origin_rp_and_verified_presence() {
        let body = b"original exact Turnkey request";
        let a = assertion(body, "https://staging.getazums.com", "staging.getazums.com");
        assert!(
            a.validate(
                body,
                "https://staging.getazums.com",
                "staging.getazums.com",
                &a.credential_id
            )
            .is_ok()
        );
        for (payload, origin, rp) in [
            (
                b"changed".as_slice(),
                "https://staging.getazums.com",
                "staging.getazums.com",
            ),
            (
                body.as_slice(),
                "https://app.getazums.com",
                "staging.getazums.com",
            ),
            (
                body.as_slice(),
                "https://staging.getazums.com",
                "app.getazums.com",
            ),
        ] {
            assert!(a.validate(payload, origin, rp, &a.credential_id).is_err());
        }
        let mut no_uv = a.clone();
        let mut raw = BASE64URL_NOPAD
            .decode(no_uv.authenticator_data.as_bytes())
            .unwrap_or_default();
        raw[32] = 1;
        no_uv.authenticator_data = BASE64URL_NOPAD.encode(&raw);
        assert!(
            no_uv
                .validate(
                    body,
                    "https://staging.getazums.com",
                    "staging.getazums.com",
                    &a.credential_id
                )
                .is_err()
        );
        // This preflight does not claim to verify the signature; Turnkey does that.
    }
}
