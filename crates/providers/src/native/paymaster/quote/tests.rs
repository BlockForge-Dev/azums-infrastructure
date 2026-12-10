use super::*;
fn need<T>(v: Result<T>) -> T {
    v.unwrap_or_else(|e| panic!("isolated coverage vector: {e}"))
}
fn policy() -> GasManagerPolicy {
    GasManagerPolicy(Settings {
        purpose: "azums_base_testnet_paymaster_policy".into(),
        environment: "staging".into(),
        approval_id: Uuid::new_v4(),
        policy_id: Uuid::new_v4(),
        issued_at_epoch: 1000,
        expires_at_epoch: 2000,
        paymaster: format!("0x{}", "44".repeat(20)),
        maximum_prefund_wei: "1000000000000".into(),
    })
}
fn coverage() -> Value {
    json!({"paymaster":format!("0x{}","44".repeat(20)),"paymasterData":"0xaabbcc","callGasLimit":"0x186a0","verificationGasLimit":"0x13880","preVerificationGas":"0xc350","maxFeePerGas":"0x1e8480","maxPriorityFeePerGas":"0xf4240","paymasterVerificationGasLimit":"0xea60","paymasterPostOpGasLimit":"0x7530"})
}
fn request(
    code: &ApprovedAccountCode,
    p: &GasManagerPolicy,
    o: &OwnedLightAccount,
) -> SponsorshipRequest {
    need(SponsorshipRequest::prepare(
        code,
        p,
        o,
        &format!("0x{}", "33".repeat(20)),
        "1000001",
        "800000000000",
        1100,
    ))
}
#[test]
fn provider_quote_preserves_original_account_nonce_and_usdc_intent_and_hides_private_policy() {
    let (c, o) = account::tests::fixture();
    let p = policy();
    let r = request(&c, &p, &o);
    need(r.current_owner(&c, &p, &o, 1101));
    assert!(r.current_owner(&c, &p, &o, 1161).is_err());
    let request = r.document();
    assert!(!request.to_string().contains(&p.0.policy_id.to_string()));
    let wire = need(r.rpc_request(&p, 1101));
    assert_eq!(wire["userOperation"]["nonce"], "0xffffffffffffffff");
    assert!(wire["userOperation"].get("factory").is_none());
    assert_eq!(
        need(unhex(wire["dummySignature"].as_str().unwrap_or_default())).len(),
        66
    );
    let q = need(bind(&r, &p, coverage(), 1101));
    need(q.validate(&c, &p, &o, 1102));
    assert_eq!(q.original_operation().nonce, u64::MAX.to_string());
    assert_eq!(q.original_operation().account, o.account());
    assert_eq!(q.original_operation().amount_raw, "1000001");
    let d = need(q.document());
    assert_eq!(d["maximum_prefund_wei"], "640000000000");
    assert_eq!(d["provider_coverage_quote_checked"], true);
    assert_eq!(d["provider_sponsorship_verified"], false);
    assert_eq!(d["financial_admission_authorized"], false);
    assert!(!d.to_string().contains(&p.0.policy_id.to_string()));
    assert!(q.validate(&c, &p, &o, 1160).is_err());
    assert!(bind(&r, &p, coverage(), 1099).is_err());
}
#[test]
fn vendor_cannot_replace_target_nonce_owner_or_raise_an_admitted_budget() {
    let (c, o) = account::tests::fixture();
    let p = policy();
    let r = request(&c, &p, &o);
    for field in [
        "sender",
        "nonce",
        "callData",
        "factory",
        "initCode",
        "signature",
    ] {
        let mut v = coverage();
        v[field] = json!("0x00");
        assert!(bind(&r, &p, v, 1101).is_err(), "unexpected {field}");
    }
    for (field, value) in [
        ("paymaster", format!("0x{}", "55".repeat(20))),
        ("maxFeePerGas", "0x2710000".into()),
        ("maxFeePerGas", "0x01".into()),
        ("callGasLimit", "0x0".into()),
        ("paymasterData", "0xAA".into()),
        ("paymasterPostOpGasLimit", "-1".into()),
    ] {
        let mut v = coverage();
        v[field] = json!(value);
        assert!(bind(&r, &p, v, 1101).is_err(), "invalid {field}");
    }
    let mut legacy = coverage();
    legacy
        .as_object_mut()
        .unwrap_or_else(|| panic!("fixture"))
        .remove("paymaster");
    legacy["paymasterAndData"] = json!("0x00");
    assert!(bind(&r, &p, legacy, 1101).is_err());
    assert!(SponsorshipRequest::prepare(&c, &p, &o, o.account(), "1", "1", 1100).is_err());
}
#[test]
fn replacing_same_named_approval_content_cannot_reuse_an_original_request_or_quote() {
    let (c, o) = account::tests::fixture();
    let mut p = policy();
    let r = request(&c, &p, &o);
    let q = need(bind(&r, &p, coverage(), 1101));
    p.0.policy_id = Uuid::new_v4();
    assert!(r.rpc_request(&p, 1101).is_err());
    assert!(bind(&r, &p, coverage(), 1101).is_err());
    assert!(q.validate(&c, &p, &o, 1101).is_err());
    let p = policy();
    let r = request(&c, &p, &o);
    let q = need(bind(&r, &p, coverage(), 1101));
    let changed_code = account::tests::changed_review(&c);
    assert!(q.validate(&changed_code, &p, &o, 1101).is_err());
    assert!(r.current_owner(&changed_code, &p, &o, 1101).is_err());
}

