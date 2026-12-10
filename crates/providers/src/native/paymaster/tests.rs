use super::*;
use secp256k1::SecretKey;

#[test]
fn packed_v07_hash_and_light_signing_preimage_match_independent_openssl_reference() {
    let reference: Value =
        serde_json::from_str(include_str!("../../../fixtures/native-userop-v07.json"))
            .unwrap_or_else(|_| panic!("isolated reference encoding"));
    let op = operation();
    assert_eq!(hex(&need(op.calldata())), reference["call_data_hex"]);
    assert_eq!(
        hex(&need(op.paymaster_bytes())),
        reference["paymaster_and_data_hex"]
    );
    assert_eq!(hex(&need(op.hash())), reference["user_operation_hash"]);
    assert_eq!(
        hex(&need(op.customer_signing_preimage())),
        reference["customer_signing_preimage_hex"]
    );
    assert_eq!(
        hex(&keccak(&need(op.customer_signing_preimage()))),
        reference["customer_signing_digest"]
    );
    assert_eq!(
        need(op.fees.prefund_wei()),
        reference["maximum_prefund_wei"]
    );
    assert_eq!(LIGHT_RELEASE, reference["account_source_release"]);
}
fn need<T>(value: Result<T>) -> T {
    value.unwrap_or_else(|e| panic!("isolated UserOperation vector: {e}"))
}
fn key() -> SecretKey {
    SecretKey::from_byte_array([17; 32]).unwrap_or_else(|_| panic!("isolated key"))
}
pub(super) fn operation() -> SponsoredUsdcOperation {
    SponsoredUsdcOperation {
        owner: ethereum_public_address(&PublicKey::from_secret_key(
            &Secp256k1::signing_only(),
            &key(),
        )),
        account: format!("0x{}", "22".repeat(20)),
        recipient: format!("0x{}", "33".repeat(20)),
        amount_raw: "1000001".into(),
        nonce: "9007199254740993".into(),
        paymaster: format!("0x{}", "44".repeat(20)),
        paymaster_data_hex: "aabbcc".into(),
        fees: UserOperationFees {
            call_gas_limit: "100000".into(),
            verification_gas_limit: "80000".into(),
            pre_verification_gas: "50000".into(),
            max_fee_per_gas: "2000000".into(),
            max_priority_fee_per_gas: "1000000".into(),
            paymaster_verification_gas_limit: "60000".into(),
            paymaster_post_op_gas_limit: "30000".into(),
        },
    }
}
fn sign_digest(digest: [u8; 32]) -> (String, String, u8) {
    let signature =
        Secp256k1::signing_only().sign_ecdsa_recoverable(Message::from_digest(digest), &key());
    let (parity, bytes) = signature.serialize_compact();
    (
        hex(&bytes[..32]),
        hex(&bytes[32..]),
        i32::from(parity) as u8,
    )
}
pub(super) fn sign(op: &SponsoredUsdcOperation) -> (String, String, u8) {
    sign_digest(keccak(&need(op.customer_signing_preimage())))
}

