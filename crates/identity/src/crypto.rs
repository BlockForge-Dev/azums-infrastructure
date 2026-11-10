use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, AeadCore, OsRng, Payload, rand_core::RngCore},
};
use argon2::{
    Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version,
    password_hash::{PasswordHash, SaltString},
};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    data_encoding::HEXLOWER.encode(&bytes)
}

pub fn random_seed() -> Vec<u8> {
    let mut bytes = vec![0u8; 20];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

pub fn hash(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn argon() -> Result<Argon2<'static>, &'static str> {
    Ok(Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(19456, 2, 1, None).map_err(|_| "password configuration failed")?,
    ))
}

pub fn password_hash(value: &str) -> Result<String, &'static str> {
    argon()?
        .hash_password(value.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|p| p.to_string())
        .map_err(|_| "password hashing failed")
}
pub fn password_valid(value: &str, encoded: &str) -> bool {
    let Ok(hash) = PasswordHash::new(encoded) else {
        return false;
    };
    argon().is_ok_and(|argon| argon.verify_password(value.as_bytes(), &hash).is_ok())
}

pub fn seal(key: &[u8; 32], context: &str, plaintext: &[u8]) -> Result<Vec<u8>, &'static str> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "encryption configuration failed")?;
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let encrypted = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: context.as_bytes(),
            },
        )
        .map_err(|_| "encryption failed")?;
    Ok([nonce.as_slice(), encrypted.as_slice()].concat())
}
pub fn unseal(key: &[u8; 32], context: &str, encrypted: &[u8]) -> Result<Vec<u8>, &'static str> {
    if encrypted.len() < 28 {
        return Err("invalid encrypted record");
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "encryption configuration failed")?;
    cipher
        .decrypt(
            Nonce::from_slice(&encrypted[..12]),
            Payload {
                msg: &encrypted[12..],
                aad: context.as_bytes(),
            },
        )
        .map_err(|_| "encrypted record could not be verified")
}

pub fn totp(seed: &[u8], step: u64, digits: u32) -> Result<String, &'static str> {
    let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(seed).map_err(|_| "OTP unavailable")?;
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 15) as usize;
    let value = u32::from_be_bytes([
        digest[offset] & 127,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]) % 10u32.pow(digits);
    Ok(format!("{value:0width$}", width = digits as usize))
}
pub fn verify_totp(seed: &[u8], code: &str, seconds: u64, last_step: i64) -> Option<i64> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let current = (seconds / 30) as i64;
    for step in [current, current - 1, current + 1] {
        if step < 0 || step <= last_step {
            continue;
        }
        let Ok(expected) = totp(seed, step as u64, 6) else {
            return None;
        };
        if bool::from(expected.as_bytes().ct_eq(code.as_bytes())) {
            return Some(step);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rfc6238_sha1_vectors() {
        for (time, expected) in [
            (59, "94287082"),
            (1111111109, "07081804"),
            (1111111111, "14050471"),
            (1234567890, "89005924"),
            (2000000000, "69279037"),
            (20000000000, "65353130"),
        ] {
            assert_eq!(
                totp(b"12345678901234567890", time / 30, 8).ok().as_deref(),
                Some(expected)
            );
        }
    }
    #[test]
    fn replay_and_expired_otp_rejected() {
        let code = match totp(b"12345678901234567890", 100, 6) {
            Ok(c) => c,
            Err(_) => panic!("fixture"),
        };
        assert_eq!(
            verify_totp(b"12345678901234567890", &code, 3000, 99),
            Some(100)
        );
        assert!(verify_totp(b"12345678901234567890", &code, 3000, 100).is_none());
        assert!(verify_totp(b"12345678901234567890", &code, 3300, -1).is_none());
    }
    #[test]
    fn encrypted_seed_is_bound_to_owner_and_detects_tampering() {
        let key = [7u8; 32];
        let mut record = match seal(&key, "user-a", b"seed") {
            Ok(r) => r,
            Err(_) => panic!("fixture"),
        };
        assert!(unseal(&key, "user-b", &record).is_err());
        assert_eq!(
            unseal(&key, "user-a", &record).ok().as_deref(),
            Some(b"seed".as_slice())
        );
        record[15] ^= 1;
        assert!(unseal(&key, "user-a", &record).is_err());
    }
    #[test]
    fn password_salts_and_argon_parameters() {
        let one = match password_hash("correct password fixture") {
            Ok(v) => v,
            Err(_) => panic!("fixture"),
        };
        let two = match password_hash("correct password fixture") {
            Ok(v) => v,
            Err(_) => panic!("fixture"),
        };
        assert_ne!(one, two);
        assert!(one.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
        assert!(password_valid("correct password fixture", &one));
        assert!(!password_valid("wrong password", &one));
    }
}
