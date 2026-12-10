//! Synthetic finalized source receipt vectors. No RPC requests or balances.
use super::*;
use crate::native::cctp::{
    base::tests::{burn, emitted, signature},
    tests::need,
};
fn fixture() -> (
    BaseCctpCall,
    VerifiedTransaction,
    Value,
    Value,
    Value,
    Value,
) {
    let burn = burn();
    let call = need(burn.call());
    let (r, s, v, signed) = signature(&call);
    let block_hash = format!("0x{}", "71".repeat(32));
    let tx = json!({"hash":signed.id(),"from":burn.sender,"to":BASE_MESSENGER,"nonce":"0x7","gas":"0x7a120","gasPrice":"0x989680","value":"0x0","chainId":"0x14a34","type":"0x0","input":format!("0x{}",hex(&need(call.calldata()))),"v":format!("0x{:x}",CHAIN*2+35+u64::from(v)),"r":format!("0x{r}"),"s":format!("0x{s}"),"blockNumber":"0x5a","blockHash":block_hash,"transactionIndex":"0x0"});
    let log = |address: &str, topics: Vec<String>, data: Vec<u8>, index: u64| json!({"address":address,"topics":topics,"data":format!("0x{}",hex(&data)),"transactionHash":signed.id(),"blockHash":block_hash,"blockNumber":"0x5a","transactionIndex":"0x0","logIndex":format!("0x{index:x}"),"removed":false});
    let topic = format!("0x{}", hex(&keccak(b"Transfer(address,address,uint256)")));
    let minter = format!("0x{}", "72".repeat(20));
    let logs = vec![
        log(
            crate::balances::BASE_USDC,
            vec![
                topic.clone(),
                format!("0x{}", hex(&need(address_word(&burn.sender)))),
                format!("0x{}", hex(&need(address_word(&minter)))),
            ],
            uint_word(1000001),
            0,
        ),
        log(
            crate::balances::BASE_USDC,
            vec![
                topic,
                format!("0x{}", hex(&need(address_word(&minter)))),
                format!("0x{}", "00".repeat(32)),
            ],
            uint_word(1000001),
            1,
        ),
        log(
            BASE_TRANSMITTER,
            vec![format!("0x{}", hex(&keccak(b"MessageSent(bytes)")))],
            [uint_word(32), dynamic_bytes(&emitted(&burn))].concat(),
            2,
        ),
    ];
    let receipt = json!({"transactionHash":signed.id(),"blockNumber":"0x5a","blockHash":block_hash,"transactionIndex":"0x0","status":"0x1","gasUsed":"0x30d40","effectiveGasPrice":"0x989680","logs":logs});
    let block = json!({"number":"0x5a","hash":block_hash,"transactions":[signed.id()]});
    let finalized = json!({"number":"0x64","hash":format!("0x{}","73".repeat(32))});
    (call, signed, tx, receipt, block, finalized)
}

fn approval_fixture(
    amount: &str,
) -> (
    BaseCctpCall,
    VerifiedTransaction,
    Value,
    Value,
    Value,
    Value,
) {
    let (burn, _, mut tx, mut receipt, mut block, finalized) = fixture();
    let call = need(BaseCctpCall::approval(&burn.sender, amount, burn.fees));
    let (r, s, v, signed) = signature(&call);
    tx["hash"] = json!(signed.id());
    tx["to"] = json!(crate::balances::BASE_USDC);
    tx["input"] = json!(format!("0x{}", hex(&need(call.calldata()))));
    tx["r"] = json!(format!("0x{r}"));
    tx["s"] = json!(format!("0x{s}"));
    tx["v"] = json!(format!("0x{:x}", CHAIN * 2 + 35 + u64::from(v)));
    receipt["transactionHash"] = json!(signed.id());
    block["transactions"] = json!([signed.id()]);
    let mut log = receipt["logs"][0].clone();
    log["transactionHash"] = json!(signed.id());
    log["topics"] = json!([
        format!("0x{}", hex(&keccak(b"Approval(address,address,uint256)"))),
        format!("0x{}", hex(&need(address_word(&call.sender)))),
        format!("0x{}", hex(&need(address_word(BASE_MESSENGER)))),
    ]);
    log["data"] = json!(format!("0x{}", hex(&uint_word(need(amount.parse())))));
    receipt["logs"] = json!([log]);
    (call, signed, tx, receipt, block, finalized)
}