#[test]
fn original_submission_requires_unchanged_customer_quote_fresh_owner_and_current_approval() {
    let (code, owned, signed) = account::tests::signed_fixture();
    let p = policy();
    let r = need(SponsorshipRequest::prepare(
        &code,
        &p,
        &owned,
        &signed.operation.recipient,
        &signed.operation.amount_raw,
        "800000000000",
        1100,
    ));
    let quote = need(bind(&r, &p, coverage(), 1101));
    let binding = need(quote.original_binding());
    need(p.original_submission(&signed, &code, &owned, &binding, 1102));
    assert_eq!(binding["user_operation_hash"], signed.hash());
    for field in [
        "owner",
        "account",
        "recipient",
        "amount_raw",
        "nonce",
        "user_operation_hash",
        "policy_approval_sha256",
        "code_approval_sha256",
    ] {
        let mut changed = binding.clone();
        changed[field] = json!("changed");
        assert!(
            p.original_submission(&signed, &code, &owned, &changed, 1102)
                .is_err(),
            "changed {field}"
        );
    }
    assert!(
        p.original_submission(&signed, &code, &owned, &binding, 1160)
            .is_err()
    );
    assert!(
        p.original_submission(&signed, &code, &owned, &binding, 1099)
            .is_err()
    );
    let changed = account::tests::changed_review(&code);
    assert!(
        p.original_submission(&signed, &changed, &owned, &binding, 1102)
            .is_err()
    );
    let mut smaller = binding.clone();
    smaller["maximum_prefund_wei"] = json!("639999999999");
    assert!(
        p.original_submission(&signed, &code, &owned, &smaller, 1102)
            .is_err()
    );
    let public = need(p.approved_terms(1102)).to_string();
    assert!(!public.contains(&p.0.policy_id.to_string()));
    assert!(!public.contains("dummySignature"));
    assert!(p.approved_terms(2000).is_err());
}

// Isolated provider protocol fixture, unavailable in non-test builds.
pub(in crate::native::paymaster) fn prepared_fixture() -> (
    ApprovedAccountCode,
    GasManagerPolicy,
    OwnedLightAccount,
    SponsoredOperationQuote,
) {
    let (code, owned, signed) = account::tests::signed_fixture();
    let p = policy();
    let r = need(SponsorshipRequest::prepare(
        &code,
        &p,
        &owned,
        &signed.operation.recipient,
        &signed.operation.amount_raw,
        "800000000000",
        1100,
    ));
    let q = need(bind(&r, &p, coverage(), 1101));
    (code, p, owned, q)
}
