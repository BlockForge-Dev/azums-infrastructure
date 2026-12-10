//! Provider fee coverage is separate from customer asset authorization.
//! The caller must durably admit a bounded provider request before sending it.
use super::*;
use crate::alchemy::Alchemy;
use std::{io::Read, path::Path};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    purpose: String,
    environment: String,
    approval_id: Uuid,
    policy_id: Uuid,
    issued_at_epoch: u64,
    expires_at_epoch: u64,
    paymaster: String,
    maximum_prefund_wei: String,
}
/// Private provider policy identifier and finite terms. No Serialize or Debug.
pub struct GasManagerPolicy(Settings);
impl GasManagerPolicy {
    fn fingerprint(&self) -> Result<String> {
        Ok(crate::digest(
            &serde_json::to_vec(&self.0).map_err(|_| "policy approval encoding failed")?,
        ))
    }
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        crate::test_environment(environment)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|_| "private Gas Manager policy unavailable")?
            .take(4097)
            .read_to_end(&mut bytes)
            .map_err(|_| "private Gas Manager policy unreadable")?;
        if bytes.len() > 4096 {
            return Err("private Gas Manager settings exceed bound");
        }
        let policy = Self(
            serde_json::from_slice(&bytes).map_err(|_| "invalid private Gas Manager settings")?,
        );
        policy.validate(account::clock()?)?;
        Ok(policy)
    }
    fn validate(&self, now: u64) -> Result<u64> {
        let p = &self.0;
        if p.purpose != "azums_base_testnet_paymaster_policy"
            || p.environment != "staging"
            || p.approval_id.is_nil()
            || p.policy_id.is_nil()
            || p.issued_at_epoch > now
            || p.expires_at_epoch <= now
            || p.expires_at_epoch.saturating_sub(p.issued_at_epoch) > 86400
        {
            return Err("finite current staging Gas Manager approval required");
        }
        evm_address(&p.paymaster)?;
        exact(&p.maximum_prefund_wei, 200_000_000_000_000_000, false)
    }
    pub fn approval_id(&self) -> Uuid {
        self.0.approval_id
    }
}
/// A finite original request. This is not evidence of PostgreSQL budget
/// admission; the financial engine must persist its request fence separately.
pub struct SponsorshipRequest {
    owner: String,
    account: String,
    nonce: String,
    recipient: String,
    amount_raw: String,
    code_approval: Uuid,
    policy_approval: Uuid,
    code_sha256: String,
    policy_sha256: String,
    created_at: u64,
    expires_at: u64,
    maximum_prefund: u64,
}
impl SponsorshipRequest {
    pub fn prepare(
        code: &ApprovedAccountCode,
        policy: &GasManagerPolicy,
        owned: &OwnedLightAccount,
        recipient: &str,
        amount_raw: &str,
        maximum_prefund_wei: &str,
        now: u64,
    ) -> Result<Self> {
        owned.validate(code, owned.owner(), owned.account(), now)?;
        let approved = policy.validate(now)?;
        let maximum = exact(maximum_prefund_wei, approved, false)?;
        exact(amount_raw, 100_000_000, false)?;
        evm_address(recipient)?;
        let request = Self {
            owner: owned.owner().into(),
            account: owned.account().into(),
            nonce: owned.nonce().into(),
            recipient: recipient.into(),
            amount_raw: amount_raw.into(),
            code_approval: code.id(),
            policy_approval: policy.approval_id(),
            code_sha256: code.fingerprint()?,
            policy_sha256: policy.fingerprint()?,
            created_at: now,
            expires_at: now
                .checked_add(60)
                .ok_or("quote expiry overflow")?
                .min(code.expires_at())
                .min(policy.0.expires_at_epoch),
            maximum_prefund: maximum,
        };
        request
            .operation(
                &policy.0.paymaster,
                "",
                UserOperationFees {
                    call_gas_limit: "1".into(),
                    verification_gas_limit: "1".into(),
                    pre_verification_gas: "1".into(),
                    max_fee_per_gas: "1".into(),
                    max_priority_fee_per_gas: "0".into(),
                    paymaster_verification_gas_limit: "1".into(),
                    paymaster_post_op_gas_limit: "0".into(),
                },
            )
            .calldata()?;
        Ok(request)
    }
    fn operation(
        &self,
        paymaster: &str,
        data: &str,
        fees: UserOperationFees,
    ) -> SponsoredUsdcOperation {
        SponsoredUsdcOperation {
            owner: self.owner.clone(),
            account: self.account.clone(),
            recipient: self.recipient.clone(),
            amount_raw: self.amount_raw.clone(),
            nonce: self.nonce.clone(),
            paymaster: paymaster.into(),
            paymaster_data_hex: data.into(),
            fees,
        }
    }
    fn validate(&self, policy: &GasManagerPolicy, now: u64) -> Result<()> {
        policy.validate(now)?;
        if self.policy_approval != policy.approval_id()
            || self.policy_sha256 != policy.fingerprint()?
            || now < self.created_at
            || now >= self.expires_at
        {
            return Err("original sponsorship request expired or policy changed");
        }
        Ok(())
    }
    fn current_owner(
        &self,
        code: &ApprovedAccountCode,
        policy: &GasManagerPolicy,
        owned: &OwnedLightAccount,
        now: u64,
    ) -> Result<()> {
        self.validate(policy, now)?;
        owned.validate(code, &self.owner, &self.account, now)?;
        if self.code_sha256 != code.fingerprint()? || self.nonce != owned.nonce() {
            return Err("original sponsorship owner code or nonce changed");
        }
        Ok(())
    }
    fn rpc_request(&self, policy: &GasManagerPolicy, now: u64) -> Result<Value> {
        self.validate(policy, now)?;
        let op = self.operation(
            &policy.0.paymaster,
            "",
            UserOperationFees {
                call_gas_limit: "1".into(),
                verification_gas_limit: "1".into(),
                pre_verification_gas: "1".into(),
                max_fee_per_gas: "1".into(),
                max_priority_fee_per_gas: "0".into(),
                paymaster_verification_gas_limit: "1".into(),
                paymaster_post_op_gas_limit: "0".into(),
            },
        );
        // A non-authorizing estimation stub, never stored as a customer signature.
        let mut stub = vec![0];
        stub.extend(uint(1));
        stub.extend(uint(1));
        stub.push(27);
        Ok(
            json!({"policyId":policy.0.policy_id,"entryPoint":ENTRY_POINT,"dummySignature":format!("0x{}",hex(&stub)),"userOperation":{"sender":self.account,"nonce":format!("0x{:x}",exact(&self.nonce,u64::MAX,true)?),"callData":format!("0x{}",hex(&op.calldata()?))}}),
        )
    }
    /// Safe public facts for binding the original database fence. The provider
    /// policy ID and estimation stub deliberately stay out of this document.
    pub fn document(&self) -> Value {
        json!({"network":"base_sepolia","owner":self.owner,"account":self.account,"nonce":self.nonce,"recipient":self.recipient,"amount_raw":self.amount_raw,"asset":"USDC","decimals":6,"code_approval_id":self.code_approval,"policy_approval_id":self.policy_approval,"code_approval_sha256":self.code_sha256,"policy_approval_sha256":self.policy_sha256,"created_at_epoch":self.created_at,"maximum_prefund_wei":self.maximum_prefund.to_string(),"expires_at_epoch":self.expires_at,"provider_request_admitted":false,"financial_admission_authorized":false})
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Coverage {
    paymaster: String,
    paymaster_data: String,
    call_gas_limit: String,
    verification_gas_limit: String,
    pre_verification_gas: String,
    max_fee_per_gas: String,
    max_priority_fee_per_gas: String,
    paymaster_verification_gas_limit: String,
    paymaster_post_op_gas_limit: String,
}
pub struct SponsoredOperationQuote {
    operation: SponsoredUsdcOperation,
    request_sha256: String,
    coverage_sha256: String,
    expires_at: u64,
    code_approval: Uuid,
    policy_approval: Uuid,
    code_sha256: String,
    policy_sha256: String,
    created_at: u64,
}
impl SponsoredOperationQuote {
    pub fn validate(
        &self,
        code: &ApprovedAccountCode,
        policy: &GasManagerPolicy,
        owned: &OwnedLightAccount,
        now: u64,
    ) -> Result<()> {
        owned.validate(code, &self.operation.owner, &self.operation.account, now)?;
        policy.validate(now)?;
        if now < self.created_at
            || now >= self.expires_at
            || code.id() != self.code_approval
            || self.code_sha256 != code.fingerprint()?
            || self.policy_sha256 != policy.fingerprint()?
            || policy.approval_id() != self.policy_approval
            || owned.nonce() != self.operation.nonce
            || !policy
                .0
                .paymaster
                .eq_ignore_ascii_case(&self.operation.paymaster)
        {
            return Err("original sponsored quote expired or its authority changed");
        }
        self.operation.validate()
    }
    pub fn original_operation(&self) -> &SponsoredUsdcOperation {
        &self.operation
    }
    pub fn document(&self) -> Result<Value> {
        let mut d = self.operation.document()?;
        d["provider_coverage_quote_checked"] = json!(true);
        d["request_sha256"] = json!(self.request_sha256);
        d["coverage_sha256"] = json!(self.coverage_sha256);
        d["expires_at_epoch"] = json!(self.expires_at);
        Ok(d)
    }
}
fn bind(
    request: &SponsorshipRequest,
    policy: &GasManagerPolicy,
    value: Value,
    now: u64,
) -> Result<SponsoredOperationQuote> {
    request.validate(policy, now)?;
    let coverage_sha256 =
        crate::digest(&serde_json::to_vec(&value).map_err(|_| "coverage encoding failed")?);
    let c: Coverage =
        serde_json::from_value(value).map_err(|_| "exact v0.7 Gas Manager response required")?;
    if !c.paymaster.eq_ignore_ascii_case(&policy.0.paymaster) {
        return Err("provider paymaster differs from reviewed policy");
    }
    let quantity = |v: &str| usdc::quantity(&json!(v)).map(|n| n.to_string());
    let fees = UserOperationFees {
        call_gas_limit: quantity(&c.call_gas_limit)?,
        verification_gas_limit: quantity(&c.verification_gas_limit)?,
        pre_verification_gas: quantity(&c.pre_verification_gas)?,
        max_fee_per_gas: quantity(&c.max_fee_per_gas)?,
        max_priority_fee_per_gas: quantity(&c.max_priority_fee_per_gas)?,
        paymaster_verification_gas_limit: quantity(&c.paymaster_verification_gas_limit)?,
        paymaster_post_op_gas_limit: quantity(&c.paymaster_post_op_gas_limit)?,
    };
    let data = c
        .paymaster_data
        .strip_prefix("0x")
        .ok_or("provider paymaster data prefix missing")?;
    let operation = request.operation(&c.paymaster, data, fees);
    operation.validate()?;
    if exact(
        &operation.fees.prefund_wei()?,
        request.maximum_prefund,
        false,
    )
    .is_err()
    {
        return Err("provider quote exceeds the admitted maximum prefund");
    }
    Ok(SponsoredOperationQuote {
        operation,
        request_sha256: crate::digest(
            &serde_json::to_vec(&request.document())
                .map_err(|_| "original request encoding failed")?,
        ),
        coverage_sha256,
        expires_at: request.expires_at,
        code_approval: request.code_approval,
        policy_approval: request.policy_approval,
        code_sha256: request.code_sha256.clone(),
        policy_sha256: request.policy_sha256.clone(),
        created_at: request.created_at,
    })
}
impl Alchemy {
    /// Exactly one provider request, without transport retries. Persist its
    /// quota/budget fence first; an uncertain result is not a retry permission.
    pub async fn request_base_sponsorship(
        &self,
        request: &SponsorshipRequest,
        policy: &GasManagerPolicy,
        code: &ApprovedAccountCode,
        owned: &OwnedLightAccount,
    ) -> Result<SponsoredOperationQuote> {
        request.current_owner(code, policy, owned, account::clock()?)?;
        let body = request.rpc_request(policy, account::clock()?)?;
        self.verify_network(Network::BaseSepolia).await?;
        request.current_owner(code, policy, owned, account::clock()?)?;
        let result = self
            .rpc(
                Network::BaseSepolia,
                "alchemy_requestGasAndPaymasterAndData",
                json!([body]),
            )
            .await?;
        bind(request, policy, result, account::clock()?)
    }
}

impl GasManagerPolicy {
    /// Public binding terms only. The provider policy identifier remains private.
    pub fn approved_terms(&self, now: u64) -> Result<Value> {
        self.validate(now)?;
        Ok(
            json!({"approval_id":self.approval_id(),"approval_sha256":self.fingerprint()?,
            "paymaster":self.0.paymaster,"issued_at_epoch":self.0.issued_at_epoch,
            "expires_at_epoch":self.0.expires_at_epoch,
            "maximum_prefund_wei":self.0.maximum_prefund_wei,"environment":"staging"}),
        )
    }
    fn original_submission(
        &self,
        signed: &VerifiedUserOperation,
        code: &ApprovedAccountCode,
        owned: &OwnedLightAccount,
        binding: &Value,
        now: u64,
    ) -> Result<()> {
        let operation = &signed.operation;
        owned.validate(code, &operation.owner, &operation.account, now)?;
        self.validate(now)?;
        let created = binding["created_at_epoch"]
            .as_u64()
            .ok_or("original quote creation missing")?;
        let expires = binding["expires_at_epoch"]
            .as_u64()
            .ok_or("original quote expiry missing")?;
        if created > now
            || now >= expires
            || expires <= created
            || expires - created > 60
            || binding["policy_approval_id"] != self.approval_id().to_string()
            || binding["policy_approval_sha256"] != self.fingerprint()?
            || binding["code_approval_id"] != code.id().to_string()
            || binding["code_approval_sha256"] != code.fingerprint()?
            || binding["owner"] != operation.owner
            || binding["account"] != operation.account
            || binding["nonce"] != operation.nonce
            || owned.nonce() != operation.nonce
            || binding["recipient"] != operation.recipient
            || binding["amount_raw"] != operation.amount_raw
            || binding["user_operation_hash"] != signed.hash()
            || !operation.paymaster.eq_ignore_ascii_case(&self.0.paymaster)
        {
            return Err("original sponsored submission expired or its authority changed");
        }
        let maximum = binding["maximum_prefund_wei"]
            .as_str()
            .ok_or("original prefund missing")?;
        let bound = exact(maximum, self.validate(now)?, false)?;
        exact(&operation.fees.prefund_wei()?, bound, false)?;
        operation.validate()
    }
}
impl SponsoredOperationQuote {
    /// Immutable admission binding, not an authorization or executable RPC body.
    pub fn original_binding(&self) -> Result<Value> {
        Ok(
            json!({"owner":self.operation.owner,"account":self.operation.account,
            "recipient":self.operation.recipient,"amount_raw":self.operation.amount_raw,
            "nonce":self.operation.nonce,"code_approval_id":self.code_approval,
            "policy_approval_id":self.policy_approval,"code_approval_sha256":self.code_sha256,
            "policy_approval_sha256":self.policy_sha256,"created_at_epoch":self.created_at,
            "expires_at_epoch":self.expires_at,
            "maximum_prefund_wei":self.operation.fees.prefund_wei()?,"user_operation_hash":format!("0x{}",hex(&self.operation.hash()?))}),
        )
    }
}
impl Alchemy {
    /// One exact original submission. The existing financial journal must
    /// persist its irreversible dispatch fence before this method is invoked.
    pub async fn submit_base_sponsored_original(
        &self,
        signed: &VerifiedUserOperation,
        code: &ApprovedAccountCode,
        owned: &OwnedLightAccount,
        policy: &GasManagerPolicy,
        binding: &Value,
    ) -> Result<Value> {
        policy.original_submission(signed, code, owned, binding, account::clock()?)?;
        self.verify_network(Network::BaseSepolia).await?;
        policy.original_submission(signed, code, owned, binding, account::clock()?)?;
        let response = self
            .rpc(
                Network::BaseSepolia,
                "eth_sendUserOperation",
                json!([signed.rpc_document()?, ENTRY_POINT]),
            )
            .await?;
        let expected = signed.hash();
        if response
            .as_str()
            .is_none_or(|v| azums_base::hex(v, 32).ok().as_deref() != Some(expected.as_str()))
        {
            return Err("original UserOperation submission result is uncertain; do not repeat");
        }
        Ok(
            json!({"network":"base_sepolia","user_operation_hash":signed.hash(),
            "dispatch_result":"provider_acknowledged","transaction_settlement_verified":false,
            "financial_execution_repeated":false}),
        )
    }
}

#[cfg(test)]
pub(super) mod tests;
