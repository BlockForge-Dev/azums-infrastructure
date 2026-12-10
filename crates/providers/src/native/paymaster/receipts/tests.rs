use super::*;
fn need<T>(value: Result<T>) -> T {
    value.unwrap_or_else(|e| panic!("isolated bundled operation: {e}"))
}
fn addr_topic(value: &str) -> String {
    format!("0x{}", hex(&need(address(value))))
}
fn sign(op: SponsoredUsdcOperation) -> VerifiedUserOperation {
    let (r, s, v) = super::super::tests::sign(&op);
    need(op.verify_signature(&r, &s, v))
}
// Independent forward ABI encoding. Production parses the provided byte
// inventory; it cannot call this helper or construct synthetic provider state.
fn tuple(s: &VerifiedUserOperation) -> Vec<u8> {
    let op = &s.operation;
    let f = need(op.fees.values());
    let mut out = [
        need(address(&op.account)),
        uint(need(exact(&op.nonce, u64::MAX, true))),
        uint(0),
        uint(0),
        packed(f[1], f[0]),
        uint(f[2]),
        packed(f[4], f[3]),
        uint(0),
        uint(0),
    ]
    .concat();
    for (slot, data) in [
        (2, vec![]),
        (3, need(op.calldata())),
        (7, need(op.paymaster_bytes())),
        (8, s.signature.clone()),
    ] {
        let at = out.len();
        out[32 * slot..32 * (slot + 1)].copy_from_slice(&uint(at as u64));
        out.extend(uint(data.len() as u64));
        out.extend(&data);
        out.resize(out.len() + ((32 - data.len() % 32) % 32), 0);
    }
    out
}
fn encode(operations: &[VerifiedUserOperation]) -> String {
    let tuples: Vec<_> = operations.iter().map(tuple).collect();
    let mut out = keccak(
        b"handleOps((address,uint256,bytes,bytes,bytes32,uint256,bytes32,bytes,bytes)[],address)",
    )[..4]
        .to_vec();
    out.extend(uint(64));
    out.extend(need(address(&format!("0x{}", "88".repeat(20)))));
    out.extend(uint(tuples.len() as u64));
    let mut at = tuples.len() * 32;
    for t in &tuples {
        out.extend(uint(at as u64));
        at += t.len();
    }
    for t in tuples {
        out.extend(t);
    }
    format!("0x{}", hex(&out))
}
fn log(contract: &str, t: Vec<String>, data: String, n: usize) -> Value {
    json!({"address":contract,"topics":t,"data":data,"transactionHash":format!("0x{}","aa".repeat(32)),"blockHash":format!("0x{}","bb".repeat(32)),"blockNumber":"0xc8","transactionIndex":"0x0","logIndex":format!("0x{:x}",100+n),"removed":false})
}
fn token(op: &SponsoredUsdcOperation, n: usize) -> Value {
    log(
        crate::balances::BASE_USDC,
        vec![
            event("Transfer(address,address,uint256)"),
            addr_topic(&op.account),
            addr_topic(&op.recipient),
        ],
        format!(
            "0x{}",
            hex(&uint(need(exact(&op.amount_raw, 100_000_000, false))))
        ),
        n,
    )
}
fn outcome(op: &VerifiedUserOperation, succeeded: bool, n: usize) -> Value {
    log(
        ENTRY_POINT,
        vec![
            event("UserOperationEvent(bytes32,address,address,uint256,bool,uint256,uint256)"),
            op.hash(),
            addr_topic(&op.operation.account),
            addr_topic(&op.operation.paymaster),
        ],
        format!(
            "0x{}",
            hex(&[
                uint(need(exact(&op.operation.nonce, u64::MAX, true))),
                uint(u64::from(succeeded)),
                uint(150_000_000_000),
                uint(100_000)
            ]
            .concat())
        ),
        n,
    )
}
fn renumber(logs: &mut [Value]) {
    for (n, l) in logs.iter_mut().enumerate() {
        l["logIndex"] = json!(format!("0x{:x}", 100 + n));
    }
}
fn fixture(success: bool) -> (RetainedUserOperation, Evidence) {
    let (code, owned, original) = account::tests::signed_fixture();
    let mut first = original.operation.clone();
    first.nonce = "9007199254740992".into();
    first.amount_raw = "2".into();
    let mut last = original.operation.clone();
    last.nonce = "9007199254740994".into();
    last.amount_raw = "3".into();
    let operations = vec![sign(first), sign(original.operation.clone()), sign(last)];
    let mut logs = vec![
        log(
            ENTRY_POINT,
            vec![event("BeforeExecution()")],
            "0x".into(),
            0,
        ),
        token(&operations[0].operation, 1),
        outcome(&operations[0], true, 2),
    ];
    if success {
        logs.push(token(&original.operation, 3));
    }
    logs.push(outcome(&original, success, logs.len()));
    logs.push(token(&operations[2].operation, logs.len()));
    logs.push(outcome(&operations[2], true, logs.len()));
    let hash = format!("0x{}", "aa".repeat(32));
    let bh = format!("0x{}", "bb".repeat(32));
    let receipt = json!({"transactionHash":hash,"from":format!("0x{}","99".repeat(20)),"to":ENTRY_POINT,"blockHash":bh,"blockNumber":"0xc8","transactionIndex":"0x0","status":"0x1","logs":logs});
    let summary = json!({"userOpHash":original.hash(),"entryPoint":ENTRY_POINT,"sender":original.operation.account,"nonce":"0x20000000000001","paymaster":original.operation.paymaster,"actualGasCost":format!("0x{:x}",150_000_000_000u64),"actualGasUsed":"0x186a0","success":success,"receipt":receipt});
    let tx = json!({"hash":hash,"from":format!("0x{}","99".repeat(20)),"to":ENTRY_POINT,"blockHash":bh,"blockNumber":"0xc8","transactionIndex":"0x0","value":"0x0","chainId":"0x14a34","input":encode(&operations)});
    let block = json!({"hash":bh,"number":"0xc8","baseFeePerGas":"0x7a120","transactions":[hash]});
    (
        need(RetainedUserOperation::capture(
            &code, &owned, &original, 1100,
        )),
        Evidence {
            summary,
            transaction: tx,
            receipt,
            block: block.clone(),
            block_after: block,
            finalized: json!({"number":"0xc9","hash":format!("0x{}","cc".repeat(32))}),
            inclusion_code: json!("0x6004"),
        },
    )
}
#[test]
fn exact_middle_operation_and_its_paymaster_charge_are_separate_from_the_bundle() {
    let (original, e) = fixture(true);
    let doc = need(observe(&original, e)).document();
    assert_eq!(doc["amount_raw"], "1000001");
    assert_eq!(doc["nonce"], "9007199254740993");
    assert_eq!(doc["execution_outcome"], "succeeded");
    assert_eq!(doc["transfer_log_index"], "103");
    assert_eq!(doc["actual_paymaster_cost_wei"], "150000000000");
    assert_ne!(doc["user_operation_hash"], doc["bundle_transaction_id"]);
    for flag in [
        "provider_invoice_verified",
        "network_fee_complete",
        "financial_admission_verified",
        "ledger_credit_created",
        "billing_operation_created",
        "fresh_owner_state",
    ] {
        assert_eq!(doc[flag], false);
    }
    assert_eq!(doc["entry_point_paymaster_charge_verified"], true);
    assert!(!doc.to_string().contains("aabbcc"));
}
#[test]
fn failed_operation_retains_actual_gas_without_counting_successful_same_account_neighbors() {
    let (original, e) = fixture(false);
    let doc = need(observe(&original, e)).document();
    assert_eq!(doc["amount_raw"], "0");
    assert_eq!(doc["execution_outcome"], "failed");
    assert!(doc["transfer_log_index"].is_null());
    assert_eq!(doc["actual_paymaster_cost_wei"], "150000000000");
    for success in [true, false] {
        let (original, mut e) = fixture(success);
        let logs = e.receipt["logs"]
            .as_array_mut()
            .unwrap_or_else(|| panic!("isolated logs"));
        if success {
            logs.remove(3);
        } else {
            logs.insert(3, token(&original.signed.operation, 3));
        }
        renumber(logs);
        assert!(observe(&original, e).is_err());
    }
}
#[test]
fn two_operations_share_a_bundle_without_sharing_financial_effect_identity() {
    let (_, mut first_e) = fixture(true);
    let (middle, middle_e) = fixture(true);
    let mut op = middle.signed.operation.clone();
    op.nonce = "9007199254740992".into();
    op.amount_raw = "2".into();
    let (code, owned, first) = account::tests::signed_fixture_for(op);
    let first = need(RetainedUserOperation::capture(&code, &owned, &first, 1100));
    first_e.summary["userOpHash"] = json!(first.hash());
    first_e.summary["nonce"] = json!("0x20000000000000");
    let a = need(observe(&first, first_e)).document();
    let b = need(observe(&middle, middle_e)).document();
    assert_eq!(a["bundle_transaction_id"], b["bundle_transaction_id"]);
    assert_ne!(a["user_operation_hash"], b["user_operation_hash"]);
    assert_ne!(a["transfer_log_index"], b["transfer_log_index"]);
    assert_eq!(a["amount_raw"], "2");
    assert_eq!(b["amount_raw"], "1000001");
}
#[test]
fn changed_summary_chain_code_block_logs_and_original_call_are_rejected() {
    for n in 0..25 {
        let (original, mut e) = fixture(true);
        match n {
            0 => e.summary["userOpHash"] = json!(format!("0x{}", "77".repeat(32))),
            1 => e.summary["entryPoint"] = json!(original.signed.operation.account),
            2 => e.summary["sender"] = json!(original.signed.operation.recipient),
            3 => e.summary["nonce"] = json!("0x20000000000002"),
            4 => e.summary["success"] = json!(false),
            5 => e.summary["actualGasCost"] = json!("0x1"),
            6 => e.transaction["chainId"] = json!("0x1"),
            7 => e.transaction["to"] = json!(crate::balances::BASE_USDC),
            8 => e.transaction["value"] = json!("0x1"),
            9 => e.receipt["status"] = json!("0x0"),
            10 => e.finalized["number"] = json!("0xc7"),
            11 => e.finalized = json!({"number":"0xc8","hash":format!("0x{}","cc".repeat(32))}),
            12 => e.block_after["hash"] = json!(format!("0x{}", "cc".repeat(32))),
            13 => e.block["transactions"] = json!([]),
            14 => e.inclusion_code = json!("0x6005"),
            15 => e.receipt["logs"][3]["removed"] = json!(true),
            16 => e.receipt["logs"][3]["logIndex"] = e.receipt["logs"][2]["logIndex"].clone(),
            17 => {
                e.receipt["logs"][3]["topics"][2] =
                    json!(addr_topic(&original.signed.operation.owner))
            }
            18 => e.receipt["logs"][3]["data"] = json!(format!("0x{}", hex(&uint(1000002)))),
            19 => {
                e.receipt["logs"][4]["topics"][3] =
                    json!(addr_topic(&original.signed.operation.owner))
            }
            20 => {
                e.receipt["logs"][4]["data"] = json!(format!(
                    "0x{}",
                    hex(&[uint(0), uint(1), uint(150_000_000_000), uint(100000)].concat())
                ))
            }
            21 => e.receipt["logs"][4]["address"] = json!(original.signed.operation.account),
            22 => e.summary["actualGasUsed"] = json!("0x0"),
            23 => {
                e.transaction["input"] = json!(format!(
                    "{}00",
                    text(&e.transaction, "input").unwrap_or_default()
                ))
            }
            _ => e.receipt["logs"][3]["blockHash"] = json!(format!("0x{}", "cc".repeat(32))),
        }
        assert!(observe(&original, e).is_err(), "mismatch case {n}");
    }
}
#[test]
fn missing_repeated_and_out_of_order_operation_boundaries_fail_closed() {
    for n in 0..6 {
        let (original, mut e) = fixture(true);
        let logs = e.receipt["logs"]
            .as_array_mut()
            .unwrap_or_else(|| panic!("isolated logs"));
        match n {
            0 => {
                logs.remove(0);
            }
            1 => logs.insert(3, logs[0].clone()),
            2 => logs.insert(4, logs[3].clone()),
            3 => logs.push(logs[4].clone()),
            4 => logs.swap(2, 4),
            _ => {
                logs.remove(6);
            }
        }
        renumber(logs);
        assert!(observe(&original, e).is_err(), "boundary case {n}");
    }
}
#[test]
fn canonical_bundle_parser_rejects_overlap_overflow_truncation_and_signature_changes() {
    let (original, e) = fixture(true);
    let raw = need(unhex(text(&e.transaction, "input").unwrap_or_default()));
    for n in 0..7 {
        let mut bytes = raw.clone();
        match n {
            0 => bytes[4..36].copy_from_slice(&uint(32)),
            1 => bytes[68..100].copy_from_slice(&uint(101)),
            2 => bytes[100..132].copy_from_slice(&uint(u64::MAX)),
            3 => bytes[132..164].copy_from_slice(&uint(96)),
            4 => bytes.push(0),
            5 => bytes[0] ^= 1,
            _ => {
                let marker = &original.signed.signature;
                let at = bytes
                    .windows(marker.len())
                    .position(|v| v == marker)
                    .unwrap_or_else(|| panic!("isolated signature"));
                bytes[at + 10] ^= 1;
            }
        }
        assert!(
            bundle::decode(&format!("0x{}", hex(&bytes)), &original.signed).is_err(),
            "ABI case {n}"
        );
    }
    for len in (0..raw.len()).step_by(31) {
        assert!(bundle::decode(&format!("0x{}", hex(&raw[..len])), &original.signed).is_err());
    }
    for input in [
        "0x".into(),
        "0x0".into(),
        "aa".into(),
        format!("0x{}", "aa".repeat(131073)),
    ] {
        assert!(bundle::decode(&input, &original.signed).is_err());
    }
}

