//! Local endpoint-scoped HMAC protocol. Not a transaction/receipt signature.
use data_encoding::BASE64;
use hmac::{Hmac, Mac};
use sha2::Sha256;
pub fn generate_secret() -> Result<String, &'static str> {
    let raw = data_encoding::HEXLOWER
        .decode(super::crypto::random_token().as_bytes())
        .map_err(|_| "key_generation_failed")?;
    Ok(format!("whsec_{}", BASE64.encode(&raw)))
}
fn key(secret: &str) -> Result<Vec<u8>, &'static str> {
    let b = BASE64
        .decode(
            secret
                .strip_prefix("whsec_")
                .ok_or("invalid_webhook_secret")?
                .as_bytes(),
        )
        .map_err(|_| "invalid_webhook_secret")?;
    if b.len() != 32 {
        return Err("invalid_webhook_secret");
    }
    Ok(b)
}
pub fn sign(secret: &str, id: &str, timestamp: u64, body: &[u8]) -> Result<String, &'static str> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(&key(secret)?).map_err(|_| "invalid_webhook_secret")?;
    mac.update(format!("{id}.{timestamp}.").as_bytes());
    mac.update(body);
    Ok(format!(
        "v1,{}",
        BASE64.encode(&mac.finalize().into_bytes())
    ))
}
pub fn verify(
    secret: &str,
    id: &str,
    timestamp: &str,
    body: &[u8],
    signature: &str,
    now: u64,
) -> Result<(), &'static str> {
    let t = timestamp
        .parse::<u64>()
        .map_err(|_| "invalid_webhook_timestamp")?;
    if timestamp != t.to_string() || now.abs_diff(t) > 300 {
        return Err("stale_webhook_timestamp");
    }
    let raw = BASE64
        .decode(
            signature
                .strip_prefix("v1,")
                .ok_or("invalid_webhook_signature")?
                .as_bytes(),
        )
        .map_err(|_| "invalid_webhook_signature")?;
    let mut mac =
        Hmac::<Sha256>::new_from_slice(&key(secret)?).map_err(|_| "invalid_webhook_secret")?;
    mac.update(format!("{id}.{t}.").as_bytes());
    mac.update(body);
    mac.verify_slice(&raw)
        .map_err(|_| "invalid_webhook_signature")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_bytes_and_timestamp_bound() {
        let k = format!("whsec_{}", BASE64.encode(&[7; 32]));
        let s = sign(&k, "event", 100, b"{\"n\":1}").unwrap_or_default();
        assert!(verify(&k, "event", "100", b"{\"n\":1}", &s, 100).is_ok());
        assert!(verify(&k, "event", "100", b"{\"n\":2}", &s, 100).is_err());
        assert!(verify(&k, "other", "100", b"{\"n\":1}", &s, 100).is_err());
        assert!(verify(&k, "event", "100", b"{\"n\":1}", &s, 401).is_err());
        assert!(verify(&k, "event", "100", b"{\"n\":1}", &s, 0).is_ok());
        assert!(verify(&k, "event", "0100", b"{\"n\":1}", &s, 100).is_err());
    }
    #[test]
    fn endpoint_keys_are_distinct() {
        let a = generate_secret().unwrap_or_default();
        let b = generate_secret().unwrap_or_default();
        assert_ne!(a, b);
        let s = sign(&a, "event", 100, b"{}").unwrap_or_default();
        assert!(verify(&b, "event", "100", b"{}", &s, 100).is_err());
    }
}
