//! Exact detached native approval; only one unfunded sub-organization endpoint.
//! No API-key creation, policy mutation, transaction signing or fund movement.
use crate::{Result, bounded_json_body, digest};
use data_encoding::BASE64URL_NOPAD;
use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

const PARENT: &str = "60d45888-5f74-48f4-bfcf-104c6ff09050";
const INTENT: &str = "98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d";
const ORIGIN: &str = "https://app.turnkey.com";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub body: String,
    pub stamp: Value,
}

pub struct NativeRequest {
    body: String,
    header: HeaderValue,
}

pub struct Reply {
    pub status: u16,
    pub activity: Option<Uuid>,
    pub response_sha256: String,
    pub error_code: Option<i64>,
}

fn decoded(value: &Value, name: &str, limit: usize) -> Result<Vec<u8>> {
    let text = value[name]
        .as_str()
        .filter(|s| s.len() <= limit * 2)
        .ok_or("bounded native stamp field required")?;
    let bytes = BASE64URL_NOPAD
        .decode(text.as_bytes())
        .map_err(|_| "native stamp encoding invalid")?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err("native stamp field exceeds bound");
    }
    Ok(bytes)
}

pub(crate) fn checked_stamp(
    body: &str,
    credential_sha: &str,
    stamp: &Value,
) -> Result<HeaderValue> {
    if stamp.as_object().is_none_or(|m| {
        m.len() != 4
            || m.keys().any(|k| {
                ![
                    "credentialId",
                    "authenticatorData",
                    "clientDataJson",
                    "signature",
                ]
                .contains(&k.as_str())
            })
    }) {
        return Err("exact native approval fields required");
    }
    let credential = stamp["credentialId"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 2048)
        .ok_or("native credential identity missing")?;
    if digest(credential.as_bytes()) != credential_sha {
        return Err("native credential differs from approved root");
    }
    let auth = decoded(stamp, "authenticatorData", 2048)?;
    let expected_rp = crate::native::unhex(&digest(b"turnkey.com"))?;
    if auth.len() < 37 || auth[..32] != expected_rp || auth[32] & 5 != 5 {
        return Err("native RP identity and user verification required");
    }
    let client: Value = serde_json::from_slice(&decoded(stamp, "clientDataJson", 4096)?)
        .map_err(|_| "native client context invalid")?;
    let challenge = BASE64URL_NOPAD.encode(digest(body.as_bytes()).as_bytes());
    if client["type"] != "webauthn.get"
        || client["origin"] != ORIGIN
        || client["challenge"] != challenge
        || client
            .get("crossOrigin")
            .is_some_and(|v| v != &json!(false))
        || client.get("topOrigin").is_some_and(|v| v != ORIGIN)
    {
        return Err("native approval is not bound to the exact permitted origin and body");
    }
    if decoded(stamp, "signature", 1024)?.len() < 8 {
        return Err("native signature missing");
    }
    let text = serde_json::to_string(stamp).map_err(|_| "native stamp encoding unavailable")?;
    let mut header = HeaderValue::from_str(&text).map_err(|_| "native stamp header invalid")?;
    header.set_sensitive(true); // Keep a request-specific authorization out of Debug logs.
    Ok(header)
}

