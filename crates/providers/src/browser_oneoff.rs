//! One native-parent-approved creation for a customer-held browser key.
//! The request-specific native stamp is never a reusable application credential.
use crate::{
    Result, bounded_json_body, browser_key, digest,
    turnkey_native_stamp::{Envelope, Reply},
};
use reqwest::header::HeaderValue;
use serde_json::{Value, json};
use uuid::Uuid;

pub const PARENT: &str = "60d45888-5f74-48f4-bfcf-104c6ff09050";
pub const ROOT: &str = "97c7d707-69c2-4a17-9bca-0e9b5cf67f2e";
pub fn parameters(enrollment: Uuid, public: &str) -> Result<Value> {
    if enrollment.is_nil() {
        return Err("original browser enrollment required");
    }
    let compressed = browser_key::validate_public_key(public)?;
    Ok(
        json!({"subOrganizationName":format!("Azums browser {enrollment}"),"rootQuorumThreshold":1,
      "rootUsers":[{"userName":"Customer wallet owner","apiKeys":[{"apiKeyName":"Customer browser key","publicKey":compressed,"curveType":"API_KEY_CURVE_P256"}],"authenticators":[],"oauthProviders":[]}],
      "disableEmailRecovery":true,"disableEmailAuth":true,"disableSmsAuth":true,"disableOtpEmailAuth":true,
      "wallet":{"walletName":"Customer wallets","accounts":[
       {"curve":"CURVE_ED25519","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/501'/0'/0'","addressFormat":"ADDRESS_FORMAT_SOLANA"},
       {"curve":"CURVE_SECP256K1","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/60'/0'/0/0","addressFormat":"ADDRESS_FORMAT_ETHEREUM"}]}}),
    )
}
pub struct BrowserCreateRequest {
    body: String,
    header: HeaderValue,
}
impl BrowserCreateRequest {
    pub fn checked(
        environment: &str,
        enrollment: Uuid,
        public: &str,
        expected_body: &str,
        root_credential_sha: &str,
        envelope: Envelope,
    ) -> Result<Self> {
        if environment != "staging" || envelope.body.len() > 32768 || envelope.body != expected_body
        {
            return Err("exact staging browser creation request required");
        }
        let body: Value =
            serde_json::from_str(expected_body).map_err(|_| "browser creation body invalid")?;
        if body.as_object().is_none_or(|o| o.len() != 4)
            || body["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
            || body["organizationId"] != PARENT
            || body["parameters"] != parameters(enrollment, public)?
            || body["timestampMs"]
                .as_str()
                .is_none_or(|s| s.len() != 13 || !s.bytes().all(|c| c.is_ascii_digit()))
        {
            return Err("only the frozen customer-exclusive browser creation intent is accepted");
        }
        let header = crate::turnkey_native_stamp::checked_stamp(
            expected_body,
            root_credential_sha,
            &envelope.stamp,
        )?;
        Ok(Self {
            body: envelope.body,
            header,
        })
    }
    pub async fn submit(self) -> Result<Reply> {
        let client = reqwest::Client::builder()
            .https_only(true)
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("Azums-Customer-Browser-Oneoff/1")
            .build()
            .map_err(|_| "browser creation TLS client unavailable")?;
        let response = client
            .post("https://api.turnkey.com/public/v1/submit/create_sub_organization")
            .header("content-type", "application/json")
            .header("X-Stamp-Webauthn", self.header)
            .body(self.body)
            .send()
            .await
            .map_err(|_| "original browser creation result uncertain; reconcile without retry")?;
        let status = response.status().as_u16();
        let body = bounded_json_body(response).await?;
        Ok(Reply {
            status,
            activity: body
                .pointer("/activity/id")
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok()),
            response_sha256: digest(body.to_string().as_bytes()),
            error_code: body["code"].as_i64(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use data_encoding::BASE64URL_NOPAD;
    const PUBLIC: &str = "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";
    fn stamp(body: &str) -> Value {
        let mut auth = crate::native::unhex(&digest(b"turnkey.com")).unwrap_or_default();
        auth.extend([5, 0, 0, 0, 0]);
        json!({"credentialId":"fixture-root","authenticatorData":BASE64URL_NOPAD.encode(&auth),"clientDataJson":BASE64URL_NOPAD.encode(json!({"type":"webauthn.get","origin":"https://app.turnkey.com","challenge":BASE64URL_NOPAD.encode(digest(body.as_bytes()).as_bytes())}).to_string().as_bytes()),"signature":BASE64URL_NOPAD.encode(&[1;64])})
    }
    fn body() -> Value {
        json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","organizationId":PARENT,"timestampMs":"1795500000000","parameters":parameters(Uuid::from_u128(7),PUBLIC).unwrap_or_else(|_|panic!("fixture"))})
    }
    #[test]
    fn only_original_browser_key_root_and_accounts_are_accepted() {
        let raw = body().to_string();
        let key = digest(b"fixture-root");
        let request = BrowserCreateRequest::checked(
            "staging",
            Uuid::from_u128(7),
            PUBLIC,
            &raw,
            &key,
            Envelope {
                body: raw.clone(),
                stamp: stamp(&raw),
            },
        )
        .unwrap_or_else(|_| panic!("fixture"));
        assert!(request.header.is_sensitive());
        for change in [0, 1, 2, 3, 4, 5] {
            let mut b = body();
            match change {
                0 => b["organizationId"] = json!(Uuid::from_u128(999)),
                1 => b["type"] = json!("ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2"),
                2 => b["parameters"]["rootUsers"][0]["authenticators"] = json!([{}]),
                3 => b["parameters"]["disableEmailRecovery"] = json!(false),
                4 => b["parameters"]["wallet"]["accounts"][0]["path"] = json!("m/0"),
                _ => {
                    b["parameters"]["rootUsers"][0]["apiKeys"][0]["publicKey"] = json!("different")
                }
            };
            let raw = b.to_string();
            assert!(
                BrowserCreateRequest::checked(
                    "staging",
                    Uuid::from_u128(7),
                    PUBLIC,
                    &raw,
                    &key,
                    Envelope {
                        body: raw.clone(),
                        stamp: stamp(&raw)
                    }
                )
                .is_err()
            );
        }
    }
    #[test]
    fn production_changed_body_or_parent_credential_never_has_submission_capability() {
        let raw = body().to_string();
        for (env, expected, key) in [
            ("production", raw.clone(), digest(b"fixture-root")),
            ("staging", format!("{raw} "), digest(b"fixture-root")),
            ("staging", raw.clone(), digest(b"different")),
        ] {
            assert!(
                BrowserCreateRequest::checked(
                    env,
                    Uuid::from_u128(7),
                    PUBLIC,
                    &expected,
                    &key,
                    Envelope {
                        body: raw.clone(),
                        stamp: stamp(&raw)
                    }
                )
                .is_err()
            );
        }
    }
}
