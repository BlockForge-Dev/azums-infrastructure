use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated Base fee protocol: {e:?}"))
}
#[test]
fn uint256_fee_components_remain_exact_and_canonical() {
    assert_eq!(
        need(add_raw("900719925474099312345678", "1")),
        "900719925474099312345679"
    );
    let max = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
    assert_eq!(need(add_raw(max, "0")), max);
    assert!(add_raw(max, "1").is_err());
    for v in ["01", "-1", "1e6", "0.1"] {
        assert!(add_raw(v, "1").is_err());
    }
    assert_eq!(
        need(abi_word(&json!(format!("0x{:064x}", 600000000001u64)))),
        "600000000001"
    );
    assert_eq!(need(rpc_units(&json!("0x0"))), "0");
    for bad in [json!(1), json!("0x00"), json!("0x"), json!("0x1.1")] {
        assert!(rpc_units(&bad).is_err());
    }
    assert!(abi_word(&json!("0x1")).is_err());
}
#[test]
fn quotes_bind_the_exact_unsigned_transaction_and_never_claim_a_chain_fee_cap() {
    let plan = super::super::tests::base_plan();
    let mut q = BaseFeeQuote {
        unsigned_sha256: crate::digest(&need(plan.unsigned())),
        block_number: 100,
        block_hash: format!("0x{}", "12".repeat(32)),
        quoted_at_epoch: 100,
        execution_raw: need(execution_fields(&plan.gas_price_wei, plan.gas_limit)),
        l1_estimate_raw: "123".into(),
        operator_estimate_raw: "7".into(),
        total_estimate_raw: "1000000000130".into(),
        oracle_code_sha256: "a".repeat(64),
        estimate_only: true,
        onchain_total_cap_enforced: false,
    };
    need(q.validate(&plan, 100));
    assert!(q.validate(&plan, 161).is_err());
    assert!(q.validate(&plan, 99).is_err());
    q.onchain_total_cap_enforced = true;
    assert!(q.validate(&plan, 100).is_err());
    q.onchain_total_cap_enforced = false;
    let mut changed = plan.clone();
    changed.amount_raw = "1000002".into();
    assert!(q.validate(&changed, 100).is_err());
    q.total_estimate_raw = "1000000000129".into();
    assert!(q.validate(&plan, 100).is_err());
}

#[test]
fn cctp_estimates_cannot_borrow_a_transfer_quote_or_change_the_original_burn_terms() {
    use crate::native::cctp::{BaseCctpBurn, BaseCctpFees};
    let mut burn = BaseCctpBurn {
        sender: format!("0x{}", "11".repeat(20)),
        solana_token_account: base58(&[12; 32]),
        solana_destination_caller: None,
        amount_raw: "1000001".into(),
        max_protocol_fee_raw: "100".into(),
        fees: BaseCctpFees {
            nonce: 3,
            gas_price_wei: "10000000".into(),
            gas_limit: 500000,
        },
    };
    let call = need(burn.call());
    let q = BaseFeeQuote {
        unsigned_sha256: crate::digest(&need(call.unsigned())),
        block_number: 100,
        block_hash: format!("0x{}", "12".repeat(32)),
        quoted_at_epoch: 100,
        execution_raw: "5000000000000".into(),
        l1_estimate_raw: "123".into(),
        operator_estimate_raw: "7".into(),
        total_estimate_raw: "5000000000130".into(),
        oracle_code_sha256: "a".repeat(64),
        estimate_only: true,
        onchain_total_cap_enforced: false,
    };
    need(q.validate_cctp(&call, 100));
    assert!(q.validate_cctp(&call, 161).is_err());
    assert!(q.validate(&super::super::tests::base_plan(), 100).is_err());
    burn.max_protocol_fee_raw = "101".into();
    assert!(q.validate_cctp(&need(burn.call()), 100).is_err());
    burn.max_protocol_fee_raw = "100".into();
    burn.fees.nonce += 1;
    assert!(q.validate_cctp(&need(burn.call()), 100).is_err());
    assert_eq!(need(q.document())["onchain_total_cap_enforced"], false);
}
