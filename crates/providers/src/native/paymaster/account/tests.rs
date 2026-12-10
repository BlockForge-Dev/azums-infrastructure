use super::*;
fn need<T>(v: Result<T>) -> T {
    v.unwrap_or_else(|e| panic!("isolated account observation vector: {e}"))
}
fn owner() -> String {
    format!("0x{}", "11".repeat(20))
}
fn account() -> String {
    format!("0x{}", "22".repeat(20))
}
fn word(v: &str) -> Value {
    json!(format!("0x{}", hex(&need(address(v)))))
}
fn approval() -> ApprovedAccountCode {
    ApprovedAccountCode(CodeApproval {
        purpose: "azums_base_light_v2_code_review".into(),
        environment: "staging".into(),
        approval_id: uuid::Uuid::new_v4(),
        issued_at_epoch: 1000,
        expires_at_epoch: 2000,
        light_account_release: LIGHT_RELEASE.into(),
        factory_code_sha256: crate::digest(&[0x60, 1]),
        implementation_code_sha256: crate::digest(&[0x60, 2]),
        proxy_code_sha256: crate::digest(&[0x60, 3]),
        entry_point_code_sha256: crate::digest(&[0x60, 4]),
    })
}
fn observation() -> Observation {
    let block = json!({"number":"0x64","hash":format!("0x{}","55".repeat(32))});
    Observation {
        block: block.clone(),
        after: block,
        owner_code: json!("0x"),
        account_code: json!("0x6003"),
        implementation_code: json!("0x6002"),
        factory_code: json!("0x6001"),
        entry_code: json!("0x6004"),
        implementation: word(LIGHT_IMPLEMENTATION),
        owner: word(&owner()),
        entry_point: word(ENTRY_POINT),
        predicted: word(&account()),
        factory_implementation: word(LIGHT_IMPLEMENTATION),
        nonce: json!(format!("0x{}", hex(&uint(u64::MAX)))),
        usdc: json!("0x20000000000001"),
        native: json!("0x0"),
        decimals: json!(format!("0x{}", hex(&uint(6)))),
    }
}
#[test]
fn reviewed_finalized_owner_proof_keeps_exact_subaccount_balances_without_financial_authority() {
    let a = approval();
    let proof = need(snapshot(&a, &owner(), &account(), "0", observation(), 1100));
    need(proof.validate(&a, &owner(), &account(), 1160));
    assert!(proof.validate(&a, &owner(), &account(), 1161).is_err());
    assert!(proof.validate(&a, &owner(), &account(), 1099).is_err());
    assert_eq!(proof.owner(), owner());
    assert_eq!(proof.account(), account());
    assert_eq!(proof.nonce(), u64::MAX.to_string());
    let d = proof.document();
    assert_eq!(d["usdc_raw"], "9007199254740993");
    assert_eq!(d["native_wei_raw"], "0");
    assert_eq!(d["financial_admission_authorized"], false);
    assert_eq!(d["signing_authorization_granted"], false);
    assert_eq!(d["provider_sponsorship_verified"], false);
    assert_eq!(
        d["basis"],
        "single_provider_finalized_account_code_and_owner"
    );
    assert!(
        proof
            .validate(&approval(), &owner(), &account(), 1100)
            .is_err(),
        "different operator review cannot reuse the snapshot"
    );
}
#[test]
fn code_owner_implementation_factory_entrypoint_and_default_nonce_are_all_bound() {
    for kind in 0..12 {
        let mut o = observation();
        match kind {
            0 => o.owner_code = json!("0x6000"),
            1 => o.account_code = json!("0x6000"),
            2 => o.implementation_code = json!("0x6000"),
            3 => o.factory_code = json!("0x6000"),
            4 => o.entry_code = json!("0x6000"),
            5 => o.owner = word(&account()),
            6 => o.implementation = word(&owner()),
            7 => o.factory_implementation = word(&owner()),
            8 => o.entry_point = word(&owner()),
            9 => o.predicted = word(&owner()),
            10 => o.nonce = json!(format!("0x01{}", "00".repeat(31))),
            _ => o.decimals = json!(format!("0x{}", hex(&uint(18)))),
        }
        assert!(
            snapshot(&approval(), &owner(), &account(), "0", o, 1100).is_err(),
            "changed bound fact {kind}"
        );
    }
    let mut o = observation();
    o.after["hash"] = json!(format!("0x{}", "66".repeat(32)));
    assert!(snapshot(&approval(), &owner(), &account(), "0", o, 1100).is_err());
    for salt in ["01", "-1", "0x0", "18446744073709551616"] {
        assert!(snapshot(&approval(), &owner(), &account(), salt, observation(), 1100).is_err());
    }
}
#[test]
fn unreviewed_expired_production_and_malformed_code_pins_cannot_become_ownership_proofs() {
    for kind in 0..8 {
        let mut a = approval();
        match kind {
            0 => a.0.environment = "production".into(),
            1 => a.0.purpose = "other".into(),
            2 => a.0.light_account_release = "main".into(),
            3 => a.0.expires_at_epoch = 1100,
            4 => a.0.issued_at_epoch = 1101,
            5 => a.0.expires_at_epoch = 100000,
            6 => a.0.proxy_code_sha256 = "00".repeat(32),
            _ => a.0.approval_id = uuid::Uuid::nil(),
        }
        assert!(snapshot(&a, &owner(), &account(), "0", observation(), 1100).is_err());
    }
    let mut a = approval();
    a.0.entry_point_code_sha256 = "AA".repeat(32);
    assert!(a.validate(1100).is_err());
    assert!(code(&json!("0x"), &approval().0.proxy_code_sha256).is_err());
    assert!(code(&json!("0xgg"), &approval().0.proxy_code_sha256).is_err());
    // Legal EVM deployments can exceed the ordinary transaction hex bound.
    let larger = vec![0x60; 24576];
    let pin = crate::digest(&larger);
    need(code(&json!(format!("0x{}", hex(&larger))), &pin));
    assert!(code(&json!(format!("0x{}", "00".repeat(65537))), &pin).is_err());
}

pub(in crate::native::paymaster) fn fixture() -> (ApprovedAccountCode, OwnedLightAccount) {
    let a = approval();
    let owned = need(snapshot(&a, &owner(), &account(), "0", observation(), 1100));
    (a, owned)
}

pub(in crate::native::paymaster) fn changed_review(
    original: &ApprovedAccountCode,
) -> ApprovedAccountCode {
    let mut changed = approval();
    changed.0.approval_id = original.id();
    changed.0.expires_at_epoch = 1900;
    changed
}

pub(in crate::native::paymaster) fn signed_fixture() -> (
    ApprovedAccountCode,
    OwnedLightAccount,
    VerifiedUserOperation,
) {
    signed_fixture_for(super::super::tests::operation())
}
pub(in crate::native::paymaster) fn signed_fixture_for(
    op: SponsoredUsdcOperation,
) -> (
    ApprovedAccountCode,
    OwnedLightAccount,
    VerifiedUserOperation,
) {
    let a = approval();
    let mut observation = observation();
    observation.owner = word(&op.owner);
    observation.nonce = json!(format!(
        "0x{}",
        hex(&uint(need(exact(&op.nonce, u64::MAX, true))))
    ));
    let owned = need(snapshot(&a, &op.owner, &op.account, "0", observation, 1100));
    let (r, s, v) = super::super::tests::sign(&op);
    let signed = need(op.verify_signature(&r, &s, v));
    (a, owned, signed)
}
