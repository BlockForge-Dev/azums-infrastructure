//! Exact issuer identities and integer-only amounts. No financial operations enabled.
pub mod sources;
use azums_platform::db::{self, PgPool};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const MANIFEST: &str = include_str!("manifest.json");
pub const SHA256: &str = "99a4bf3424dbc34187c1e1ef700662d1b4dc132e84d6ed5ba80282f9f7d5dcc6";
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub asset_id: String,
    pub asset_version: String,
    pub network_id: String,
    pub symbol: String,
    pub issuer: String,
    pub token_identifier: String,
    pub decimals: u8,
    pub max_raw_units: String,
    pub token_program: Option<String>,
    pub issuer_source: String,
    pub operations: std::collections::BTreeMap<String, bool>,
}
pub fn manifest() -> Result<Value, &'static str> {
    if format!("{:x}", Sha256::digest(MANIFEST.as_bytes())) != SHA256 {
        return Err("registry digest mismatch");
    }
    serde_json::from_str(MANIFEST).map_err(|_| "invalid embedded registry")
}
pub fn asset(id: &str, version: &str) -> Result<Asset, &'static str> {
    let m = manifest()?;
    let values = m["assets"].as_array().ok_or("invalid registry assets")?;
    let found = values
        .iter()
        .find(|a| a["asset_id"] == id && a["asset_version"] == version)
        .ok_or("unknown asset or version")?;
    serde_json::from_value(found.clone()).map_err(|_| "invalid registry asset")
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub asset_id: String,
    pub asset_version: String,
    pub network_id: String,
    pub token_identifier: String,
    pub decimals: u8,
}
pub fn resolve(input: Identity) -> Result<Asset, &'static str> {
    let a = asset(&input.asset_id, &input.asset_version)?;
    // EVM addresses identify bytes; case never changes identity. SPL is case-sensitive.
    let same_token = if a.network_id == "base-mainnet" {
        input
            .token_identifier
            .eq_ignore_ascii_case(&a.token_identifier)
    } else {
        input.token_identifier == a.token_identifier
    };
    if input.network_id != a.network_id || input.decimals != a.decimals || !same_token {
        return Err("network, exact issuer token and decimals must match the asset version");
    }
    Ok(a)
}
fn raw(value: &str, a: &Asset) -> Result<String, &'static str> {
    if value.is_empty()
        || value.len() > a.max_raw_units.len()
        || !value.bytes().all(|b| b.is_ascii_digit())
        || (value.len() > 1 && value.starts_with('0'))
        || (value.len() == a.max_raw_units.len() && value > a.max_raw_units.as_str())
    {
        return Err("canonical integer string within asset raw-unit limit required");
    }
    Ok(value.to_owned())
}
pub fn to_raw(value: &str, a: &Asset) -> Result<String, &'static str> {
    if value.len() > 90 || value.is_empty() {
        return Err("bounded decimal string required");
    }
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
        || fraction.len() > usize::from(a.decimals)
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || (value.contains('.') && fraction.is_empty())
    {
        return Err("canonical decimal string with no rounding or exponent required");
    }
    let combined = format!(
        "{whole}{fraction}{}",
        "0".repeat(usize::from(a.decimals) - fraction.len())
    );
    let trimmed = combined.trim_start_matches('0');
    raw(if trimmed.is_empty() { "0" } else { trimmed }, a)
}
pub fn to_decimal(value: &str, a: &Asset) -> Result<String, &'static str> {
    let value = raw(value, a)?;
    let padded = format!("{:0>width$}", value, width = usize::from(a.decimals) + 1);
    let (whole, fraction) = padded.split_at(padded.len() - usize::from(a.decimals));
    let fraction = fraction.trim_end_matches('0');
    Ok(if fraction.is_empty() {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    })
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversion {
    pub asset_id: String,
    pub asset_version: String,
    pub direction: String,
    pub value: String,
}
pub fn convert(input: Conversion) -> Result<Value, &'static str> {
    let a = asset(&input.asset_id, &input.asset_version)?;
    let (units, decimal) = match input.direction.as_str() {
        "to_raw" => {
            let units = to_raw(&input.value, &a)?;
            let decimal = to_decimal(&units, &a)?;
            (units, decimal)
        }
        "to_decimal" => (raw(&input.value, &a)?, to_decimal(&input.value, &a)?),
        _ => return Err("direction must be to_raw or to_decimal"),
    };
    Ok(
        json!({"asset_id":a.asset_id,"asset_version":a.asset_version,"raw_units":units,"decimal":decimal,"decimals":a.decimals,"manifest_sha256":SHA256}),
    )
}
pub async fn install(pool: &PgPool) -> Result<(), &'static str> {
    let m = manifest()?;
    let version = m["manifest_version"]
        .as_str()
        .ok_or("invalid manifest version")?;
    db::query("INSERT INTO asset_registry_versions(version,sha256,manifest) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
        .bind(version).bind(SHA256).bind(MANIFEST).execute(pool).await.map_err(|_|"registry installation failed")?;
    let exact:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM asset_registry_versions WHERE version=$1 AND sha256=$2 AND manifest=$3)")
        .bind(version).bind(SHA256).bind(MANIFEST).fetch_one(pool).await.map_err(|_|"registry verification failed")?;
    if !exact {
        return Err("registry version already has different immutable content");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_and_disabled_operations() -> Result<(), &'static str> {
        for id in ["USDC_SOL", "USDT_SOL", "USDC_BASE"] {
            let a = asset(id, "2026-11-12.1")?;
            assert!(a.operations.values().all(|enabled| !*enabled));
            assert_eq!(a.decimals, 6);
        }
        assert!(asset("USDT_BASE", "2026-11-12.1").is_err());
        assert!(asset("USDC_SOL", "old").is_err());
        Ok(())
    }
    #[test]
    fn limits_and_invalid_amounts() -> Result<(), &'static str> {
        for id in ["USDC_SOL", "USDT_SOL", "USDC_BASE"] {
            let a = asset(id, "2026-11-12.1")?;
            assert_eq!(
                to_raw(&to_decimal(&a.max_raw_units, &a)?, &a)?,
                a.max_raw_units
            );
            assert!(to_decimal(&(a.max_raw_units.clone() + "0"), &a).is_err());
            for invalid in [
                "",
                " 1",
                "1 ",
                "+1",
                "-1",
                "01",
                ".1",
                "1.",
                "1e6",
                "NaN",
                "0.0000001",
                "0.0000000",
                "1.2.3",
                "\u{0661}",
            ] {
                assert!(to_raw(invalid, &a).is_err(), "{invalid}");
            }
            assert_eq!(to_raw("0.000001", &a)?, "1");
            assert_eq!(to_raw("0", &a)?, "0");
        }
        let a = asset("USDC_SOL", "2026-11-12.1")?;
        assert!(to_raw("18446744073709.551616", &a).is_err());
        let a = asset("USDC_BASE", "2026-11-12.1")?;
        let above =
            "115792089237316195423570985008687907853269984665640564039457584007913129639936";
        assert!(to_decimal(above, &a).is_err());
        Ok(())
    }
    #[test]
    fn generated_integer_roundtrip_properties() -> Result<(), &'static str> {
        let mut seed = 0xd3e7_a921_18c5_u64;
        for id in ["USDC_SOL", "USDT_SOL", "USDC_BASE"] {
            let a = asset(id, "2026-11-12.1")?;
            for _ in 0..10000 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                let mut value = seed.to_string();
                if id == "USDC_BASE" {
                    value = format!("{seed}{seed}{seed}");
                }
                assert_eq!(to_raw(&to_decimal(&value, &a)?, &a)?, value);
            }
        }
        Ok(())
    }
}