#[test]
fn finite_approval_and_revocation_are_not_payments_or_source_burns() {
    for amount in ["1000001", "0"] {
        let (call, signed, tx, receipt, block, finalized) = approval_fixture(amount);
        let proof =
            need(call.approval_receipt(&signed, &tx, &receipt, &block, &finalized)).document();
        assert_eq!(proof["approved_amount_raw"], amount);
        assert_eq!(proof["successful_financial_operations"], 0);
        assert_eq!(proof["source_burn_verified"], false);
        assert_eq!(proof["execution_fee_wei_raw"], "2000000000000");
        assert_eq!(proof["total_network_fee_complete"], false);
        assert!(
            call.burn_receipt(&signed, &tx, &receipt, &block, &finalized)
                .is_err()
        );
        for (pointer, wrong) in [
            ("/logs/0/topics/2", json!(format!("0x{}", "11".repeat(32)))),
            ("/logs/0/data", json!(format!("0x{}", hex(&uint_word(99))))),
            ("/logs/0/address", json!(BASE_MESSENGER)),
            ("/logs/0/removed", json!(true)),
            ("/status", json!("0x0")),
        ] {
            let mut changed = receipt.clone();
            *need(changed.pointer_mut(pointer).ok_or("pointer")) = wrong;
            assert!(
                call.approval_receipt(&signed, &tx, &changed, &block, &finalized)
                    .is_err(),
                "{pointer}"
            );
        }
    }
}

#[test]
fn failed_original_approval_burn_and_mint_keep_nonce_and_fees_without_successful_usage() {
    let (call, signed, tx, receipt, block, finalized, _, _) = mint_fixture();
    let cases = [
        approval_fixture("1000001"),
        fixture(),
        (call, signed, tx, receipt, block, finalized),
    ];
    for (index, (call, signed, tx, receipt, block, finalized)) in cases.into_iter().enumerate() {
        assert!(
            call.failed_receipt(&signed, &tx, &receipt, &block, &finalized)
                .is_err()
        );
        let mut failed = receipt.clone();
        failed["status"] = json!("0x0");
        assert!(
            call.failed_receipt(&signed, &tx, &failed, &block, &finalized)
                .is_err()
        );
        failed["logs"] = json!([]);
        let proof = need(call.failed_receipt(&signed, &tx, &failed, &block, &finalized)).document();
        assert_eq!(proof["purpose"], ["approval", "burn", "mint"][index]);
        assert_eq!(proof["amount_raw"], "0");
        assert_eq!(proof["successful_financial_operations"], 0);
        assert_eq!(proof["execution_fee_wei_raw"], "2000000000000");
        assert_eq!(proof["original_nonce_consumed"], true);
        assert_eq!(proof["replacement_authorized"], false);
        assert_eq!(proof["total_network_fee_complete"], false);
        for (pointer, wrong) in [
            ("/transactionHash", json!(format!("0x{}", "81".repeat(32)))),
            ("/status", json!("0x2")),
            ("/gasUsed", json!("0x0")),
        ] {
            let mut changed = failed.clone();
            *need(changed.pointer_mut(pointer).ok_or("pointer")) = wrong;
            assert!(
                call.failed_receipt(&signed, &tx, &changed, &block, &finalized)
                    .is_err(),
                "{pointer}"
            );
        }
        assert!(
            call.burn_receipt(&signed, &tx, &failed, &block, &finalized)
                .is_err()
        );
        assert!(
            call.mint_receipt(
                &signed,
                &tx,
                &failed,
                &block,
                &finalized,
                &json!(format!("0x{}", hex(&uint_word(1))))
            )
            .is_err()
        );
    }
}