#[test]
fn exhausted_prefund_is_a_failed_original_with_the_exact_retained_paymaster_charge() {
    for invalid in [false, true] {
        let (original, mut e) = fixture(false);
        let op = &original.signed.operation;
        let maximum = need(exact(&need(op.fees.prefund_wei()), u64::MAX, false));
        let logs = e.receipt["logs"]
            .as_array_mut()
            .unwrap_or_else(|| panic!("isolated logs"));
        logs[3]["data"] = json!(format!(
            "0x{}",
            hex(&[
                uint(need(exact(&op.nonce, u64::MAX, true))),
                uint(0),
                uint(maximum),
                uint(500000)
            ]
            .concat())
        ));
        let failure = log(
            ENTRY_POINT,
            vec![
                event("UserOperationPrefundTooLow(bytes32,address,uint256)"),
                if invalid {
                    format!("0x{}", "77".repeat(32))
                } else {
                    original.hash()
                },
                addr_topic(&op.account),
            ],
            format!("0x{}", hex(&uint(need(exact(&op.nonce, u64::MAX, true))))),
            3,
        );
        logs.insert(3, failure);
        renumber(logs);
        e.summary["actualGasCost"] = json!(format!("0x{maximum:x}"));
        e.summary["actualGasUsed"] = json!("0x7a120");
        let observed = observe(&original, e);
        if invalid {
            assert!(observed.is_err());
        } else {
            let doc = need(observed).document();
            assert_eq!(doc["amount_raw"], "0");
            assert_eq!(doc["actual_paymaster_cost_wei"], maximum.to_string());
            assert_eq!(doc["entry_point_cost_capped_to_prefund"], true);
        }
    }
}
