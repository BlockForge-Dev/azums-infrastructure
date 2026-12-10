//! Bounded WebAuthn `none` registration and ES256 ownership verification.
use super::*;
use ciborium::Value as Cbor;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
#[cfg(test)]
mod tests;

#[derive(Clone)]
pub struct RegisteredCredential {
    pub public_key: Vec<u8>,
    pub counter: u32,
    pub backup_eligible: bool,
}

fn one(input: &mut &[u8]) -> Result<Cbor> {
    ciborium::de::from_reader_with_recursion_limit(input, 8)
        .map_err(|_| "bounded valid CBOR required")
}
fn map(value: &Cbor, size: usize) -> Result<&[(Cbor, Cbor)]> {
    match value {
        Cbor::Map(rows) if rows.len() == size => {
            for (i, (key, _)) in rows.iter().enumerate() {
                if rows[..i].iter().any(|(other, _)| other == key) {
                    return Err("duplicate CBOR key");
                }
            }
            Ok(rows)
        }
        _ => Err("exact public credential map required"),
    }
}
fn field<'a>(rows: &'a [(Cbor, Cbor)], key: &Cbor) -> Result<&'a Cbor> {
    rows.iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or("public credential field missing")
}
fn bytes(value: &Cbor) -> Result<&[u8]> {
    match value {
        Cbor::Bytes(v) => Ok(v),
        _ => Err("credential bytes required"),
    }
}
fn number(value: i64) -> Cbor {
    Cbor::Integer(value.into())
}
fn flags(value: u8) -> Result<()> {
    if value & 5 != 5 || value & 16 != 0 && value & 8 == 0 {
        return Err("verified user presence and valid backup flags required");
    }
    Ok(())
}
pub(super) fn parse(attestation: &Attestation, origin: &str) -> Result<RegisteredCredential> {
    let origin = reqwest::Url::parse(origin).map_err(|_| "exact wallet origin required")?;
    if origin.scheme() != "https"
        || origin.path() != "/"
        || origin.query().is_some()
        || origin.fragment().is_some()
        || !origin.username().is_empty()
        || origin.password().is_some()
    {
        return Err("exact secure wallet origin required");
    }
    let rp = origin.host_str().ok_or("wallet RP missing")?;
    let encoded = decode(&attestation.attestation_object, 32, 16384)?;
    let mut input = encoded.as_slice();
    let object = one(&mut input)?;
    if !input.is_empty() {
        return Err("trailing registration bytes");
    }
    let rows = map(&object, 3)?;
    if field(rows, &Cbor::Text("fmt".into()))? != &Cbor::Text("none".into())
        || !map(field(rows, &Cbor::Text("attStmt".into()))?, 0)?.is_empty()
    {
        return Err("only requested none attestation is supported");
    }
    let auth = bytes(field(rows, &Cbor::Text("authData".into()))?)?;
    if auth.len() < 55 || auth[..32] != Sha256::digest(rp.as_bytes())[..] || auth[32] & 64 == 0 {
        return Err("registration RP or attested credential data mismatch");
    }
    flags(auth[32])?;
    let length = usize::from(u16::from_be_bytes([auth[53], auth[54]]));
    let id = decode(&attestation.credential_id, 16, 1024)?;
    if length != id.len() || auth.len() < 55 + length || auth[55..55 + length] != id {
        return Err("attested credential ID differs from the original");
    }
    let mut tail = &auth[55 + length..];
    let key = one(&mut tail)?;
    let cose = map(&key, 5)?;
    if field(cose, &number(1))? != &number(2)
        || field(cose, &number(3))? != &number(-7)
        || field(cose, &number(-1))? != &number(1)
    {
        return Err("only ES256 P256 public credentials are supported");
    }
    let x = bytes(field(cose, &number(-2))?)?;
    let y = bytes(field(cose, &number(-3))?)?;
    if x.len() != 32 || y.len() != 32 {
        return Err("exact P256 coordinates required");
    }
    if auth[32] & 128 != 0 {
        let extensions = one(&mut tail)?;
        if !matches!(extensions, Cbor::Map(ref rows) if rows.len() <= 32) {
            return Err("bounded authenticator extensions required");
        }
    }
    if !tail.is_empty() {
        return Err("unexpected authenticator bytes");
    }
    let counter = u32::from_be_bytes(auth[33..37].try_into().map_err(|_| "counter missing")?);
    Ok(RegisteredCredential {
        public_key: [vec![4], x.to_vec(), y.to_vec()].concat(),
        counter,
        backup_eligible: auth[32] & 8 != 0,
    })
}

pub(super) fn verify(
    assertion: &Assertion,
    registration: &RegisteredCredential,
    previous: u32,
) -> Result<()> {
    let auth = decode(&assertion.authenticator_data, 37, 2048)?;
    flags(auth[32])?;
    if auth[32] & 64 != 0 || (auth[32] & 8 != 0) != registration.backup_eligible {
        return Err("assertion credential flags changed");
    }
    let mut extensions = &auth[37..];
    if auth[32] & 128 != 0
        && !matches!(one(&mut extensions)?, Cbor::Map(ref rows) if rows.len() <= 32)
    {
        return Err("bounded assertion extensions required");
    }
    if !extensions.is_empty() {
        return Err("unexpected assertion bytes");
    }
    let counter = u32::from_be_bytes(auth[33..37].try_into().map_err(|_| "counter missing")?);
    let previous = previous.max(registration.counter);
    if (previous > 0 || counter > 0) && counter <= previous {
        return Err("credential counter did not advance");
    }
    let client = decode(&assertion.client_data_json, 16, 8192)?;
    let message = [auth, Sha256::digest(client).to_vec()].concat();
    let signature = decode(&assertion.signature, 8, 160)?;
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &registration.public_key)
        .verify(&message, &signature)
        .map_err(|_| "customer credential signature invalid")
}