impl NativeRequest {
    pub fn checked(
        environment: &str,
        expected_body: &str,
        root_credential_sha: &str,
        envelope: Envelope,
    ) -> Result<Self> {
        if environment != "staging" || envelope.body.len() > 32768 || envelope.body != expected_body
        {
            return Err("exact staging-only frozen native request required");
        }
        let body: Value =
            serde_json::from_str(&envelope.body).map_err(|_| "native body invalid")?;
        if body.as_object().is_none_or(|m| m.len() != 4)
            || body["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
            || body["organizationId"] != PARENT
            || digest(body["parameters"].to_string().as_bytes()) != INTENT
            || body["timestampMs"]
                .as_str()
                .is_none_or(|s| s.len() != 13 || !s.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("only the retained unfunded customer creation intent is accepted");
        }
        let header = checked_stamp(expected_body, root_credential_sha, &envelope.stamp)?;
        Ok(Self {
            body: envelope.body,
            header,
        })
    }
    pub async fn submit(self) -> Result<Reply> {
        let http = reqwest::Client::builder()
            .https_only(true)
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("Azums-Scoped-Native-Create/1")
            .build()
            .map_err(|_| "native dispatch TLS client unavailable")?;
        let response = http
            .post("https://api.turnkey.com/public/v1/submit/create_sub_organization")
            .header("Content-Type", "application/json")
            .header("X-Stamp-Webauthn", self.header)
            .body(self.body)
            .send()
            .await
            .map_err(|_| "original native dispatch outcome uncertain; do not retry")?;
        let status = response.status().as_u16();
        let value = bounded_json_body(response).await?;
        let activity = value
            .pointer("/activity/id")
            .and_then(Value::as_str)
            .and_then(|v| Uuid::parse_str(v).ok());
        Ok(Reply {
            status,
            activity,
            response_sha256: digest(value.to_string().as_bytes()),
            error_code: value["code"].as_i64(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stamp(body: &str) -> Value {
        let mut auth = crate::native::unhex(&digest(b"turnkey.com")).unwrap_or_default();
        auth.extend([5, 0, 0, 0, 0]);
        json!({"credentialId":"isolated-root-credential","authenticatorData":BASE64URL_NOPAD.encode(&auth),
            "clientDataJson":BASE64URL_NOPAD.encode(json!({"type":"webauthn.get","origin":ORIGIN,"challenge":BASE64URL_NOPAD.encode(digest(body.as_bytes()).as_bytes())}).to_string().as_bytes()),
            "signature":BASE64URL_NOPAD.encode(&[1;64])})
    }
    #[test]
    fn exact_native_context_is_body_bound_and_header_is_sensitive() {
        let body = "isolated exact body";
        let sha = digest(b"isolated-root-credential");
        let value = stamp(body);
        let header = checked_stamp(body, &sha, &value).unwrap_or_else(|_| panic!("isolated stamp"));
        assert!(header.is_sensitive());
        assert!(checked_stamp("changed body", &sha, &value).is_err());
        assert!(checked_stamp(body, &digest(b"different"), &value).is_err());
    }
    #[test]
    fn wrong_origin_type_challenge_and_cross_origin_are_denied() {
        let body = "isolated";
        let sha = digest(b"isolated-root-credential");
        for (field, value) in [
            ("origin", json!("https://api.turnkey.com")),
            ("type", json!("webauthn.create")),
            ("crossOrigin", json!(true)),
            ("topOrigin", json!("https://other.invalid")),
        ] {
            let mut s = stamp(body);
            let mut client: Value =
                serde_json::from_slice(&decoded(&s, "clientDataJson", 4096).unwrap_or_default())
                    .unwrap_or_default();
            client[field] = value;
            s["clientDataJson"] = json!(BASE64URL_NOPAD.encode(client.to_string().as_bytes()));
            assert!(checked_stamp(body, &sha, &s).is_err());
        }
    }
    #[test]
    fn rp_uv_signature_and_unknown_fields_cannot_be_weakened() {
        let body = "isolated";
        let sha = digest(b"isolated-root-credential");
        for (field, value) in [
            ("authenticatorData", json!(BASE64URL_NOPAD.encode(&[0; 37]))),
            ("signature", json!("AA")),
            ("extra", json!(true)),
        ] {
            let mut s = stamp(body);
            s[field] = value;
            assert!(checked_stamp(body, &sha, &s).is_err());
        }
    }
    #[test]
    fn wrong_environment_extra_body_and_different_intent_have_no_submit_capability() {
        let body=json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","organizationId":PARENT,"timestampMs":"1795440000000","parameters":{"isolated":"fixture"}}).to_string();
        let sha = digest(b"isolated-root-credential");
        for environment in ["production", "sandbox", "staging"] {
            assert!(
                NativeRequest::checked(
                    environment,
                    &body,
                    &sha,
                    Envelope {
                        body: body.clone(),
                        stamp: stamp(&body)
                    }
                )
                .is_err()
            );
        }
        assert!(
            NativeRequest::checked(
                "staging",
                "changed",
                &sha,
                Envelope {
                    body: body.clone(),
                    stamp: stamp(&body)
                }
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<Envelope>(json!({"body":body,"stamp":{},"extra":true}))
                .is_err()
        );
    }
}
