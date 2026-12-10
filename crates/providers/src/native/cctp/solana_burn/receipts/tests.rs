//! Synthetic source inclusion/account/balance evidence, never a real deposit.
use super::*;
use crate::native::cctp::{solana_burn::tests::fixture as plan_fixture, tests::need};
fn fixture() -> (
    SolanaCctpBurn,
    VerifiedTransaction,
    Value,
    Value,
    Value,
    Attesters,
) {
    let (plan, customer, event_key) = plan_fixture();
    let (message, accounts) = need(plan.wire());
    let signed = need(plan.verify_signatures(
        customer.sign(&message).as_ref(),
        event_key.sign(&message).as_ref(),
    ));
    let status = json!({"context":{"slot":102},"value":[{"slot":100,"confirmationStatus":"finalized","confirmations":null,"err":null}]});
    let mut pre = vec![10000u64; accounts.len()];
    pre[0] = 1_000_000_000;
    pre[1] = 0;
    let mut post = pre.clone();
    post[0] -= 4_010_000;
    post[1] = 4_000_000;
    let source_index = need(
        accounts
            .iter()
            .position(|v| v == &plan.source_token_account)
            .ok_or("source"),
    );
    let balance = |amount: u64| json!({"accountIndex":source_index,"owner":plan.owner,"mint":crate::balances::SOL_USDC,"programId":azums_solana::TOKEN_PROGRAM,"uiTokenAmount":{"decimals":6,"amount":amount.to_string()}});
    let tx = json!({"slot":100,"version":"legacy","transaction":[BASE64.encode(signed.bytes()),"base64"],"meta":{"err":null,"fee":10000,"preBalances":pre,"postBalances":post,"preTokenBalances":[balance(2_000_001)],"postTokenBalances":[balance(1_000_000)],"loadedAddresses":{"readonly":[],"writable":[]}}});
    let mut emitted = crate::native::cctp::tests::emitted();
    emitted[108..140].copy_from_slice(&need(base::address_word(need(
        plan.base_destination_caller.as_deref().ok_or("caller"),
    ))));
    emitted[184..216].copy_from_slice(&need(base::address_word(&plan.base_mint_recipient)));
    emitted[248..280].copy_from_slice(&need(solana_public(&plan.owner)));
    let mut bytes = sha2::Sha256::digest(b"account:MessageSent")[..8].to_vec();
    bytes.extend(need(solana_public(&plan.owner)));
    bytes.extend(1000i64.to_le_bytes());
    bytes.extend(376u32.to_le_bytes());
    bytes.extend(emitted);
    let event = json!({"context":{"slot":101},"value":{"owner":SOL_TRANSMITTER,"executable":false,"data":[BASE64.encode(&bytes),"base64"]}});
    let state = Attesters {
        network: Network::SolanaDevnet,
        version: 1,
        threshold: 1,
        keys: [vec![1; 20]].into(),
        observed_at: 1000,
        evidence: json!({"isolated":true}),
    };
    (plan, signed, status, tx, event, state)
}
#[test]
fn original_solana_burn_retains_separate_principal_fee_and_event_rent_evidence() {
    let (plan, signed, status, tx, event, state) = fixture();
    let proof = need(plan.burn_receipt(&signed, &status, &tx, &event, 103, &state));
    let document = proof.document();
    assert_eq!(document["source_burn_verified"], true);
    assert_eq!(document["destination_mint_verified"], false);
    assert_eq!(document["completed_financial_operation"], false);
    assert_eq!(document["evidence"]["execution_fee_lamports_raw"], "10000");
    assert_eq!(document["evidence"]["event_rent_lamports_raw"], "4000000");
    assert_eq!(document["evidence"]["rent_is_not_network_fee"], true);
    assert_eq!(need(proof.message().amount_raw()), "1000001");
}

#[test]
fn failed_burn_retains_original_fee_without_burn_event_rent_or_successful_usage() {
    let (plan, signed, mut status, mut tx, _, _) = fixture();
    let err = json!({"InstructionError":[0,{"Custom":6001}]});
    status["value"][0]["err"] = err.clone();
    tx["meta"]["err"] = err;
    tx["meta"]["postTokenBalances"] = tx["meta"]["preTokenBalances"].clone();
    let mut post = tx["meta"]["preBalances"].clone();
    post[0] = json!(need(post[0].as_u64().ok_or("payer")) - 10000);
    tx["meta"]["postBalances"] = post;
    let proof = need(plan.failed_receipt(&signed, &status, &tx, 103)).document();
    assert_eq!(proof["amount_raw"], "0");
    assert_eq!(proof["purpose"], "burn");
    assert_eq!(proof["network_fee"]["total_raw"], "10000");
    assert_eq!(proof["rent_lamports_raw"], "0");
    assert_eq!(proof["replacement_authorized"], false);
    for (pointer, value) in [
        ("/meta/postBalances/1", json!(1)),
        (
            "/meta/postTokenBalances/0/uiTokenAmount/amount",
            json!("2000000"),
        ),
        ("/meta/err", Value::Null),
        ("/version", json!(0)),
        ("/transaction/0", json!(BASE64.encode(&[1; 130]))),
    ] {
        let mut changed = tx.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = value;
        assert!(
            plan.failed_receipt(&signed, &status, &changed, 103)
                .is_err(),
            "{pointer}"
        );
    }
    status["value"][0]["confirmationStatus"] = json!("confirmed");
    assert!(plan.failed_receipt(&signed, &status, &tx, 103).is_err());
}
#[test]
fn wrong_event_owner_partial_burn_missing_or_unfinalized_original_never_creates_source_proof() {
    let (plan, signed, status, tx, event, state) = fixture();
    for (pointer, wrong) in [
        ("/value/owner", json!(SOL_MESSENGER)),
        ("/context/slot", json!(99)),
        ("/value/data/0", json!(BASE64.encode(&[0; 428]))),
    ] {
        let mut altered = event.clone();
        *need(altered.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(
            plan.burn_receipt(&signed, &status, &tx, &altered, 103, &state)
                .is_err(),
            "{pointer}"
        );
    }
    for (pointer, wrong) in [
        (
            "/meta/postTokenBalances/0/uiTokenAmount/amount",
            json!("1000001"),
        ),
        ("/meta/postBalances/0", json!(999990000)),
        ("/meta/preBalances/1", json!(1)),
        ("/meta/err", json!({"InstructionError":[0,"invalid"]})),
        ("/transaction/0", json!(BASE64.encode(&[0; 100]))),
    ] {
        let mut altered = tx.clone();
        *need(altered.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(
            plan.burn_receipt(&signed, &status, &altered, &event, 103, &state)
                .is_err(),
            "{pointer}"
        );
    }
    let mut old = status.clone();
    let mut missing = tx.clone();
    need(missing["meta"].as_object_mut().ok_or("meta")).remove("err");
    assert!(
        plan.burn_receipt(&signed, &status, &missing, &event, 103, &state)
            .is_err()
    );
    let mut missing = status.clone();
    need(missing["value"][0].as_object_mut().ok_or("status")).remove("err");
    assert!(
        plan.burn_receipt(&signed, &missing, &tx, &event, 103, &state)
            .is_err()
    );
    old["value"][0]["confirmationStatus"] = json!("confirmed");
    assert!(
        plan.burn_receipt(&signed, &old, &tx, &event, 103, &state)
            .is_err()
    );
    assert!(
        plan.burn_receipt(&signed, &status, &tx, &event, 99, &state)
            .is_err()
    );
}
