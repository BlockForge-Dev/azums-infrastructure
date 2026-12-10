//! Read-only, finalized ownership/code binding. Public customer input cannot
//! choose the trusted implementation, EntryPoint, factory or approved code.
use super::*;
use crate::alchemy::Alchemy;
use std::{io::Read, path::Path};
use uuid::Uuid;

const IMPLEMENTATION_SLOT: &str =
    "0x360894a13ba1a3210667c828492db98dca3e2076cc3735a920a3ca505d382bbc";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeApproval {
    purpose: String,
    environment: String,
    approval_id: Uuid,
    issued_at_epoch: u64,
    expires_at_epoch: u64,
    light_account_release: String,
    factory_code_sha256: String,
    implementation_code_sha256: String,
    proxy_code_sha256: String,
    entry_point_code_sha256: String,
}
/// Operator-supplied public code pins, not a customer financial permission.
pub struct ApprovedAccountCode(CodeApproval);
pub(super) fn clock() -> Result<u64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_secs())
        .map_err(|_| "account observation clock unavailable")
}
impl ApprovedAccountCode {
    pub(super) fn entry_code_pin(&self) -> &str {
        &self.0.entry_point_code_sha256
    }
    // Only the authenticated original-operation archive calls this. The result
    // is a receipt code pin, never a renewed ApprovedAccountCode capability.
    pub(super) fn retained_entry_code_pin(
        document: &str,
        digest: &str,
        captured_at: u64,
    ) -> Result<String> {
        let original =
            Self(serde_json::from_str(document).map_err(|_| "original code review invalid")?);
        original.validate(captured_at)?;
        if original.fingerprint()? != digest || original.original_document()? != document {
            return Err("original code review changed");
        }
        Ok(original.0.entry_point_code_sha256)
    }
    pub fn original_document(&self) -> Result<String> {
        serde_json::to_string(&self.0).map_err(|_| "code review encoding failed")
    }
    pub fn document(&self) -> Result<String> {
        serde_json::to_string(&self.0).map_err(|_| "code review encoding failed")
    }
    pub(super) fn fingerprint(&self) -> Result<String> {
        Ok(crate::digest(
            &serde_json::to_vec(&self.0).map_err(|_| "code approval encoding failed")?,
        ))
    }
    pub(super) fn id(&self) -> Uuid {
        self.0.approval_id
    }
    pub(super) fn expires_at(&self) -> u64 {
        self.0.expires_at_epoch
    }
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        crate::test_environment(environment)?;
        let mut raw = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "reviewed account code pins unavailable")?
            .take(4097)
            .read_to_end(&mut raw)
            .map_err(|_| "reviewed code pins unreadable")?;
        if raw.len() > 4096 {
            return Err("code pin file exceeds bound");
        }
        let approval =
            Self(serde_json::from_slice(&raw).map_err(|_| "invalid reviewed code pins")?);
        approval.validate(clock()?)?;
        Ok(approval)
    }
    fn validate(&self, now: u64) -> Result<()> {
        let a = &self.0;
        if a.purpose != "azums_base_light_v2_code_review"
            || a.environment != "staging"
            || a.approval_id.is_nil()
            || a.light_account_release != LIGHT_RELEASE
            || a.issued_at_epoch > now
            || a.expires_at_epoch <= now
            || a.expires_at_epoch.saturating_sub(a.issued_at_epoch) > 86400
        {
            return Err("current bounded staging account code review required");
        }
        for pin in [
            &a.factory_code_sha256,
            &a.implementation_code_sha256,
            &a.proxy_code_sha256,
            &a.entry_point_code_sha256,
        ] {
            if pin.len() != 64
                || !pin
                    .bytes()
                    .all(|v| v.is_ascii_digit() || (b'a'..=b'f').contains(&v))
                || pin.bytes().all(|v| v == b'0')
            {
                return Err("explicit canonical account code hashes required");
            }
        }
        Ok(())
    }
}
/// Only verified genuine RPC reads construct this value in a non-test build.
/// It never grants signing authority or assumes provider gas coverage.
pub struct OwnedLightAccount {
    owner: String,
    account: String,
    salt: String,
    nonce: String,
    usdc_raw: String,
    native_raw: String,
    position: u64,
    block_hash: String,
    approval_id: Uuid,
    approval_sha256: String,
    observed_at: u64,
    evidence_sha256: String,
}
impl OwnedLightAccount {
    pub fn owner(&self) -> &str {
        &self.owner
    }
    pub fn account(&self) -> &str {
        &self.account
    }
    pub fn nonce(&self) -> &str {
        &self.nonce
    }
    pub fn document(&self) -> Value {
        json!({"network":"base_sepolia","owner":self.owner,"account":self.account,"salt":self.salt,"nonce":self.nonce,"asset":"USDC","decimals":6,"usdc_raw":self.usdc_raw,"native_wei_raw":self.native_raw,"position":self.position,"block_hash":self.block_hash,"code_approval_id":self.approval_id,"code_approval_sha256":self.approval_sha256,"observed_at_epoch":self.observed_at,"evidence_sha256":self.evidence_sha256,"basis":"single_provider_finalized_account_code_and_owner","ownership_verified":true,"provider_sponsorship_verified":false,"financial_admission_authorized":false,"signing_authorization_granted":false,"independent_finality_certified":false})
    }
    pub fn validate(
        &self,
        approval: &ApprovedAccountCode,
        owner: &str,
        account: &str,
        now: u64,
    ) -> Result<()> {
        approval.validate(now)?;
        if !self.owner.eq_ignore_ascii_case(owner)
            || !self.account.eq_ignore_ascii_case(account)
            || self.approval_id != approval.0.approval_id
            || self.approval_sha256 != approval.fingerprint()?
            || now < self.observed_at
            || now - self.observed_at > 60
        {
            return Err("fresh original owner and account proof required");
        }
        Ok(())
    }
}
struct Observation {
    block: Value,
    after: Value,
    owner_code: Value,
    account_code: Value,
    implementation_code: Value,
    factory_code: Value,
    entry_code: Value,
    implementation: Value,
    owner: Value,
    entry_point: Value,
    predicted: Value,
    factory_implementation: Value,
    nonce: Value,
    usdc: Value,
    native: Value,
    decimals: Value,
}
fn word_bytes(v: &Value) -> Result<Vec<u8>> {
    let value = v.as_str().ok_or("exact account RPC word required")?;
    if !value.starts_with("0x") || value.len() != 66 {
        return Err("exact account RPC word required");
    }
    unhex(value)
}
fn word_address(v: &Value, expected: &str) -> Result<()> {
    if word_bytes(v)? != address(expected)? {
        return Err("account owner or fixed contract binding differs");
    }
    Ok(())
}
pub(super) fn code(value: &Value, pin: &str) -> Result<()> {
    let raw = value
        .as_str()
        .filter(|v| v.starts_with("0x") && v.len() <= 131074)
        .ok_or("bounded deployed account code required")?;
    let bytes = HEXLOWER
        .decode(raw[2..].to_ascii_lowercase().as_bytes())
        .map_err(|_| "invalid reviewed account code encoding")?;
    if bytes.is_empty() || crate::digest(&bytes) != pin {
        return Err("deployed account code differs from reviewed release");
    }
    Ok(())
}
fn snapshot(
    approval: &ApprovedAccountCode,
    owner: &str,
    account: &str,
    salt: &str,
    o: Observation,
    observed_at: u64,
) -> Result<OwnedLightAccount> {
    approval.validate(observed_at)?;
    evm_address(owner)?;
    evm_address(account)?;
    exact(salt, u64::MAX, true)?;
    if owner.eq_ignore_ascii_case(account) || o.owner_code != "0x" {
        return Err("separate customer EOA and deployed smart account required");
    }
    let position = usdc::quantity(&o.block["number"])?;
    let hash = o.block["hash"]
        .as_str()
        .ok_or("account finalized block hash missing")?
        .to_owned();
    if position == 0
        || hash.len() != 66
        || unhex(&hash)?.len() != 32
        || o.after["hash"] != hash
        || o.after["number"] != o.block["number"]
    {
        return Err("account finalized block changed or is incomplete");
    }
    let a = &approval.0;
    code(&o.account_code, &a.proxy_code_sha256)?;
    code(&o.implementation_code, &a.implementation_code_sha256)?;
    code(&o.factory_code, &a.factory_code_sha256)?;
    code(&o.entry_code, &a.entry_point_code_sha256)?;
    word_address(&o.implementation, LIGHT_IMPLEMENTATION)?;
    word_address(&o.factory_implementation, LIGHT_IMPLEMENTATION)?;
    word_address(&o.owner, owner)?;
    word_address(&o.entry_point, ENTRY_POINT)?;
    word_address(&o.predicted, account)?;
    let nonce = word_bytes(&o.nonce)?;
    if nonce[..24].iter().any(|v| *v != 0) {
        return Err("only the reviewed default nonce lane is supported");
    }
    let nonce = u64::from_be_bytes(
        nonce[24..]
            .try_into()
            .map_err(|_| "account nonce missing")?,
    )
    .to_string();
    if word_bytes(&o.decimals)? != uint(6) {
        return Err("official six-decimal USDC required");
    }
    let usdc_raw = azums_base::raw_from_hex(
        o.usdc
            .as_str()
            .ok_or("exact smart account USDC balance missing")?,
    )?;
    let native_raw = azums_base::raw_from_hex(
        o.native
            .as_str()
            .ok_or("exact smart account native balance missing")?,
    )?;
    let evidence = json!([
        o.block,
        o.after,
        o.owner_code,
        o.account_code,
        o.implementation_code,
        o.factory_code,
        o.entry_code,
        o.implementation,
        o.owner,
        o.entry_point,
        o.predicted,
        o.factory_implementation,
        o.nonce,
        o.usdc,
        o.native,
        o.decimals
    ]);
    Ok(OwnedLightAccount {
        owner: owner.into(),
        account: account.into(),
        salt: salt.into(),
        nonce,
        usdc_raw,
        native_raw,
        position,
        block_hash: hash,
        approval_id: a.approval_id,
        approval_sha256: approval.fingerprint()?,
        observed_at,
        evidence_sha256: crate::digest(
            &serde_json::to_vec(&evidence).map_err(|_| "account evidence encoding failed")?,
        ),
    })
}
impl Alchemy {
    async fn light_call(
        &self,
        target: &str,
        signature: &str,
        args: Vec<u8>,
        block: &str,
    ) -> Result<Value> {
        self.read(Network::BaseSepolia,"eth_call",json!([{"to":target,"data":format!("0x{}",hex(&[keccak(signature.as_bytes())[..4].to_vec(),args].concat()))},block])).await
    }
    /// No deployment, policy request, signature, token approval or transaction.
    pub async fn observe_light_account(
        &self,
        approval: &ApprovedAccountCode,
        owner: &str,
        account: &str,
        salt: &str,
    ) -> Result<OwnedLightAccount> {
        let observed_at = clock()?;
        approval.validate(observed_at)?;
        evm_address(owner)?;
        evm_address(account)?;
        let salt_raw = exact(salt, u64::MAX, true)?;
        self.verify_network(Network::BaseSepolia).await?;
        let block = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!(["finalized", false]),
            )
            .await?;
        let number = block["number"]
            .as_str()
            .ok_or("finalized account block missing")?;
        let owner_code = self
            .read(Network::BaseSepolia, "eth_getCode", json!([owner, number]))
            .await?;
        let account_code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([account, number]),
            )
            .await?;
        let implementation_code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([LIGHT_IMPLEMENTATION, number]),
            )
            .await?;
        let factory_code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([LIGHT_FACTORY, number]),
            )
            .await?;
        let entry_code = self
            .read(
                Network::BaseSepolia,
                "eth_getCode",
                json!([ENTRY_POINT, number]),
            )
            .await?;
        let implementation = self
            .read(
                Network::BaseSepolia,
                "eth_getStorageAt",
                json!([account, IMPLEMENTATION_SLOT, number]),
            )
            .await?;
        let actual_owner = self.light_call(account, "owner()", vec![], number).await?;
        let entry_point = self
            .light_call(account, "entryPoint()", vec![], number)
            .await?;
        let predicted = self
            .light_call(
                LIGHT_FACTORY,
                "getAddress(address,uint256)",
                [address(owner)?, uint(salt_raw)].concat(),
                number,
            )
            .await?;
        let factory_implementation = self
            .light_call(LIGHT_FACTORY, "ACCOUNT_IMPLEMENTATION()", vec![], number)
            .await?;
        let nonce = self
            .light_call(
                ENTRY_POINT,
                "getNonce(address,uint192)",
                [address(account)?, uint(0)].concat(),
                number,
            )
            .await?;
        let usdc = self
            .light_call(
                crate::balances::BASE_USDC,
                "balanceOf(address)",
                address(account)?,
                number,
            )
            .await?;
        let decimals = self
            .light_call(crate::balances::BASE_USDC, "decimals()", vec![], number)
            .await?;
        let native = self
            .read(
                Network::BaseSepolia,
                "eth_getBalance",
                json!([account, number]),
            )
            .await?;
        let after = self
            .read(
                Network::BaseSepolia,
                "eth_getBlockByNumber",
                json!([number, false]),
            )
            .await?;
        let proof = snapshot(
            approval,
            owner,
            account,
            salt,
            Observation {
                block,
                after,
                owner_code,
                account_code,
                implementation_code,
                factory_code,
                entry_code,
                implementation,
                owner: actual_owner,
                entry_point,
                predicted,
                factory_implementation,
                nonce,
                usdc,
                native,
                decimals,
            },
            observed_at,
        )?;
        proof.validate(approval, owner, account, clock()?)?;
        Ok(proof)
    }
}

#[cfg(test)]
pub(super) mod tests;
