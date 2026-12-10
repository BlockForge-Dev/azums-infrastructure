use super::*;
fn need<T>(v: Result<T>) -> T {
    v.unwrap_or_else(|e| panic!("isolated original-operation recovery: {e}"))
}
fn context(original: &RetainedUserOperation) -> OperationArchiveContext {
    OperationArchiveContext {
        environment: "staging".into(),
        organization_id: Uuid::new_v4(),
        transfer_id: Uuid::new_v4(),
        user_operation_hash: original.hash(),
    }
}
pub(in crate::native::paymaster) fn fixture() -> RetainedUserOperation {
    let (code, owned, signed) = account::tests::signed_fixture();
    need(RetainedUserOperation::capture(&code, &owned, &signed, 1100))
}
#[test]
fn original_signature_review_and_nonce_are_retained_without_renewing_authority() {
    let (code, owned, signed) = account::tests::signed_fixture();
    let original = need(RetainedUserOperation::capture(&code, &owned, &signed, 1100));
    let binding = context(&original);
    let secret = [0x71; 32];
    let archive = need(original.archive(&secret, &binding));
    let another = need(original.archive(&secret, &binding));
    assert_ne!(
        archive.encrypted_hex, another.encrypted_hex,
        "fresh encryption nonces"
    );
    assert!(
        owned
            .validate(&code, owned.owner(), owned.account(), 2001)
            .is_err(),
        "expired review cannot admit new work"
    );
    let recovered = need(archive.open(&secret, &binding));
    assert_eq!(recovered.hash(), signed.hash());
    assert_eq!(need(recovered.document()), need(original.document()));
    let public = need(recovered.document());
    for flag in [
        "fresh_owner_state",
        "financial_authorization_granted",
        "signing_authorization_granted",
        "submission_authorized",
        "transaction_settlement_verified",
    ] {
        assert_eq!(public[flag], false);
    }
    let text = public.to_string();
    for private in ["signature_hex", "paymaster_data_hex", "aabbcc", "policy_id"] {
        assert!(!text.contains(private));
    }
    let mut op = signed.operation.clone();
    op.nonce = "9007199254740994".into();
    let (r, s, v) = super::super::tests::sign(&op);
    let different = need(op.verify_signature(&r, &s, v));
    assert!(RetainedUserOperation::capture(&code, &owned, &different, 1100).is_err());
    assert!(
        RetainedUserOperation::capture(&code, &owned, &signed, 1161).is_err(),
        "fresh owner proof required for initial capture"
    );
}
#[test]
fn copied_tampered_wrong_tenant_environment_and_wrong_key_archives_fail_closed() {
    let original = fixture();
    let binding = context(&original);
    let secret = [0x71; 32];
    let archive = need(original.archive(&secret, &binding));
    assert!(archive.open(&[0x72; 32], &binding).is_err());
    for n in 0..5 {
        let mut wrong = binding.clone();
        match n {
            0 => wrong.organization_id = Uuid::new_v4(),
            1 => wrong.transfer_id = Uuid::new_v4(),
            2 => wrong.environment = "production".into(),
            3 => wrong.user_operation_hash = format!("0x{}", "55".repeat(32)),
            _ => wrong.organization_id = Uuid::nil(),
        }
        assert!(archive.open(&secret, &wrong).is_err());
        assert!(
            original.archive(&secret, &wrong).is_err() || n < 2,
            "original does not supply its own tenant authorization"
        );
    }
    for n in 0..5 {
        let mut value = need(serde_json::to_value(&archive).map_err(|_| "test encoding"));
        match n {
            0 => value["version"] = json!(2),
            1 => value["encrypted_hex"] = json!("aa"),
            2 => {
                let mut bytes = need(unhex(&archive.encrypted_hex));
                bytes[20] ^= 1;
                value["encrypted_hex"] = json!(hex(&bytes));
            }
            3 => value["encrypted_hex"] = json!(archive.encrypted_hex.to_ascii_uppercase()),
            _ => value["encrypted_hex"] = json!("aa".repeat(MAX_BODY + 29)),
        }
        let altered: OperationArchive =
            need(serde_json::from_value(value).map_err(|_| "test encoding"));
        assert!(altered.open(&secret, &binding).is_err());
    }
    let mut value = need(serde_json::to_value(&archive).map_err(|_| "test encoding"));
    value["submission_authorized"] = json!(true);
    assert!(serde_json::from_value::<OperationArchive>(value).is_err());
}
#[test]
fn recovered_body_must_still_match_original_signature_and_historical_review() {
    let original = fixture();
    let encoded = need(serde_json::to_value(&original.body).map_err(|_| "test encoding"));
    for n in 0..5 {
        let mut body = encoded.clone();
        match n {
            0 => body["operation"]["amount_raw"] = json!("1000002"),
            1 => body["original_code_review_sha256"] = json!("aa".repeat(32)),
            2 => body["captured_at_epoch"] = json!(2001),
            3 => body["signature_hex"] = json!("00".repeat(66)),
            _ => body["owner_observation_position"] = json!(0),
        }
        let body: Body = need(serde_json::from_value(body).map_err(|_| "test encoding"));
        assert!(RetainedUserOperation::recover(body).is_err());
    }
}
