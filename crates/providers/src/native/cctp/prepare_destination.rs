//! Fixed-route destination capacity before a Solana burn. Read-only observation,
//! not a promise about future mint fees or a customer spending authorization.
use super::*;

/// Opaque provider observation; customer JSON cannot construct this proof.
pub struct BaseCctpDestination {
    owner: String,
    amount_raw: String,
    budget_raw: String,
    observed_at: u64,
    document: Value,
}
impl BaseCctpDestination {
    pub fn validate(&self, owner: &str, amount: &str, budget: &str, now: u64) -> Result<()> {
        if now < self.observed_at
            || now - self.observed_at > 60
            || evm_address(owner)? != evm_address(&self.owner)?
            || amount != self.amount_raw
            || budget != self.budget_raw
        {
            return Err("Base CCTP destination observation changed or expired");
        }
        Ok(())
    }
    pub fn document(&self) -> Value {
        self.document.clone()
    }
}
fn address(value: &Value) -> Result<String> {
    let word = rpc_word(value)?;
    if !zero(&word[..12]) || zero(&word[12..]) {
        return Err("canonical nonzero destination contract address required");
    }
    Ok(format!("0x{}", hex(&word[12..])))
}
fn raw(value: &Value) -> Result<String> {
    azums_base::raw_from_hex(&format!("0x{}", hex(&rpc_word(value)?)))
        .map_err(|_| "exact destination asset amount required")
}
fn ge(left: &str, right: &str) -> Result<bool> {
    crate::balances::add_raw(left, "0")?;
    crate::balances::add_raw(right, "0")?;
    Ok(left.len() > right.len() || left.len() == right.len() && left >= right)
}
impl Alchemy {
    async fn capacity_word(
        &self,
        target: &str,
        signature: &str,
        args: &[u8],
        block: &str,
    ) -> Result<Value> {
        let data = [keccak(signature.as_bytes())[..4].to_vec(), args.to_vec()].concat();
        self.read(
            Network::BaseSepolia,
            "eth_call",
            json!([{"to":target,"data":format!("0x{}",hex(&data))},block]),
        )
        .await
    }
    /// Only official Solana USDC -> Base Sepolia USDC, with the customer's own
    /// existing EOA as recipient and required destination caller.
    pub async fn preflight_base_cctp_destination(
        &self,
        owner: &str,
        amount: &str,
        budget: &str,
    ) -> Result<BaseCctpDestination> {
        evm_address(owner)?;
        base::exact_units(amount, false)?;
        let maximum = budget
            .parse::<u128>()
            .map_err(|_| "bounded destination wei budget required")?;
        if maximum == 0 || maximum > 200_000_000_000_000_000 || maximum.to_string() != budget {
            return Err("canonical finite destination wei budget required");
        }
        let attesters = self.base_cctp_attesters().await?;
        if attesters.version != 1 {
            return Err("reviewed CCTP V2 destination message version required");
        }
        let observed_at = epoch()?;
        let bound_number = attesters.evidence["block_number"]
            .as_str()
            .ok_or("destination attester block missing")?;
        let block = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([bound_number, false]),
            )
            .await?;
        if block["hash"] != attesters.evidence["block_hash"] {
            return Err("destination attester inclusion changed");
        }
        let number = block["number"]
            .as_str()
            .ok_or("finalized destination block missing")?;
        let hash = block["hash"]
            .as_str()
            .ok_or("finalized destination hash missing")?;
        if quantity(&block["number"])? == 0 || unhex(hash)?.len() != 32 {
            return Err("exact finalized destination block required");
        }
        let owner_code = self
            .read(Network::BaseSepolia, "eth_getCode", json!([owner, number]))
            .await?;
        if !unhex(
            owner_code
                .as_str()
                .ok_or("destination owner code missing")?,
        )?
        .is_empty()
        {
            return Err("customer EOA required for the exact destination CCTP caller");
        }
        let minter = address(
            &self
                .capacity_word(BASE_MESSENGER, "localMinter()", &[], number)
                .await?,
        )?;
        let mut code = serde_json::Map::new();
        for target in [
            BASE_TRANSMITTER,
            BASE_MESSENGER,
            crate::balances::BASE_USDC,
            &minter,
        ] {
            let bytes = self
                .read(Network::BaseSepolia, "eth_getCode", json!([target, number]))
                .await?;
            let bytes = unhex(bytes.as_str().ok_or("destination protocol code missing")?)?;
            if bytes.is_empty() {
                return Err("deployed destination protocol contract required");
            }
            code.insert(target.into(), json!(crate::digest(&bytes)));
        }
        if address(
            &self
                .capacity_word(BASE_MESSENGER, "localMessageTransmitter()", &[], number)
                .await?,
        )? != BASE_TRANSMITTER.to_ascii_lowercase()
            || word32(
                &self
                    .capacity_word(BASE_MESSENGER, "messageBodyVersion()", &[], number)
                    .await?,
            )? != 1
            || rpc_word(
                &self
                    .capacity_word(
                        BASE_MESSENGER,
                        "remoteTokenMessengers(uint32)",
                        &base::uint_word(5),
                        number,
                    )
                    .await?,
            )? != solana_public(SOL_MESSENGER)?
            || address(
                &self
                    .capacity_word(&minter, "localTokenMessenger()", &[], number)
                    .await?,
            )? != BASE_MESSENGER.to_ascii_lowercase()
            || word32(&self.capacity_word(&minter, "paused()", &[], number).await?)? != 0
        {
            return Err(
                "active exact destination CCTP transmitter messenger minter route required",
            );
        }
        let pair = [
            base::uint_word(5),
            solana_public(crate::balances::SOL_USDC)?,
        ]
        .concat();
        if address(
            &self
                .capacity_word(&minter, "getLocalToken(uint32,bytes32)", &pair, number)
                .await?,
        )? != crate::balances::BASE_USDC.to_ascii_lowercase()
            || word32(
                &self
                    .capacity_word(crate::balances::BASE_USDC, "decimals()", &[], number)
                    .await?,
            )? != 6
            || word32(
                &self
                    .capacity_word(crate::balances::BASE_USDC, "paused()", &[], number)
                    .await?,
            )? != 0
            || word32(
                &self
                    .capacity_word(
                        crate::balances::BASE_USDC,
                        "isBlacklisted(address)",
                        &base::address_word(owner)?,
                        number,
                    )
                    .await?,
            )? != 0
            || word32(
                &self
                    .capacity_word(
                        crate::balances::BASE_USDC,
                        "isMinter(address)",
                        &base::address_word(&minter)?,
                        number,
                    )
                    .await?,
            )? != 1
        {
            return Err("official active six-decimal destination USDC route required");
        }
        let fee_recipient = address(
            &self
                .capacity_word(BASE_MESSENGER, "feeRecipient()", &[], number)
                .await?,
        )?;
        if word32(
            &self
                .capacity_word(
                    crate::balances::BASE_USDC,
                    "isBlacklisted(address)",
                    &base::address_word(&fee_recipient)?,
                    number,
                )
                .await?,
        )? != 0
        {
            return Err("destination protocol fee recipient requires review");
        }
        let allowance = raw(&self
            .capacity_word(
                crate::balances::BASE_USDC,
                "minterAllowance(address)",
                &base::address_word(&minter)?,
                number,
            )
            .await?)?;
        if !ge(&allowance, amount)? {
            return Err("destination protocol mint allowance below original principal");
        }
        let native = self
            .read(
                Network::BaseSepolia,
                "eth_getBalance",
                json!([owner, number]),
            )
            .await?;
        let native =
            azums_base::raw_from_hex(native.as_str().ok_or("destination ETH balance missing")?)
                .map_err(|_| "exact destination ETH balance required")?;
        if !ge(&native, budget)? {
            return Err("customer destination ETH does not cover its independent budget");
        }
        let again = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        if again["hash"] != hash
            || again["number"] != number
            || epoch()?.saturating_sub(observed_at) > 60
            || epoch()?.saturating_sub(attesters.observed_at) > 60
        {
            return Err("destination capacity changed or expired");
        }
        let document = json!({"network":"base_sepolia","owner":owner,"amount_raw":amount,"native_budget_wei":budget,"native_balance_wei":native,"observed_at_epoch":observed_at,
            "block_number":number,"block_hash":hash,"protocol_code_sha256":code,"destination_attesters":attesters.document(),"mint_allowance_raw":allowance,
            "basis":"single_provider_finalized_block_bound_destination_capacity","future_mint_fee_quote_available":false,"future_mint_guaranteed":false,"financial_admission_authorized":false,"independent_finality_certified":false});
        Ok(BaseCctpDestination {
            owner: owner.into(),
            amount_raw: amount.into(),
            budget_raw: budget.into(),
            observed_at,
            document,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::cctp::tests::need;
    #[test]
    fn destination_observation_cannot_extend_authorization_or_change_amount_wallet_budget() {
        let proof = BaseCctpDestination {
            owner: "0x1111111111111111111111111111111111111111".into(),
            amount_raw: "1000000".into(),
            budget_raw: "1000000000000".into(),
            observed_at: 1000,
            document: json!({"financial_admission_authorized":false}),
        };
        need(proof.validate(&proof.owner, &proof.amount_raw, &proof.budget_raw, 1060));
        for (owner, amount, budget, time) in [
            (&*proof.owner, "1000000", &*proof.budget_raw, 1061),
            (&*proof.owner, "1000000", &*proof.budget_raw, 999),
            (
                "0x2222222222222222222222222222222222222222",
                "1000000",
                &*proof.budget_raw,
                1000,
            ),
            (&*proof.owner, "999999", &*proof.budget_raw, 1000),
            (&*proof.owner, "1000000", "1000000000001", 1000),
        ] {
            assert!(proof.validate(owner, amount, budget, time).is_err());
        }
        assert_eq!(proof.document()["financial_admission_authorized"], false);
    }
    #[test]
    fn exact_destination_abi_rejects_truncation_zero_addresses_and_nonzero_padding() {
        let word = need(base::address_word(BASE_MESSENGER));
        let valid = json!(format!("0x{}", hex(&word)));
        assert_eq!(need(address(&valid)), BASE_MESSENGER.to_ascii_lowercase());
        for value in [
            json!("0x00"),
            json!(format!("0x{}", hex(&[0; 32]))),
            json!(format!("0x{}", hex(&[1; 32]))),
            json!(null),
        ] {
            assert!(address(&value).is_err());
        }
        assert!(need(ge(
            "100000000000000000000000000000000001",
            "100000000000000000000000000000000000"
        )));
        assert!(!need(ge(
            "99999999999999999999999999999999999",
            "100000000000000000000000000000000000"
        )));
    }
}
