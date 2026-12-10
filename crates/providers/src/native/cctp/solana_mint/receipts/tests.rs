//! Synthetic original receive transaction; no RPC, customer keys or funds.
use super::*;
use crate::native::cctp::{
    solana_mint::accounts::tests::{Fixture, fixture},
    tests::need,
};
fn evidence() -> (Fixture, VerifiedTransaction, Value, Value, Value) {
    let fixture = fixture();
    let (message, keys) = need(fixture.plan.wire());
    let signed = need(
        fixture
            .plan
            .verify_signature(fixture.key.sign(&message).as_ref()),
    );
    let status = json!({"context":{"slot":104},"value":[{"slot":103,"confirmationStatus":"finalized","confirmations":null,"err":null}]});
    let balances = |recipient: u64, fee: u64, custody: u64| {
        [(&fixture.plan.recipient,recipient),(&fixture.plan.fee,fee),(&fixture.plan.custody,custody)].into_iter().map(|(token,amount)|json!({"accountIndex":need(keys.iter().position(|v|v==&token.address).ok_or("index")),"owner":token.owner,"mint":crate::balances::SOL_USDC,"programId":azums_solana::TOKEN_PROGRAM,"uiTokenAmount":{"amount":amount.to_string(),"decimals":6}})).collect::<Vec<_>>()
    };
    let nonce_index = need(
        keys.iter()
            .position(|v| v == &fixture.plan.addresses.used_nonce)
            .ok_or("nonce"),
    );
    let mut pre = vec![10000u64; keys.len()];
    pre[0] = 100_000_000;
    pre[nonce_index] = 0;
    let mut post = pre.clone();
    post[0] -= 2_005_000;
    post[nonce_index] = 2_000_000;
    let transaction = json!({"slot":103,"version":"legacy","transaction":[BASE64.encode(signed.bytes()),"base64"],"meta":{"err":null,"fee":5000,"preTokenBalances":balances(5,2,10_000_000),"postTokenBalances":balances(999997,11,8999999),"preBalances":pre,"postBalances":post,"loadedAddresses":{"readonly":[],"writable":[]}}});
    let mut raw = discriminator("account:UsedNonce").to_vec();
    raw.push(1);
    let nonce = json!({"context":{"slot":104},"value":{"owner":SOL_TRANSMITTER,"executable":false,"data":[BASE64.encode(&raw),"base64"]}});
    (fixture, signed, status, transaction, nonce)
}
#[test]
fn original_custody_transfer_and_consumed_nonce_bind_one_parent_after_exact_fees_and_rent() {
    let (fixture, signed, status, transaction, nonce) = evidence();
    let mint = need(
        fixture
            .plan
            .receipt(&signed, &status, &transaction, &nonce, 105),
    );
    assert_eq!(
        mint.document()["evidence"]["destination_effect"],
        "circle_custody_transfer"
    );
    assert_eq!(
        mint.document()["evidence"]["network_fee_lamports_raw"],
        "5000"
    );
    assert_eq!(
        mint.document()["evidence"]["nonce_rent_lamports_raw"],
        "2000000"
    );
    let workflow = need(mint.bind_source(&fixture.source));
    assert_eq!(workflow["native_workflow_settlement_observed"], true);
    assert_eq!(workflow["completed_parent_operations"], 1);
    assert_eq!(workflow["amount_raw"], "1000001");
    assert_eq!(workflow["net_amount_raw"], "999992");
    assert_eq!(workflow["protocol_fee_raw"], "9");
    assert_eq!(workflow["ledger_credit_created"], false);
    assert_eq!(workflow["billing_operation_created"], false);
}

#[test]
fn failed_destination_keeps_source_recovery_open_without_claiming_custody_transfer() {
    let (fixture, signed, mut status, mut transaction, _) = evidence();
    let error = json!({"InstructionError":[0,{"Custom":6002}]});
    status["value"][0]["err"] = error.clone();
    transaction["meta"]["err"] = error;
    transaction["meta"]["postTokenBalances"] = transaction["meta"]["preTokenBalances"].clone();
    let mut post = transaction["meta"]["preBalances"].clone();
    post[0] = json!(need(post[0].as_u64().ok_or("payer")) - 5000);
    transaction["meta"]["postBalances"] = post;
    let proof = need(
        fixture
            .plan
            .failed_receipt(&signed, &status, &transaction, 105),
    )
    .document();
    assert_eq!(proof["purpose"], "mint");
    assert_eq!(proof["successful_financial_operations"], 0);
    assert_eq!(proof["network_fee"]["total_raw"], "5000");
    assert_eq!(proof["rent_lamports_raw"], "0");
    assert_eq!(proof["replacement_authorized"], false);
    for (pointer, value) in [
        ("/meta/postTokenBalances/0/uiTokenAmount/amount", json!("6")),
        ("/meta/postBalances/2", json!(1)),
        ("/meta/fee", json!(0)),
        ("/meta/err", Value::Null),
    ] {
        let mut changed = transaction.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = value;
        assert!(
            fixture
                .plan
                .failed_receipt(&signed, &status, &changed, 105)
                .is_err(),
            "{pointer}"
        );
    }
    let mut missing = transaction.clone();
    need(missing["meta"].as_object_mut().ok_or("meta")).remove("err");
    assert!(
        fixture
            .plan
            .failed_receipt(&signed, &status, &missing, 105)
            .is_err()
    );
    status["value"][0]["err"] = json!({"InstructionError":[0,{"Custom":6003}]});
    assert!(
        fixture
            .plan
            .failed_receipt(&signed, &status, &transaction, 105)
            .is_err()
    );
}
#[test]
fn partial_recipient_custody_or_fee_effects_bad_nonce_and_failed_or_older_receipts_stay_unproven() {
    let (fixture, signed, status, transaction, nonce) = evidence();
    for (pointer, wrong) in [
        (
            "/meta/postTokenBalances/0/uiTokenAmount/amount",
            json!("999996"),
        ),
        (
            "/meta/postTokenBalances/1/uiTokenAmount/amount",
            json!("10"),
        ),
        (
            "/meta/postTokenBalances/2/uiTokenAmount/amount",
            json!("9000000"),
        ),
        ("/meta/postBalances/0", json!(100000000)),
        ("/meta/err", json!({"InstructionError":[0,"invalid"]})),
        ("/version", json!(0)),
        ("/slot", json!(99)),
        ("/transaction/0", json!(BASE64.encode(&[0; 100]))),
    ] {
        let mut changed = transaction.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(
            fixture
                .plan
                .receipt(&signed, &status, &changed, &nonce, 105)
                .is_err(),
            "{pointer}"
        );
    }
    for (pointer, wrong) in [
        ("/context/slot", json!(102)),
        ("/value/owner", json!(SOL_MESSENGER)),
        ("/value/data/0", json!(BASE64.encode(&[0; 9]))),
    ] {
        let mut changed = nonce.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(
            fixture
                .plan
                .receipt(&signed, &status, &transaction, &changed, 105)
                .is_err(),
            "{pointer}"
        );
    }
    let mut changed = status.clone();
    changed["value"][0]["confirmationStatus"] = json!("confirmed");
    assert!(
        fixture
            .plan
            .receipt(&signed, &changed, &transaction, &nonce, 105)
            .is_err()
    );
    let mut changed = transaction.clone();
    need(changed["meta"].as_object_mut().ok_or("meta")).remove("err");
    assert!(
        fixture
            .plan
            .receipt(&signed, &status, &changed, &nonce, 105)
            .is_err()
    );
}