fn mint_fixture() -> (
    BaseCctpCall,
    VerifiedTransaction,
    Value,
    Value,
    Value,
    Value,
    Value,
    SourceBurn,
) {
    use crate::native::cctp::tests;
    let (snapshot, keys) = tests::setup();
    let source = SourceBurn {
        message: need(MessageBytes::parse(&tests::emitted())),
        transaction_id: base58(&[61; 64]),
        evidence: json!({"isolated":true}),
    };
    let raw = tests::message();
    let message = need(MessageBytes::parse(&raw));
    let bound = need(message.bind_source(source.message()));
    let attestation = [tests::signed(&raw, &keys[0]), tests::signed(&raw, &keys[1])].concat();
    let verified = need(snapshot.verify(&bound, &attestation, 1010));
    let burn = burn();
    let call = need(BaseCctpCall::mint(&burn.sender, &verified, burn.fees));
    let (r, s, v, signed) = signature(&call);
    let (_, _, mut tx, mut receipt, mut block, finalized) = fixture();
    tx["hash"] = json!(signed.id());
    tx["to"] = json!(BASE_TRANSMITTER);
    tx["input"] = json!(format!("0x{}", hex(&need(call.calldata()))));
    tx["r"] = json!(format!("0x{r}"));
    tx["s"] = json!(format!("0x{s}"));
    tx["v"] = json!(format!("0x{:x}", CHAIN * 2 + 35 + u64::from(v)));
    receipt["transactionHash"] = json!(signed.id());
    block["transactions"] = json!([signed.id()]);
    let log = |contract: &str, topics: Vec<String>, data: Vec<u8>, index: u64| json!({"address":contract,"topics":topics,"data":format!("0x{}",hex(&data)),"transactionHash":signed.id(),"blockHash":receipt["blockHash"],"blockNumber":"0x5a","transactionIndex":"0x0","logIndex":format!("0x{index:x}"),"removed":false});
    let transfer = format!("0x{}", hex(&keccak(b"Transfer(address,address,uint256)")));
    let zero = format!("0x{}", "00".repeat(32));
    let recipient = format!("0x{}", hex(&raw[184..216]));
    receipt["logs"] = json!([
        log(
            crate::balances::BASE_USDC,
            vec![transfer.clone(), zero.clone(), recipient.clone()],
            uint_word(999992),
            0
        ),
        log(
            crate::balances::BASE_USDC,
            vec![
                transfer,
                zero,
                format!(
                    "0x{}",
                    hex(&need(address_word(
                        "0x1111111111111111111111111111111111111111"
                    )))
                )
            ],
            uint_word(9),
            1
        ),
        log(
            BASE_MESSENGER,
            vec![
                format!(
                    "0x{}",
                    hex(&keccak(b"MintAndWithdraw(address,uint256,address,uint256)"))
                ),
                recipient,
                format!("0x{}", hex(&need(address_word(crate::balances::BASE_USDC))))
            ],
            [uint_word(999992), uint_word(9)].concat(),
            2
        ),
        log(
            BASE_TRANSMITTER,
            vec![
                format!(
                    "0x{}",
                    hex(&keccak(
                        b"MessageReceived(address,uint32,bytes32,bytes32,uint32,bytes)"
                    ))
                ),
                format!("0x{}", hex(&need(address_word(&call.sender)))),
                format!("0x{}", hex(&raw[12..44])),
                format!("0x{}", hex(&uint_word(2000)))
            ],
            [
                uint_word(5),
                raw[44..76].to_vec(),
                uint_word(96),
                dynamic_bytes(&raw[148..])
            ]
            .concat(),
            3
        )
    ]);
    let used = json!(format!("0x{}", hex(&uint_word(1))));
    (call, signed, tx, receipt, block, finalized, used, source)
}

