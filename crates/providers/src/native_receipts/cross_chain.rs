//! Parent settlement semantics survive signing and independent verification.
use super::*;
fn units(v: &Value, name: &str) -> Result<u64> {
    let s = v[name].as_str().ok_or("cross-chain exact amount missing")?;
    let n = s
        .parse::<u64>()
        .map_err(|_| "cross-chain amount overflow")?;
    if n.to_string() != s || n > 100_000_000 {
        return Err("cross-chain amount is not canonical and bounded");
    }
    Ok(n)
}
pub(super) fn validate(doc: &Document) -> Result<()> {
    let r = &doc.source_record;
    let f = &doc.facts;
    let src = r["source_network"]
        .as_str()
        .ok_or("source network missing")?;
    let dst = r["destination_network"]
        .as_str()
        .ok_or("destination network missing")?;
    if src == dst
        || !matches!(src, "base_sepolia" | "solana_devnet")
        || dst != f.network
        || r["id"].as_str() != Some(doc.source_id.to_string().as_str())
    {
        return Err("cross-chain parent route differs");
    }
    let amount = units(r, "amount_raw")?;
    let maximum = units(r, "max_protocol_fee_raw")?;
    if maximum >= amount
        || units(r, "minimum_net_raw")? != amount - maximum
        || f.expected_raw.as_deref() != Some((amount - maximum).to_string().as_str())
    {
        return Err("cross-chain obligation is minimum net destination principal");
    }
    match f.status {
        Status::ObservedComplete => {
            let net = units(r, "net_amount_raw")?;
            let fee = units(r, "protocol_fee_raw")?;
            let c = &r["completion"];
            let s = &r["source_observation"];
            let d = &r["destination_observation"];
            if r["state"] != "completed"
                || r["source_recovery_status"] != "ready"
                || net == 0
                || fee > maximum
                || net + fee != amount
                || f.observed_raw.as_deref() != Some(net.to_string().as_str())
                || c["native_workflow_settlement_observed"] != true
                || units(c, "amount_raw")? != amount
                || units(c, "net_amount_raw")? != net
                || units(c, "protocol_fee_raw")? != fee
                || c["source_burn"] != *s
                || c["destination_mint"] != *d
                || s["source_burn_verified"] != true
                || s["destination_mint_verified"] != false
                || s["source_network"] != src
                || s["destination_network"] != dst
                || d["destination_network"] != dst
                || d["destination_mint_verified"] != true
                || d["source_burn_verified"] != false
                || units(d, "net_amount_raw")? != net
                || s["source_transaction_id"] != r["source_transaction_id"]
                || d["destination_transaction_id"] != r["destination_transaction_id"]
                || s["source_transaction_id"]
                    .as_str()
                    .is_none_or(str::is_empty)
                || d["destination_transaction_id"]
                    .as_str()
                    .is_none_or(str::is_empty)
                || f.provider_evidence_sha256
                    != [
                        digest(s.to_string().as_bytes()),
                        digest(d.to_string().as_bytes()),
                    ]
            {
                return Err(
                    "cross-chain completion requires both original observations and conserved net principal",
                );
            }
        }
        Status::FailedFinalized => {
            if r["state"] != "source_failed" {
                return Err("a failed mint is not a failed untouched source payment");
            }
        }
        Status::Uncertain | Status::Pending | Status::Expired | Status::Review => {
            if f.observed_raw.is_some() {
                return Err("unsettled cross-chain outcome cannot assert destination value");
            }
        }
        _ => return Err("cross-chain parent cannot inherit an internal leg classification"),
    }
    Ok(())
}
