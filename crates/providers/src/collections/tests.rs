use super::*;
fn base() -> (ReceivingAccount, String, Value, Value, Value) {
    let account = ReceivingAccount {
        network: Network::BaseSepolia,
        owner: format!("0x{}", "22".repeat(20)),
        address: format!("0x{}", "22".repeat(20)),
        token_identifier: BASE_USDC.into(),
        decimals: 6,
        position: 9,
    };
    let id = format!("0x{}", "aa".repeat(32));
    let block_hash = format!("0x{}", "bb".repeat(32));
    let log = json!({"address":BASE_USDC,"topics":[TRANSFER,format!("0x{}{}","00".repeat(12),"11".repeat(20)),format!("0x{}{}","00".repeat(12),"22".repeat(20))],"data":format!("0x{:064x}",9007199254740993u64),"transactionHash":id,"blockHash":block_hash,"blockNumber":"0xa","logIndex":"0x0","removed":false});
    let mut log = log;
    log["transactionIndex"] = json!("0x0");
    let receipt = json!({"transactionHash":id,"transactionIndex":"0x0","blockHash":block_hash,"blockNumber":"0xa","status":"0x1","logs":[log]});
    let block = json!({"number":"0xa","hash":block_hash,"timestamp":"0x3e8","transactions":[id]});
    (account, id, receipt, block, json!({"number":"0xb"}))
}
#[test]
fn base_accepts_exact_finalized_incoming_units_and_rejects_conflicts() {
    let (a, id, r, b, f) = base();
    let deposits = base_deposits(&a, &id, &r, &b, &f).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(deposits.len(), 1);
    assert_eq!(deposits[0].amount_raw, "9007199254740993");
    let mut wrong_block = b.clone();
    wrong_block["transactions"] = json!([]);
    assert!(base_deposits(&a, &id, &r, &wrong_block, &f).is_err());
    for field in ["status", "transactionHash", "blockHash"] {
        let mut bad = r.clone();
        bad[field] = json!("0x0");
        assert!(base_deposits(&a, &id, &bad, &b, &f).is_err());
    }
    let mut bad = r.clone();
    bad["logs"][0]["removed"] = json!(true);
    assert!(base_deposits(&a, &id, &bad, &b, &f).is_err());
    let mut bad = r.clone();
    bad["logs"][0]["address"] = json!(format!("0x{}", "33".repeat(20)));
    assert!(base_deposits(&a, &id, &bad, &b, &f).is_err());
    let mut bad = r.clone();
    let duplicate = bad["logs"][0].clone();
    bad["logs"]
        .as_array_mut()
        .unwrap_or_else(|| panic!("logs"))
        .push(duplicate);
    assert!(base_deposits(&a, &id, &bad, &b, &f).is_err());
    assert!(base_deposits(&a, &id, &r, &b, &json!({"number":"0x9"})).is_err());
    let mut bad = a.clone();
    bad.position = 10;
    assert!(base_deposits(&bad, &id, &r, &b, &f).is_err());
    assert_eq!(
        hex_amount(&json!(format!("0x{}", "f".repeat(64)))).unwrap_or_default(),
        "115792089237316195423570985008687907853269984665640564039457584007913129639935"
    );
}
fn sol() -> (ReceivingAccount, String, Value, Value) {
    let address = native::base58(&[2; 32]);
    let owner = native::base58(&[3; 32]);
    let sender = native::base58(&[4; 32]);
    let id = native::base58(&[5; 64]);
    let a = ReceivingAccount {
        network: Network::SolanaDevnet,
        owner: owner.clone(),
        address: address.clone(),
        token_identifier: SOL_USDC.into(),
        decimals: 6,
        position: 9,
    };
    let balance = |raw: &str| json!({"accountIndex":0,"owner":owner,"mint":SOL_USDC,"uiTokenAmount":{"amount":raw,"decimals":6}});
    let tx = json!({"slot":10,"blockTime":1000,"transaction":{"signatures":[id],"message":{"accountKeys":[{"pubkey":address}],"instructions":[{"programId":azums_solana::TOKEN_PROGRAM,"parsed":{"type":"transferChecked","info":{"source":sender,"destination":address,"mint":SOL_USDC,"tokenAmount":{"amount":"1000000","decimals":6}}}}]}},"meta":{"err":null,"preTokenBalances":[balance("10")],"postTokenBalances":[balance("1000010")],"innerInstructions":[]}});
    (
        a,
        id,
        tx,
        json!({"slot":10,"confirmationStatus":"finalized","err":null}),
    )
}
#[test]
fn solana_reconciles_parsed_transfers_to_exact_owner_token_deltas() {
    let (a, id, tx, status) = sol();
    let deposits = solana_deposits(&a, &id, &tx, &status).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(deposits[0].amount_raw, "1000000");
    assert_eq!(deposits[0].event_index, "o0");
    let mut bad = tx.clone();
    bad["meta"]["postTokenBalances"][0]["uiTokenAmount"]["amount"] = json!("1000011");
    assert!(solana_deposits(&a, &id, &bad, &status).is_err());
    for key in ["owner", "mint"] {
        let mut bad = tx.clone();
        bad["meta"]["postTokenBalances"][0][key] = json!(native::base58(&[9; 32]));
        assert!(solana_deposits(&a, &id, &bad, &status).is_err());
    }
    let mut bad = tx.clone();
    bad["meta"]["err"] = json!({"InstructionError":[0,"InvalidArgument"]});
    assert!(solana_deposits(&a, &id, &bad, &status).is_err());
    let mut bad = status.clone();
    bad["confirmationStatus"] = json!("confirmed");
    assert!(solana_deposits(&a, &id, &tx, &bad).is_err());
    let mut bad = tx.clone();
    bad["transaction"]["signatures"][0] = json!(native::base58(&[8; 64]));
    assert!(solana_deposits(&a, &id, &bad, &status).is_err());
    let mut bad = a.clone();
    bad.position = 10;
    assert!(solana_deposits(&bad, &id, &tx, &status).is_err());
}