#[test]
fn native_burn_attestation_and_original_mint_bind_one_parent_without_internal_leg_billing() {
    let (call, signed, tx, receipt, block, finalized, used, source) = mint_fixture();
    let mint = need(call.mint_receipt(&signed, &tx, &receipt, &block, &finalized, &used));
    assert_eq!(mint.document()["destination_mint_verified"], true);
    assert_eq!(mint.document()["source_burn_verified"], false);
    let complete = need(mint.bind_source(&source));
    assert_eq!(complete["native_workflow_settlement_observed"], true);
    assert_eq!(complete["amount_raw"], "1000001");
    assert_eq!(complete["net_amount_raw"], "999992");
    assert_eq!(complete["protocol_fee_raw"], "9");
    assert_eq!(complete["completed_parent_operations"], 1);
    assert_eq!(complete["billing_operation_created"], false);
    assert_eq!(complete["ledger_credit_created"], false);
    let mut foreign = source;
    foreign.message.raw[184] ^= 1;
    assert!(mint.bind_source(&foreign).is_err());
}
#[test]
fn destination_mint_rejects_wrong_nonce_partial_credit_forged_events_and_unused_nonce() {
    let (call, signed, tx, receipt, block, finalized, used, _) = mint_fixture();
    assert!(
        call.mint_receipt(
            &signed,
            &tx,
            &receipt,
            &block,
            &finalized,
            &json!(format!("0x{}", hex(&uint_word(0))))
        )
        .is_err()
    );
    for (pointer, wrong) in [
        ("/status", json!("0x0")),
        (
            "/logs/0/data",
            json!(format!("0x{}", hex(&uint_word(999991)))),
        ),
        ("/logs/1/data", json!(format!("0x{}", hex(&uint_word(10))))),
        ("/logs/2/address", json!(BASE_TRANSMITTER)),
        ("/logs/3/topics/2", json!(format!("0x{}", "ee".repeat(32)))),
        (
            "/logs/3/topics/3",
            json!(format!("0x{}", hex(&uint_word(1000)))),
        ),
        ("/logs/3/removed", json!(true)),
    ] {
        let mut changed = receipt.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(
            call.mint_receipt(&signed, &tx, &changed, &block, &finalized, &used)
                .is_err(),
            "{pointer}"
        );
    }
    let mut duplicate = receipt.clone();
    let item = duplicate["logs"][3].clone();
    need(duplicate["logs"].as_array_mut().ok_or("array")).push(item);
    assert!(
        call.mint_receipt(&signed, &tx, &duplicate, &block, &finalized, &used)
            .is_err()
    );
}
#[test]
fn burn_requires_exact_original_signature_inclusion_and_both_native_token_effects() {
    let (call, signed, tx, receipt, block, finalized) = fixture();
    let proof = need(call.burn_receipt(&signed, &tx, &receipt, &block, &finalized));
    assert_eq!(proof.transaction_id(), signed.id());
    let document = proof.document();
    assert_eq!(document["source_burn_verified"], true);
    assert_eq!(document["destination_mint_verified"], false);
    assert_eq!(document["completed_financial_operation"], false);
    assert_eq!(document["independent_finality_certified"], false);
    assert_eq!(need(proof.message().amount_raw()), "1000001");
    assert_eq!(
        document["evidence"]["execution_fee_wei_raw"],
        "2000000000000"
    );
}
#[test]
fn absent_partial_removed_duplicated_foreign_or_unfinalized_burns_cannot_supply_source_proof() {
    let (call, signed, tx, receipt, block, finalized) = fixture();
    for (pointer, value) in [
        ("/status", json!("0x0")),
        ("/blockNumber", json!("0x5b")),
        ("/blockHash", json!(format!("0x{}", "74".repeat(32)))),
        ("/logs/0/removed", json!(true)),
        ("/logs/1/logIndex", json!("0x0")),
        ("/logs/2/address", json!(BASE_MESSENGER)),
        (
            "/logs/0/data",
            json!(format!("0x{}", hex(&uint_word(1000000)))),
        ),
        (
            "/logs/1/topics/2",
            json!(format!("0x{}", hex(&need(address_word(&burn().sender))))),
        ),
    ] {
        let mut changed = receipt.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = value;
        assert!(
            call.burn_receipt(&signed, &tx, &changed, &block, &finalized)
                .is_err(),
            "{pointer}"
        );
    }
    for (pointer, value) in [
        ("/nonce", json!("0x8")),
        ("/input", json!("0x")),
        ("/chainId", json!("0x1")),
        ("/value", json!("0x1")),
        ("/r", json!(format!("0x{}", "11".repeat(32)))),
    ] {
        let mut changed = tx.clone();
        *need(changed.pointer_mut(pointer).ok_or("pointer")) = value;
        assert!(
            call.burn_receipt(&signed, &changed, &receipt, &block, &finalized)
                .is_err(),
            "{pointer}"
        );
    }
    let mut missing = receipt.clone();
    missing["logs"].as_array_mut().map(|v| v.pop());
    assert!(
        call.burn_receipt(&signed, &tx, &missing, &block, &finalized)
            .is_err()
    );
    let mut duplicate = receipt.clone();
    let item = duplicate["logs"][2].clone();
    need(duplicate["logs"].as_array_mut().ok_or("logs")).push(item);
    assert!(
        call.burn_receipt(&signed, &tx, &duplicate, &block, &finalized)
            .is_err()
    );
    let mut old = finalized.clone();
    old["number"] = json!("0x59");
    assert!(
        call.burn_receipt(&signed, &tx, &receipt, &block, &old)
            .is_err()
    );
    let mut wrong_block = block;
    wrong_block["transactions"] = json!([]);
    assert!(
        call.burn_receipt(&signed, &tx, &receipt, &wrong_block, &finalized)
            .is_err()
    );
}

#[test]
fn fee_enrichment_uses_original_inclusion_for_each_leg_without_completing_a_parent() {
    let (call, signed, tx, receipt, block, finalized) = approval_fixture("1000001");
    let observation = BaseCallObservation::Approval(need(
        call.approval_receipt(&signed, &tx, &receipt, &block, &finalized),
    ));
    let (call, signed, tx, receipt, block, finalized) = fixture();
    let burn = BaseCallObservation::Burn(need(
        call.burn_receipt(&signed, &tx, &receipt, &block, &finalized),
    ));
    let (call, signed, tx, receipt, block, finalized, used, _) = mint_fixture();
    let mint = BaseCallObservation::Mint(need(
        call.mint_receipt(&signed, &tx, &receipt, &block, &finalized, &used),
    ));
    let mut receipt = receipt;
    receipt["status"] = json!("0x0");
    receipt["logs"] = json!([]);
    let failed = BaseCallObservation::Failed(need(
        call.failed_receipt(&signed, &tx, &receipt, &block, &finalized),
    ));
    for (index, value) in [observation, burn, mint, failed].into_iter().enumerate() {
        let context = need(value.fee_context());
        assert_eq!(context["position"], 90);
        assert_eq!(context["block_hash"], format!("0x{}", "71".repeat(32)));
        assert_eq!(context["network_fee"]["execution_raw"], "2000000000000");
        assert_eq!(
            context["execution_outcome"],
            if index == 3 { "failed" } else { "succeeded" }
        );
        assert_eq!(context["financial_parent_completion_created"], false);
    }
}
