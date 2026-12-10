use super::*;
use serde_json::{Value, json};
fn need<T, E>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|_| panic!("isolated company fee signer"))
}
fn setup() -> (Value, Uuid, usdc::SolanaUsdcTransfer, Ed25519KeyPair) {
    let company = need(Ed25519KeyPair::from_seed_unchecked(&[82; 32]));
    let customer = need(Ed25519KeyPair::from_seed_unchecked(&[83; 32]));
    let org = Uuid::from_u128(1);
    let payer = base58(company.public_key().as_ref());
    let config = json!({"purpose":"AZUMS_SOLANA_DEVNET_COMPANY_FEES_V1","environment":"staging","network":"solana_devnet","seed_hex":hex(&[82;32]),"approval":{"approval_id":Uuid::from_u128(2),"issued_at_epoch":100,"expires_at_epoch":200,"fee_payer":payer,"global_daily_limit_lamports":"100000","organizations":[{"organization_id":org,"daily_limit_lamports":"100000","per_transfer_limit_lamports":"20000"}]}});
    let plan: usdc::SolanaUsdcTransfer = need(serde_json::from_value(
        json!({"source":{"address":base58(&[10;32]),"owner":base58(customer.public_key().as_ref()),"amount":5000001,"slot":100},"destination":{"address":base58(&[11;32]),"owner":base58(&[12;32]),"amount":0,"slot":100},"amount_raw":"1000001","recent_blockhash":base58(&[9;32]),"last_valid_block_height":500}),
    ));
    (config, org, need(plan.with_fee_payer(&payer)), customer)
}
fn parse(value: &Value, now: u64) -> Result<CompanyFeeSigner> {
    CompanyFeeSigner::parse(&need(serde_json::to_vec(value)), now)
}
#[test]
fn company_fee_keys_require_bounded_explicit_devnet_approval_and_matching_identity() {
    let (config, _, _, _) = setup();
    let signer = need(parse(&config, 150));
    let public = need(signer.approval().document()).to_string();
    assert!(!public.contains("seed_hex"));
    for (field, value) in [
        ("environment", json!("production")),
        ("purpose", json!("AZUMS_NATIVE_RECEIPTS")),
        ("network", json!("base_sepolia")),
        ("seed_hex", json!(hex(&[84; 32]))),
    ] {
        let mut wrong = config.clone();
        wrong[field] = value;
        assert!(parse(&wrong, 150).is_err(), "{field}");
    }
    for (field, value) in [
        ("issued_at_epoch", json!(151)),
        ("expires_at_epoch", json!(150)),
        ("expires_at_epoch", json!(100000)),
        ("global_daily_limit_lamports", json!("0100000")),
        ("global_daily_limit_lamports", json!("0")),
        ("approval_id", json!(Uuid::nil())),
    ] {
        let mut wrong = config.clone();
        wrong["approval"][field] = value;
        assert!(parse(&wrong, 150).is_err(), "{field}");
    }
    let mut duplicate = config.clone();
    let org = duplicate["approval"]["organizations"][0].clone();
    need(
        duplicate["approval"]["organizations"]
            .as_array_mut()
            .ok_or(()),
    )
    .push(org);
    assert!(parse(&duplicate, 150).is_err());
    assert!(CompanyFeeSigner::load("production", std::path::Path::new("not-read"), 150).is_err());
}
#[test]
fn fee_signer_requires_customer_proof_exact_payer_and_organization_allocation() {
    let (config, org, plan, customer) = setup();
    let signer = need(parse(&config, 150));
    let customer_sig = customer.sign(&need(plan.message()));
    let fee =
        need(signer.sign_exact_after_admission(org, &plan, customer_sig.as_ref(), "10000", 150));
    let signed = need(plan.verify_sponsored_signatures(customer_sig.as_ref(), &fee));
    assert_eq!(signed.network(), Network::SolanaDevnet);
    assert!(
        signer
            .sign_exact_after_admission(
                Uuid::from_u128(3),
                &plan,
                customer_sig.as_ref(),
                "10000",
                150
            )
            .is_err()
    );
    for raw in ["0", "20001", "010000", "-1", "1e4"] {
        assert!(
            signer
                .sign_exact_after_admission(org, &plan, customer_sig.as_ref(), raw, 150)
                .is_err()
        );
    }
    assert!(
        signer
            .sign_exact_after_admission(org, &plan, &[0; 64], "10000", 150)
            .is_err()
    );
    assert!(
        signer
            .sign_exact_after_admission(org, &plan, customer_sig.as_ref(), "10000", 200)
            .is_err()
    );
    let mut changed = need(serde_json::to_value(&plan));
    changed["amount_raw"] = json!("1000002");
    let changed = need(serde_json::from_value(changed));
    assert!(
        signer
            .sign_exact_after_admission(org, &changed, customer_sig.as_ref(), "10000", 150)
            .is_err()
    );
}
#[test]
fn public_approval_hash_is_semantic_and_allocations_cannot_exceed_company_cap() {
    let (mut config, _, _, _) = setup();
    config["approval"]["organizations"][0]["daily_limit_lamports"] = json!("60000");
    need(config["approval"]["organizations"].as_array_mut().ok_or(())).push(json!({"organization_id":Uuid::from_u128(3),"daily_limit_lamports":"40000","per_transfer_limit_lamports":"20000"}));
    let a = need(parse(&config, 150));
    need(config["approval"]["organizations"].as_array_mut().ok_or(())).reverse();
    let b = need(parse(&config, 150));
    assert_eq!(need(a.approval().digest()), need(b.approval().digest()));
    config["approval"]["organizations"][0]["daily_limit_lamports"] = json!("40001");
    assert!(parse(&config, 150).is_err());
}
