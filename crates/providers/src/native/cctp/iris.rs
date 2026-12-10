//! Fixed Circle sandbox API. A response is untrusted until native byte binding
//! and the current destination-chain attester quorum both verify it.
use super::*;

pub struct Iris {
    http: reqwest::Client,
}
pub enum AttestationState {
    Pending,
    Verified(VerifiedAttestation),
}
impl Iris {
    pub fn staging(environment: &str) -> Result<Self> {
        crate::test_environment(environment)?;
        Ok(Self {
            http: crate::client()?,
        })
    }
    /// Exactly one read of the original included source hash. The existing
    /// durable worker must schedule polling; this never retries or replaces a
    /// burn, signs a message, posts a ledger credit or creates usage.
    pub async fn poll(
        &self,
        source: &SourceBurn,
        destination: &Attesters,
    ) -> Result<AttestationState> {
        transaction_hash(source.message.source, source.transaction_id())?;
        if source.message.destination != destination.network {
            return Err("CCTP attester snapshot is for a different destination");
        }
        let response = self
            .http
            .get(format!(
                "https://iris-api-sandbox.circle.com/v2/messages/{}",
                domain(source.message.source)
            ))
            .query(&[("transactionHash", source.transaction_id())])
            .send()
            .await
            .map_err(|_| "Circle attestation service unavailable")?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(AttestationState::Pending);
        }
        parse(
            &crate::bounded_json(response).await?,
            source,
            destination,
            epoch()?,
        )
    }
}
fn transaction_hash(network: Network, hash: &str) -> Result<()> {
    match network {
        Network::BaseSepolia => {
            azums_base::hex(hash, 32)?;
        }
        Network::SolanaDevnet => {
            azums_solana::base58(hash, 64)?;
        }
    }
    Ok(())
}
fn same_hash(network: Network, a: &str, b: &str) -> Result<bool> {
    transaction_hash(network, a)?;
    transaction_hash(network, b)?;
    Ok(match network {
        Network::BaseSepolia => a.eq_ignore_ascii_case(b),
        Network::SolanaDevnet => a == b,
    })
}
fn bytes(value: &Value, key: &str, max: usize) -> Result<Vec<u8>> {
    let encoded = value[key]
        .as_str()
        .filter(|v| v.starts_with("0x") && v.len() <= 2 + max * 2)
        .ok_or("bounded native Circle message/attestation bytes required")?;
    unhex(encoded)
}
fn parse(
    value: &Value,
    source: &SourceBurn,
    destination: &Attesters,
    now: u64,
) -> Result<AttestationState> {
    let source_hash = value["sourceTxHash"]
        .as_str()
        .ok_or("Circle source transaction identity missing")?;
    if !same_hash(source.message.source, source_hash, source.transaction_id())? {
        return Err("Circle response belongs to a different source transaction");
    }
    let messages = value["messages"]
        .as_array()
        .filter(|v| v.len() <= 1)
        .ok_or("exactly one original CCTP burn message required")?;
    let Some(row) = messages.first() else {
        return Ok(AttestationState::Pending);
    };
    if row["cctpVersion"] != 2 {
        return Err("Circle response is not CCTP V2");
    }
    match row["status"].as_str() {
        Some("pending_confirmations") => Ok(AttestationState::Pending),
        Some("complete") => {
            let raw = bytes(row, "message", LENGTH)?;
            let attestation = bytes(row, "attestation", 16 * 65)?;
            let message = MessageBytes::parse(&raw)?;
            let bound = message.bind_source(source.message())?;
            Ok(AttestationState::Verified(destination.verify(
                &bound,
                &attestation,
                now,
            )?))
        }
        _ => Err("Circle attestation status is unsupported or uncertain"),
    }
}

#[cfg(test)]
mod tests;
