use super::*;
pub(super) fn allocation() -> GasAllocation {
    GasAllocation {
        purpose: "azums_base_testnet_paymaster_allocation".into(),
        environment: "staging".into(),
        approval_id: Uuid::new_v4(),
        provider_approval_id: Uuid::new_v4(),
        provider_approval_sha256: "11".repeat(32),
        paymaster: format!("0x{}", "44".repeat(20)),
        paymaster_profile: "alchemy_v07_company_native_only".into(),
        paymaster_code_sha256: "77".repeat(32),
        issued_at_epoch: 1000,
        expires_at_epoch: 2000,
        global_daily_limit_wei: "1000000000000000000".into(),
        global_daily_quote_requests: 100,
        allocations: vec![TenantGasAllocation {
            organization_id: Uuid::new_v4(),
            daily_limit_wei: "9007199254740993".into(),
            per_operation_limit_wei: "1000000000000".into(),
            daily_quote_requests: 10,
        }],
    }
}
#[test]
fn exact_finite_operator_allocation_requires_explicit_tenant_and_has_no_unlimited_default() {
    let a = allocation();
    assert!(a.validate(1500).is_ok());
    assert_eq!(
        a.tenant(a.allocations[0].organization_id, 1500)
            .map(|v| v.daily_limit_wei.as_str()),
        Ok("9007199254740993")
    );
    assert!(a.tenant(Uuid::new_v4(), 1500).is_err());
    assert!(a.validate(999).is_err());
    assert!(a.validate(2000).is_err());
    assert_eq!(a.digest(), a.clone().digest());
    let mut changed = a.clone();
    changed.allocations[0].daily_limit_wei = "9007199254740994".into();
    assert_ne!(a.digest(), changed.digest());
    for mutate in 0..8 {
        let mut v = a.clone();
        match mutate {
            0 => v.allocations.push(v.allocations[0].clone()),
            1 => v.allocations.clear(),
            2 => v.allocations[0].organization_id = Uuid::nil(),
            3 => v.allocations[0].daily_limit_wei = "01".into(),
            4 => v.allocations[0].per_operation_limit_wei = "9007199254740994".into(),
            5 => v.expires_at_epoch = 87401,
            6 => v.allocations[0].daily_quote_requests = 101,
            _ => v.global_daily_quote_requests = 0,
        }
        assert!(
            v.validate(1500).is_err(),
            "unbounded allocation case {mutate}"
        );
    }
}

#[test]
fn company_profile_rejects_extended_customer_token_charge_payloads() {
    let a = allocation();
    let mut op = super::super::tests::operation();
    op.paymaster_data_hex = format!("{}{}1b", "00".repeat(32), "11".repeat(64));
    assert!(a.validate_company_operation(&op, 1500).is_ok());
    op.paymaster_data_hex.push_str("00");
    assert!(a.validate_company_operation(&op, 1500).is_err());
    op.paymaster_data_hex = "aabbcc".into();
    assert!(a.validate_company_operation(&op, 1500).is_err());
}