#[test]
fn one_usdc_execute_has_no_factory_value_owner_change_or_token_approval() {
    let op = operation();
    let call = need(op.calldata());
    assert_eq!(call.len(), 228);
    assert_eq!(&call[..4], &keccak(b"execute(address,uint256,bytes)")[..4]);
    assert_eq!(&call[4..36], need(address(crate::balances::BASE_USDC)));
    assert!(call[36..68].iter().all(|v| *v == 0));
    assert_eq!(call[99], 96);
    assert_eq!(call[131], 68);
    assert_eq!(&call[132..136], &[0xa9, 0x05, 0x9c, 0xbb]);
    assert_eq!(&call[136..168], need(address(&op.recipient)));
    assert_eq!(&call[168..200], uint(1_000_001));
    assert!(call[200..].iter().all(|v| *v == 0));
    let (r, s, v) = sign(&op);
    let signed = need(op.verify_signature(&r, &s, v));
    let rpc = need(signed.rpc_document());
    assert_eq!(rpc["nonce"], "0x20000000000001");
    assert!(rpc.get("factory").is_none() && rpc.get("initCode").is_none());
    assert_eq!(rpc["callData"], format!("0x{}", hex(&call)));
    assert_eq!(
        need(unhex(rpc["signature"].as_str().unwrap_or_default())).len(),
        66
    );
    assert_eq!(
        &need(unhex(rpc["signature"].as_str().unwrap_or_default()))[..1],
        &[0]
    );
    assert_eq!(signed.hash(), format!("0x{}", hex(&need(op.hash()))));
    assert_eq!(need(op.fees.prefund_wei()), "640000000000");
    assert_eq!(need(op.document())["ownership_verified"], false);
    assert_eq!(
        need(op.document())["transaction_settlement_verified"],
        false
    );
}
#[test]
fn exact_light_v2_eip191_owner_signature_binds_every_economic_field() {
    let op = operation();
    let (r, s, v) = sign(&op);
    assert!(op.verify_signature(&r, &s, v).is_ok());
    let (raw_r, raw_s, raw_v) = sign_digest(need(op.hash()));
    assert!(
        op.verify_signature(&raw_r, &raw_s, raw_v).is_err(),
        "a raw UserOperation-hash signature is not LightAccount v2 EOA authorization"
    );
    for field in [
        "account",
        "recipient",
        "owner",
        "paymaster",
        "amount_raw",
        "nonce",
        "paymaster_data_hex",
    ] {
        let mut changed = need(serde_json::to_value(&op).map_err(|_| "vector"));
        changed[field] = json!(match field {
            "amount_raw" => "1000002".into(),
            "nonce" => "9007199254740994".into(),
            "paymaster_data_hex" => "aabbcd".into(),
            _ => format!("0x{}", "55".repeat(20)),
        });
        let different: SponsoredUsdcOperation =
            need(serde_json::from_value(changed).map_err(|_| "vector"));
        assert!(
            different.verify_signature(&r, &s, v).is_err(),
            "changed {field}"
        );
    }
    for field in [
        "call_gas_limit",
        "verification_gas_limit",
        "pre_verification_gas",
        "max_fee_per_gas",
        "max_priority_fee_per_gas",
        "paymaster_verification_gas_limit",
        "paymaster_post_op_gas_limit",
    ] {
        let mut changed = need(serde_json::to_value(&op).map_err(|_| "vector"));
        let old = changed["fees"][field]
            .as_str()
            .unwrap_or_default()
            .parse::<u64>()
            .unwrap_or_default();
        changed["fees"][field] = json!((old + 1).to_string());
        let different: SponsoredUsdcOperation =
            need(serde_json::from_value(changed).map_err(|_| "vector"));
        assert!(
            different.verify_signature(&r, &s, v).is_err(),
            "changed {field}"
        );
    }
}
#[test]
fn amounts_nonce_fees_and_payloads_are_exact_bounded_and_not_execution_permissions() {
    for raw in ["0", "01", "1e6", "-1", "100000001", "18446744073709551616"] {
        let mut op = operation();
        op.amount_raw = raw.into();
        assert!(op.hash().is_err());
    }
    for nonce in ["01", "0x1", "-1", "18446744073709551616"] {
        let mut op = operation();
        op.nonce = nonce.into();
        assert!(op.hash().is_err());
    }
    for data in [
        "0xaabb".to_string(),
        "ABCD".into(),
        "a".into(),
        "00".repeat(2049),
    ] {
        let mut op = operation();
        op.paymaster_data_hex = data;
        assert!(op.hash().is_err());
    }
    let mut op = operation();
    op.fees.max_priority_fee_per_gas = "2000001".into();
    assert!(op.hash().is_err());
    op = operation();
    op.fees.max_fee_per_gas = "1000000000000".into();
    assert!(
        op.hash().is_err(),
        "provider fields cannot exceed finite staging prefund cap"
    );
    let mut doc = need(serde_json::to_value(operation()).map_err(|_| "vector"));
    doc["factory"] = json!(LIGHT_FACTORY);
    assert!(serde_json::from_value::<SponsoredUsdcOperation>(doc).is_err());
    let op = operation();
    let (r, s, v) = sign(&op);
    assert!(op.verify_signature(&r, &s, 27 + v).is_err());
    assert!(op.verify_signature(&r[..62], &s, v).is_err());
    assert!(op.verify_signature(&r, &"00".repeat(32), v).is_err());
}
