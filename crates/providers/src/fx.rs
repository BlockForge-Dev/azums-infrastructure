//! Daily reference FX for explicit, expiring merchant prices. Not bank FX execution.
use crate::{Result, client};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rate {
    pub numerator: u128,
    pub denominator: u128,
}
impl Rate {
    pub fn parse(value: &str) -> Result<Self> {
        if value.len() > 64 || value.starts_with('-') || value.starts_with('+') {
            return Err("invalid exact FX rate");
        }
        let (mantissa, exponent) =
            value
                .split_once(['e', 'E'])
                .map_or(Ok((value, 0_i32)), |(m, e)| {
                    e.parse::<i32>()
                        .map(|e| (m, e))
                        .map_err(|_| "invalid FX exponent")
                })?;
        if !(-12..=12).contains(&exponent) {
            return Err("FX exponent exceeds bound");
        }
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if whole.is_empty()
            || !whole.bytes().all(|b| b.is_ascii_digit())
            || !fraction.bytes().all(|b| b.is_ascii_digit())
            || fraction.len() > 12
            || whole.len() + fraction.len() > 36
        {
            return Err("invalid exact FX mantissa");
        }
        let mut n = format!("{whole}{fraction}")
            .parse::<u128>()
            .map_err(|_| "FX rate overflow")?;
        let scale = i32::try_from(fraction.len()).map_err(|_| "FX scale overflow")? - exponent;
        let mut d = 1_u128;
        if scale >= 0 {
            d = 10_u128
                .checked_pow(scale as u32)
                .ok_or("FX scale overflow")?;
        } else {
            n = n
                .checked_mul(
                    10_u128
                        .checked_pow((-scale) as u32)
                        .ok_or("FX scale overflow")?,
                )
                .ok_or("FX rate overflow")?;
        }
        if n == 0 {
            return Err("positive FX rate required");
        }
        let (mut a, mut b) = (n, d);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        Ok(Self {
            numerator: n / a,
            denominator: d / a,
        })
    }
    /// Result follows Paystack's 100x API convention, including whole-XOF rounding.
    pub fn paystack_amount(&self, usd_minor: u64, currency: &str) -> Result<u64> {
        let n = u128::from(usd_minor)
            .checked_mul(self.numerator)
            .ok_or("quote overflow")?;
        let d = self
            .denominator
            .checked_mul(if currency == "XOF" { 100 } else { 1 })
            .ok_or("quote overflow")?;
        let rounded = n / d + u128::from(!n.is_multiple_of(d));
        let api = rounded
            .checked_mul(if currency == "XOF" { 100 } else { 1 })
            .ok_or("quote overflow")?;
        u64::try_from(api)
            .ok()
            .filter(|v| *v > 0)
            .ok_or("provider quote amount out of range")
    }
}
#[derive(Deserialize)]
pub struct ReferenceRates {
    pub result: String,
    pub base_code: String,
    pub time_last_update_unix: u64,
    pub time_next_update_unix: u64,
    pub rates: BTreeMap<String, Box<RawValue>>,
}
impl ReferenceRates {
    pub fn rate(&self, currency: &str) -> Result<Rate> {
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("ISO currency required");
        }
        Rate::parse(
            self.rates
                .get(currency)
                .ok_or("currency rate unavailable")?
                .get(),
        )
    }
    pub fn validate(&self, now: u64) -> Result<()> {
        if self.result != "success"
            || self.base_code != "USD"
            || self.rates.len() > 250
            || self.time_last_update_unix > now.saturating_add(300)
            || now.saturating_sub(self.time_last_update_unix) > 129600
            || self.time_next_update_unix <= self.time_last_update_unix
            || self.rate("USD")?
                != (Rate {
                    numerator: 1,
                    denominator: 1,
                })
        {
            return Err("reference FX response stale or invalid");
        }
        Ok(())
    }
}
pub async fn fetch_reference_rates(now: u64) -> Result<(ReferenceRates, String)> {
    let mut response = client()?
        .get("https://open.er-api.com/v6/latest/USD")
        .send()
        .await
        .map_err(|_| "reference FX provider unavailable")?;
    if !response.status().is_success() {
        return Err("reference FX request rejected");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "reference FX read unavailable")?
    {
        if bytes.len() + chunk.len() > 262144 {
            return Err("reference FX response exceeds bound");
        }
        bytes.extend_from_slice(&chunk);
    }
    let rates: ReferenceRates =
        serde_json::from_slice(&bytes).map_err(|_| "invalid reference FX response")?;
    rates.validate(now)?;
    Ok((
        rates,
        String::from_utf8(bytes).map_err(|_| "invalid reference FX encoding")?,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integer_quotes_preserve_minor_units_and_whole_xof() {
        let r = Rate::parse("1500.123456").unwrap_or_else(|_| panic!("exact rate"));
        assert_eq!(r.paystack_amount(9900, "NGN").ok(), Some(14851223));
        assert_eq!(
            Rate::parse("600.125")
                .and_then(|r| r.paystack_amount(100, "XOF"))
                .ok(),
            Some(60100)
        );
        assert_eq!(
            Rate::parse("1e-3").ok(),
            Some(Rate {
                numerator: 1,
                denominator: 1000
            })
        );
        assert!(r.paystack_amount(u64::MAX, "NGN").is_err());
        for v in ["NaN", "Infinity", "-1", "0", "1e99", "1.1234567890123"] {
            assert!(Rate::parse(v).is_err());
        }
    }
}
