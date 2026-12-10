//! Isolated financial safety tests. No network, genuine customer keys, provider
//! enrollment, ledger postings or real-money execution occurs in these tests.
use super::*;
use ring::signature::{Ed25519KeyPair, KeyPair};
use secp256k1::SecretKey;
use serde_json::json;

#[track_caller]
fn need<T, E>(value: std::result::Result<T, E>) -> T {
    value.unwrap_or_else(|_| panic!("isolated USDC safety test"))
}
pub(super) fn base_plan() -> BaseUsdcTransfer {
    let key = need(SecretKey::from_byte_array([7; 32]));
    BaseUsdcTransfer {
        sender: ethereum_public_address(&PublicKey::from_secret_key(
            &Secp256k1::signing_only(),
            &key,
        )),
        recipient: format!("0x{}", "11".repeat(20)),
        amount_raw: "1000001".into(),
        nonce: 2,
        gas_price_wei: "10000000".into(),
        gas_limit: 100_000,
        fee_quote: None,
    }
}
fn base_sign(plan: &BaseUsdcTransfer) -> (VerifiedTransaction, String, String, u8) {
    let key = need(SecretKey::from_byte_array([7; 32]));
    let signature = Secp256k1::signing_only()
        .sign_ecdsa_recoverable(Message::from_digest(keccak(&need(plan.unsigned()))), &key);
    let (v, bytes) = signature.serialize_compact();
    let (r, s, v) = (hex(&bytes[..32]), hex(&bytes[32..]), i32::from(v) as u8);
    (need(plan.verify_signature(&r, &s, v)), r, s, v)
}
fn token_account(owner: &str, raw: &str) -> Value {
    json!({"context":{"slot":100},"value":{"owner":azums_solana::TOKEN_PROGRAM,"executable":false,
        "data":{"program":"spl-token","parsed":{"type":"account","info":{"owner":owner,"mint":SOL_USDC,
            "state":"initialized","isNative":false,"tokenAmount":{"amount":raw,"decimals":6}}}}}})
}
fn solana_plan() -> (SolanaUsdcTransfer, Ed25519KeyPair) {
    let key = need(Ed25519KeyPair::from_seed_unchecked(&[7; 32]));
    let owner = base58(key.public_key().as_ref());
    let recipient = base58(&[8; 32]);
    (
        SolanaUsdcTransfer {
            isolated_transport: false,
            asset: SolanaAsset::Usdc,
            source: need(TokenAccount::parse(
                &base58(&[10; 32]),
                &owner,
                &token_account(&owner, "5000001"),
                100,
            )),
            destination: need(TokenAccount::parse(
                &base58(&[11; 32]),
                &recipient,
                &token_account(&recipient, "5000000"),
                100,
            )),
            amount_raw: "1000001".into(),
            recent_blockhash: base58(&[9; 32]),
            last_valid_block_height: 500,
            fee_payer: None,
        },
        key,
    )
}
#[test]
fn solana_pay_wire_requires_the_payer_and_cannot_be_submitted_as_a_verified_transaction() {
    let (plan, key) = solana_plan();
    let bytes = need(plan.unsigned_transaction());
    assert_eq!(bytes[0], 1);
    assert_eq!(&bytes[1..65], &[0; 64]);
    assert_eq!(&bytes[65..69], &[1, 0, 2, 5]);
    assert_eq!(&bytes[69..101], key.public_key().as_ref());
    assert!(plan.verify_signature(&bytes[1..65]).is_err());
    let message = &bytes[65..];
    let signature = key.sign(message);
    let verified = need(plan.verify_signature(signature.as_ref()));
    assert_eq!(&verified.bytes()[65..], message);
}
#[test]
fn exact_six_decimal_amount_and_erc20_wire_vector() {
    let plan = base_plan();
    assert_eq!(
        crate::balances::decimal(&plan.amount_raw, 6)
            .ok()
            .as_deref(),
        Some("1.000001")
    );
    let data = format!(
        "a9059cbb{}{}{}00000000000f4241",
        "00".repeat(12),
        "11".repeat(20),
        "00".repeat(24)
    );
    assert_eq!(hex(&need(plan.calldata())), data);
    // EIP-155 legacy RLP golden vector: contract destination, zero ETH value,
    // 68-byte ERC-20 call, and the Base Sepolia chain (84532).
    assert_eq!(
        hex(&need(plan.unsigned())),
        format!(
            "f86b0283989680830186a094036cbd53842c5426634e7929541ec2318f3dcf7e80b844{data}83014a348080"
        )
    );
    for value in [
        "0",
        "01",
        "1.01",
        "1e6",
        "-1",
        "100000001",
        "18446744073709551616",
    ] {
        let mut bad = plan.clone();
        bad.amount_raw = value.into();
        assert!(bad.unsigned().is_err(), "{value}");
    }
}
#[test]
fn evm_signature_cannot_authorize_a_different_asset_call_amount_nonce_recipient_or_fee() {
    let original = base_plan();
    let (_, r, s, v) = base_sign(&original);
    for change in [0, 1, 2, 3, 4, 5] {
        let mut plan = original.clone();
        match change {
            0 => plan.amount_raw = "1000000".into(),
            1 => plan.nonce += 1,
            2 => plan.recipient = format!("0x{}", "22".repeat(20)),
            3 => plan.gas_limit += 1,
            4 => plan.gas_price_wei = "10000001".into(),
            _ => plan.sender = format!("0x{}", "22".repeat(20)),
        }
        assert!(plan.verify_signature(&r, &s, v).is_err());
    }
    for invalid in [2, 3, 27, 28] {
        assert!(original.verify_signature(&r, &s, invalid).is_err());
    }
    let native = BaseTransfer {
        sender: original.sender,
        recipient: original.recipient,
        wei_raw: "1000001".into(),
        nonce: 2,
        gas_limit: 100_000,
        gas_price_wei: "10000000".into(),
    };
    assert!(native.verify_signature(&r, &s, v).is_err());
}
#[test]
fn evm_rejects_equivalent_high_s_signature_and_zero_scalars() {
    let plan = base_plan();
    let (_, r, s, v) = base_sign(&plan);
    // The alternate (r, n-s, parity^1) recovers the same key, but its high-S
    // representation must not enter the verified-transaction capability.
    let order = need(unhex(
        "fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141",
    ));
    let scalar = need(unhex(&s));
    let mut high = vec![0u8; 32];
    let mut borrow = 0i16;
    for index in (0..32).rev() {
        let value = i16::from(order[index]) - i16::from(scalar[index]) - borrow;
        high[index] = value.rem_euclid(256) as u8;
        borrow = if value < 0 { 1 } else { 0 };
    }
    assert_eq!(borrow, 0);
    assert!(plan.verify_signature(&r, &hex(&high), v ^ 1).is_err());
    assert!(plan.verify_signature(&r, &"00".repeat(32), v).is_err());
    assert!(plan.verify_signature(&"00".repeat(32), &s, v).is_err());
}
#[test]
fn evm_recipient_and_unsigned_limits_fail_before_signing() {
    for recipient in [
        format!("0x{}", "00".repeat(20)),
        BASE_USDC.into(),
        base_plan().sender,
    ] {
        let mut plan = base_plan();
        plan.recipient = recipient;
        assert!(plan.unsigned().is_err());
    }
    let mut plan = base_plan();
    plan.gas_limit = 200_001;
    assert!(plan.unsigned().is_err());
    plan.gas_limit = 100_000;
    plan.gas_price_wei = "1000000000001".into();
    assert!(plan.unsigned().is_err());
}
#[test]
fn solana_checked_transfer_wire_and_signature_bind_exact_customer_intent() {
    let (mut plan, key) = solana_plan();
    let message = need(plan.message());
    assert_eq!(message.len(), 214);
    assert_eq!(&message[..4], &[1, 0, 2, 5]);
    assert_eq!(
        &message[196..],
        &[1, 4, 4, 1, 3, 2, 0, 10, 12, 65, 66, 15, 0, 0, 0, 0, 0, 6]
    );
    let signature = key.sign(&message);
    let signed = need(plan.verify_signature(signature.as_ref()));
    assert_eq!(signed.bytes().len(), 279);
    assert_eq!(signed.id(), base58(signature.as_ref()));
    plan.amount_raw = "1000000".into();
    assert!(plan.verify_signature(signature.as_ref()).is_err());
    plan.amount_raw = "1000001".into();
    plan.destination.address = base58(&[12; 32]);
    assert!(plan.verify_signature(signature.as_ref()).is_err());
    plan.destination.address = base58(&[11; 32]);
    plan.recent_blockhash = base58(&[13; 32]);
    assert!(plan.verify_signature(signature.as_ref()).is_err());
}
#[test]
fn solana_account_proof_rejects_foreign_assets_frozen_delegated_missing_and_stale_accounts() {
    let owner = base58(&[7; 32]);
    let address = base58(&[10; 32]);
    let good = token_account(&owner, "5000001");
    for (path, bad) in [
        ("/value/owner", json!(base58(&[99; 32]))),
        ("/value/executable", json!(true)),
        ("/value/data/parsed/info/mint", json!(base58(&[98; 32]))),
        ("/value/data/parsed/info/owner", json!(base58(&[97; 32]))),
        ("/value/data/parsed/info/state", json!("frozen")),
        ("/value/data/parsed/info/isNative", json!(true)),
        ("/value/data/parsed/info/tokenAmount/decimals", json!(2)),
        (
            "/value/data/parsed/info/tokenAmount/amount",
            json!("05000001"),
        ),
        ("/context/slot", json!(99)),
    ] {
        let mut value = good.clone();
        *need(value.pointer_mut(path).ok_or(())) = bad;
        assert!(
            TokenAccount::parse(&address, &owner, &value, 100).is_err(),
            "{path}"
        );
    }
    for field in ["delegate", "closeAuthority"] {
        let mut value = good.clone();
        value["value"]["data"]["parsed"]["info"][field] = json!(base58(&[96; 32]));
        assert!(TokenAccount::parse(&address, &owner, &value, 100).is_err());
    }
    assert!(
        TokenAccount::parse(
            &address,
            &owner,
            &json!({"context":{"slot":100},"value":null}),
            100
        )
        .is_err()
    );
}
#[test]
fn solana_funds_overflow_and_account_aliasing_fail_before_signing() {
    let (original, _) = solana_plan();
    let mut plan = original.clone();
    plan.source.amount = 1;
    assert!(plan.message().is_err());
    let mut plan = original.clone();
    plan.destination.amount = u64::MAX;
    assert!(plan.message().is_err());
    let mut plan = original.clone();
    plan.destination.address = plan.source.address.clone();
    assert!(plan.message().is_err());
    let mut plan = original.clone();
    plan.destination.owner = plan.source.owner.clone();
    assert!(plan.message().is_err());
    let mut plan = original;
    plan.last_valid_block_height = 0;
    assert!(plan.message().is_err());
}

struct BaseEvidence {
    plan: BaseUsdcTransfer,
    signed: VerifiedTransaction,
    tx: Value,
    receipt: Value,
    block: Value,
    finalized: Value,
}
fn base_evidence() -> BaseEvidence {
    let plan = base_plan();
    let (signed, r, s, v) = base_sign(&plan);
    let hash = format!("0x{}", "22".repeat(32));
    let tx = json!({"hash":signed.id(),"from":plan.sender,"to":BASE_USDC,"type":"0x0","chainId":"0x14a34","nonce":"0x2","gas":"0x186a0","gasPrice":"0x989680","value":"0x0","input":format!("0x{}",hex(&need(plan.calldata()))),"v":format!("0x{:x}",CHAIN*2+35+u64::from(v)),"r":format!("0x{r}"),"s":format!("0x{s}"),"blockNumber":"0x64","blockHash":hash,"transactionIndex":"0x0"});
    let receipt = json!({"transactionHash":signed.id(),"from":plan.sender,"to":BASE_USDC,"status":"0x1","gasUsed":"0xea60","effectiveGasPrice":"0x989680","effectiveGasPrice":"0x989680","blockNumber":"0x64","blockHash":hash,"transactionIndex":"0x0","logs":[{"address":BASE_USDC,"transactionHash":signed.id(),"transactionIndex":"0x0","blockHash":hash,"blockNumber":"0x64","logIndex":"0x0","removed":false,"topics":[format!("0x{}",hex(&keccak(b"Transfer(address,address,uint256)"))),format!("0x{}{}","00".repeat(12),&plan.sender[2..]),format!("0x{}{}","00".repeat(12),&plan.recipient[2..])],"data":format!("0x{:064x}",1_000_001)}]});
    let block = json!({"number":"0x64","hash":hash,"transactions":[signed.id()]});
    let finalized = json!({"number":"0x65","hash":format!("0x{}","33".repeat(32))});
    BaseEvidence {
        plan,
        signed,
        tx,
        receipt,
        block,
        finalized,
    }
}
#[test]
fn base_finalized_observation_requires_original_signature_and_exact_event() {
    let e = base_evidence();
    let proof = need(
        e.plan
            .receipt(&e.signed, &e.tx, &e.receipt, &e.block, &e.finalized),
    )
    .document();
    assert_eq!(proof["amount_raw"], "1000001");
    assert_eq!(proof["decimals"], 6);
    assert_eq!(proof["ledger_credit_created"], false);
    assert_eq!(proof["independent_finality_certified"], false);
    assert_eq!(proof["execution_outcome"], "succeeded");
    assert_eq!(proof["network_fee"]["execution_raw"], "600000000000");
    assert_eq!(proof["network_fee"]["complete"], false);
    assert!(proof["network_fee"]["total_raw"].is_null());
}
#[test]
fn base_failed_finalized_original_has_no_transfer_and_keeps_execution_fee() {
    let mut e = base_evidence();
    e.receipt["status"] = json!("0x0");
    e.receipt["logs"] = json!([]);
    let proof = need(
        e.plan
            .receipt(&e.signed, &e.tx, &e.receipt, &e.block, &e.finalized),
    )
    .document();
    assert_eq!(proof["execution_outcome"], "failed");
    assert_eq!(proof["amount_raw"], "0");
    assert_eq!(proof["transaction_id"], e.signed.id());
    assert_eq!(proof["network_fee"]["execution_raw"], "600000000000");
    assert_eq!(proof["network_fee"]["complete"], false);
    for (field, bad) in [
        ("status", json!("0x2")),
        ("status", Value::Null),
        ("gasUsed", json!("0x0")),
        ("effectiveGasPrice", json!("0x0")),
        ("effectiveGasPrice", Value::Null),
    ] {
        let mut receipt = e.receipt.clone();
        receipt[field] = bad;
        assert!(
            e.plan
                .receipt(&e.signed, &e.tx, &receipt, &e.block, &e.finalized)
                .is_err(),
            "{field}"
        );
    }
    let mut tx = e.tx.clone();
    tx["nonce"] = json!("0x3");
    assert!(
        e.plan
            .receipt(&e.signed, &tx, &e.receipt, &e.block, &e.finalized)
            .is_err()
    );
    e.finalized["number"] = json!("0x63");
    assert!(
        e.plan
            .receipt(&e.signed, &e.tx, &e.receipt, &e.block, &e.finalized)
            .is_err()
    );
}
#[test]
fn base_receipt_rejects_partial_payment_false_success_forged_events_and_duplicate_credit_evidence()
{
    let e = base_evidence();
    for (path, bad) in [
        ("/status", json!("0x0")),
        ("/status", Value::Null),
        ("/logs/0/data", json!(format!("0x{:064x}", 1_000_000))),
        ("/logs/0/address", json!(format!("0x{}", "44".repeat(20)))),
        ("/logs/0/topics/2", json!(format!("0x{}", "55".repeat(32)))),
        ("/logs/0/removed", json!(true)),
        ("/logs/0/removed", Value::Null),
        (
            "/logs/0/transactionHash",
            json!(format!("0x{}", "66".repeat(32))),
        ),
        ("/gasUsed", json!("0x186a1")),
        ("/transactionIndex", json!("0x1")),
    ] {
        let mut receipt = e.receipt.clone();
        *need(receipt.pointer_mut(path).ok_or(())) = bad;
        assert!(
            e.plan
                .receipt(&e.signed, &e.tx, &receipt, &e.block, &e.finalized)
                .is_err(),
            "{path}"
        );
    }
    let mut duplicate = e.receipt.clone();
    let log = duplicate["logs"][0].clone();
    need(duplicate["logs"].as_array_mut().ok_or(())).push(log);
    assert!(
        e.plan
            .receipt(&e.signed, &e.tx, &duplicate, &e.block, &e.finalized)
            .is_err()
    );
    duplicate["logs"][1]["logIndex"] = json!("0x1");
    assert!(
        e.plan
            .receipt(&e.signed, &e.tx, &duplicate, &e.block, &e.finalized)
            .is_err()
    );
    let mut block = e.block.clone();
    block["transactions"] = json!([e.signed.id(), e.signed.id()]);
    assert!(
        e.plan
            .receipt(&e.signed, &e.tx, &e.receipt, &block, &e.finalized)
            .is_err()
    );
}
#[test]
fn base_receipt_cannot_substitute_nonce_chain_transaction_or_unfinalized_block() {
    let e = base_evidence();
    for (path, bad) in [
        ("/chainId", json!("0x2105")),
        ("/nonce", json!("0x3")),
        ("/value", json!("0x1")),
        ("/input", json!("0x")),
        ("/v", json!("0x1b")),
        ("/r", json!("0x0")),
        ("/blockHash", json!(format!("0x{}", "88".repeat(32)))),
    ] {
        let mut tx = e.tx.clone();
        *need(tx.pointer_mut(path).ok_or(())) = bad;
        assert!(
            e.plan
                .receipt(&e.signed, &tx, &e.receipt, &e.block, &e.finalized)
                .is_err(),
            "{path}"
        );
    }
    let mut finalized = e.finalized.clone();
    finalized["number"] = json!("0x63");
    assert!(
        e.plan
            .receipt(&e.signed, &e.tx, &e.receipt, &e.block, &finalized)
            .is_err()
    );
    finalized["number"] = json!("0x64");
    assert!(
        e.plan
            .receipt(&e.signed, &e.tx, &e.receipt, &e.block, &finalized)
            .is_err()
    );
}

fn token_balance(index: u64, owner: &str, raw: &str) -> Value {
    json!({"accountIndex":index,"owner":owner,"mint":SOL_USDC,"programId":azums_solana::TOKEN_PROGRAM,"uiTokenAmount":{"amount":raw,"decimals":6}})
}
struct SolanaEvidence {
    plan: SolanaUsdcTransfer,
    signed: VerifiedTransaction,
    status: Value,
    transaction: Value,
}

#[cfg(feature = "local-lab")]
#[test]
fn local_usdt_uses_the_same_exact_signature_receipt_and_failed_outcome_rules() {
    let mut e = solana_evidence();
    e.plan.asset = SolanaAsset::LocalUsdt;
    let key = need(Ed25519KeyPair::from_seed_unchecked(&[7; 32]));
    let signature = key.sign(&need(e.plan.message()));
    e.signed = need(e.plan.verify_signature(signature.as_ref()));
    assert!(e.signed.is_local_only());
    e.transaction["transaction"] = json!([e.signed.encoded(), "base64"]);
    for name in ["preTokenBalances", "postTokenBalances"] {
        for balance in need(
            e.transaction["meta"][name]
                .as_array_mut()
                .ok_or("isolated balances"),
        ) {
            balance["mint"] = json!(SolanaAsset::LocalUsdt.mint());
        }
    }
    let result = need(e.plan.receipt(&e.signed, &e.status, &e.transaction, 102)).document();
    assert_eq!(result["asset"], "TEST_USDT");
    assert_eq!(result["amount_raw"], "1000001");
    assert_eq!(result["decimals"], 6);
    e.plan.asset = SolanaAsset::Usdc;
    assert!(e.plan.verify_signature(signature.as_ref()).is_err());
    e.plan.asset = SolanaAsset::LocalUsdt;
    let mut wrong = e.transaction.clone();
    wrong["meta"]["preTokenBalances"][0]["mint"] = json!(SOL_USDC);
    assert!(e.plan.receipt(&e.signed, &e.status, &wrong, 102).is_err());
    let error = json!({"InstructionError":[0,{"Custom":1}]});
    e.transaction["meta"]["err"] = error.clone();
    e.status["value"][0]["err"] = error;
    e.transaction["meta"]["postTokenBalances"] = e.transaction["meta"]["preTokenBalances"].clone();
    let failed = need(e.plan.receipt(&e.signed, &e.status, &e.transaction, 102)).document();
    assert_eq!(failed["execution_outcome"], "failed");
    assert_eq!(failed["amount_raw"], "0");
    assert_eq!(failed["network_fee"]["total_raw"], "5000");
}
fn solana_evidence() -> SolanaEvidence {
    let (plan, key) = solana_plan();
    let sig = key.sign(&need(plan.message()));
    let signed = need(plan.verify_signature(sig.as_ref()));
    let status = json!({"context":{"slot":102},"value":[{"slot":101,"confirmationStatus":"finalized","confirmations":null,"err":null}]});
    let transaction = json!({"slot":101,"version":"legacy","transaction":[signed.encoded(),"base64"],"meta":{"err":null,"fee":5000,"loadedAddresses":{"writable":[],"readonly":[]},"preBalances":[10000000,2039280,2039280,1461600,1],"postBalances":[9995000,2039280,2039280,1461600,1],"preTokenBalances":[token_balance(1,&plan.source.owner,"5000001"),token_balance(2,&plan.destination.owner,"5000000")],"postTokenBalances":[token_balance(1,&plan.source.owner,"4000000"),token_balance(2,&plan.destination.owner,"6000001")]}});
    SolanaEvidence {
        plan,
        signed,
        status,
        transaction,
    }
}
#[test]
fn solana_receipt_observes_exact_signed_bytes_finality_and_both_token_deltas() {
    let e = solana_evidence();
    let proof = need(e.plan.receipt(&e.signed, &e.status, &e.transaction, 102)).document();
    assert_eq!(proof["amount_raw"], "1000001");
    assert_eq!(proof["ledger_credit_created"], false);
    assert_eq!(proof["transaction_id"], e.signed.id());
    assert_eq!(proof["execution_outcome"], "succeeded");
    assert_eq!(
        proof["network_fee"],
        json!({"unit":"lamports","execution_raw":"5000","total_raw":"5000","complete":true})
    );
}
#[test]
fn solana_failed_finalized_original_requires_consistent_error_and_zero_token_effects() {
    let mut e = solana_evidence();
    let error = json!({"InstructionError":[0,{"Custom":1}]});
    e.status["value"][0]["err"] = error.clone();
    e.transaction["meta"]["err"] = error;
    // Contradictory token effects cannot be released as a failed payment.
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &e.transaction, 102)
            .is_err()
    );
    e.transaction["meta"]["postTokenBalances"] = e.transaction["meta"]["preTokenBalances"].clone();
    let proof = need(e.plan.receipt(&e.signed, &e.status, &e.transaction, 102)).document();
    assert_eq!(proof["execution_outcome"], "failed");
    assert_eq!(proof["amount_raw"], "0");
    assert_eq!(proof["network_fee"]["total_raw"], "5000");
    for error in [
        Value::Null,
        json!(false),
        json!(42),
        json!({"InstructionError":[0,{"Custom":2}]}),
    ] {
        let mut status = e.status.clone();
        status["value"][0]["err"] = error;
        assert!(
            e.plan
                .receipt(&e.signed, &status, &e.transaction, 102)
                .is_err()
        );
    }
    let mut transaction = e.transaction.clone();
    transaction["meta"]["postBalances"][0] = json!(10000000);
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &transaction, 102)
            .is_err()
    );
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &e.transaction, 100)
            .is_err()
    );
}
#[test]
fn solana_receipt_rejects_failed_missing_partial_foreign_and_duplicate_balance_evidence() {
    let e = solana_evidence();
    for (path, bad) in [
        ("/meta/err", json!({"InstructionError":[0,1]})),
        (
            "/meta/postTokenBalances/1/uiTokenAmount/amount",
            json!("6000000"),
        ),
        (
            "/meta/postTokenBalances/0/uiTokenAmount/amount",
            json!("4000001"),
        ),
        ("/meta/postTokenBalances/1/owner", json!(base58(&[77; 32]))),
        ("/meta/postTokenBalances/1/mint", json!(base58(&[78; 32]))),
        ("/meta/postTokenBalances/1/accountIndex", json!(1)),
        ("/meta/postTokenBalances/1/uiTokenAmount/decimals", json!(2)),
        (
            "/meta/postTokenBalances/1/programId",
            json!(base58(&[79; 32])),
        ),
        ("/meta/postBalances/1", json!(2039279)),
        ("/meta/loadedAddresses/writable", json!([base58(&[80; 32])])),
        ("/version", json!(0)),
        ("/slot", json!(99)),
    ] {
        let mut transaction = e.transaction.clone();
        *need(transaction.pointer_mut(path).ok_or(())) = bad;
        assert!(
            e.plan
                .receipt(&e.signed, &e.status, &transaction, 102)
                .is_err(),
            "{path}"
        );
    }
    let mut transaction = e.transaction.clone();
    need(transaction["meta"].as_object_mut().ok_or(())).remove("err");
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &transaction, 102)
            .is_err()
    );
    transaction = e.transaction.clone();
    let dup = transaction["meta"]["postTokenBalances"][1].clone();
    need(
        transaction["meta"]["postTokenBalances"]
            .as_array_mut()
            .ok_or(()),
    )
    .push(dup);
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &transaction, 102)
            .is_err()
    );
}
#[test]
fn solana_receipt_rejects_unfinalized_or_substituted_transaction_and_signature_status() {
    let e = solana_evidence();
    for (path, bad) in [
        ("/value/0/confirmationStatus", json!("confirmed")),
        ("/value/0/confirmations", json!(1)),
        ("/value/0/slot", json!(102)),
        ("/value/0/err", json!("failed")),
    ] {
        let mut status = e.status.clone();
        *need(status.pointer_mut(path).ok_or(())) = bad;
        assert!(
            e.plan
                .receipt(&e.signed, &status, &e.transaction, 102)
                .is_err()
        );
    }
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &e.transaction, 100)
            .is_err()
    );
    let mut transaction = e.transaction.clone();
    let mut bytes = e.signed.bytes().to_vec();
    bytes[200] ^= 1;
    transaction["transaction"][0] = json!(BASE64.encode(&bytes));
    assert!(
        e.plan
            .receipt(&e.signed, &e.status, &transaction, 102)
            .is_err()
    );
}

#[test]
fn sponsored_solana_requires_both_exact_signatures_without_moving_customer_authority() {
    let (legacy, customer) = solana_plan();
    let old_json = need(serde_json::to_string(&legacy));
    assert!(!old_json.contains("fee_payer"));
    let restored: SolanaUsdcTransfer = need(serde_json::from_str(&old_json));
    assert_eq!(need(legacy.message()), need(restored.message()));
    let company = need(Ed25519KeyPair::from_seed_unchecked(&[81; 32]));
    let payer = base58(company.public_key().as_ref());
    let plan = need(legacy.clone().with_fee_payer(&payer));
    assert!(
        plan.unsigned_transaction().is_err(),
        "public checkout cannot allocate company fees"
    );
    let message = need(plan.message());
    assert_eq!(&message[..4], &[2, 1, 2, 6]);
    let keys = [
        &payer,
        &legacy.source.owner,
        &legacy.source.address,
        &legacy.destination.address,
        SOL_USDC,
        azums_solana::TOKEN_PROGRAM,
    ];
    for (index, key) in keys.iter().enumerate() {
        assert_eq!(
            &message[4 + index * 32..4 + (index + 1) * 32],
            &need(solana_public(key))
        );
    }
    let instruction = 4 + 6 * 32 + 32;
    assert_eq!(
        &message[instruction..instruction + 9],
        &[1, 5, 4, 2, 4, 3, 1, 10, 12]
    );
    let customer_signature = customer.sign(&message);
    let fee_signature = company.sign(&message);
    need(plan.verify_customer_signature(customer_signature.as_ref()));
    assert!(plan.verify_signature(customer_signature.as_ref()).is_err());
    assert!(
        plan.verify_sponsored_signatures(customer_signature.as_ref(), &[0; 64])
            .is_err()
    );
    assert!(
        plan.verify_sponsored_signatures(fee_signature.as_ref(), customer_signature.as_ref())
            .is_err()
    );
    let original =
        need(plan.verify_sponsored_signatures(customer_signature.as_ref(), fee_signature.as_ref()));
    assert_eq!(original.id(), base58(fee_signature.as_ref()));
    assert_eq!(original.bytes()[0], 2);
    assert_eq!(&original.bytes()[1..65], fee_signature.as_ref());
    assert_eq!(&original.bytes()[65..129], customer_signature.as_ref());
    assert_eq!(&original.bytes()[129..], message);
    assert!(plan.clone().with_fee_payer(&base58(&[90; 32])).is_err());
    for account in [
        &legacy.source.owner,
        &legacy.source.address,
        &legacy.destination.address,
        SOL_USDC,
        azums_solana::TOKEN_PROGRAM,
    ] {
        assert!(legacy.clone().with_fee_payer(account).is_err());
    }
    let mut changed = plan.clone();
    changed.amount_raw = "1000002".into();
    assert!(
        changed
            .verify_sponsored_signatures(customer_signature.as_ref(), fee_signature.as_ref())
            .is_err()
    );
    let mut changed = plan;
    changed.recent_blockhash = base58(&[90; 32]);
    assert!(
        changed
            .verify_sponsored_signatures(customer_signature.as_ref(), fee_signature.as_ref())
            .is_err()
    );
}
#[test]
fn sponsored_solana_receipts_require_fee_payer_only_native_debit_and_exact_token_effects() {
    let (legacy, customer) = solana_plan();
    let company = need(Ed25519KeyPair::from_seed_unchecked(&[81; 32]));
    let payer = base58(company.public_key().as_ref());
    let plan = need(legacy.with_fee_payer(&payer));
    let message = need(plan.message());
    let original = need(plan.verify_sponsored_signatures(
        customer.sign(&message).as_ref(),
        company.sign(&message).as_ref(),
    ));
    let status = json!({"context":{"slot":102},"value":[{"slot":101,"confirmationStatus":"finalized","confirmations":null,"err":null}]});
    let mut observed = json!({"slot":101,"version":"legacy","transaction":[original.encoded(),"base64"],"meta":{"err":null,"fee":10000,"loadedAddresses":{"writable":[],"readonly":[]},"preBalances":[10000000,0,2039280,2039280,1461600,1],"postBalances":[9990000,0,2039280,2039280,1461600,1],"preTokenBalances":[token_balance(2,&plan.source.owner,"5000001"),token_balance(3,&plan.destination.owner,"5000000")],"postTokenBalances":[token_balance(2,&plan.source.owner,"4000000"),token_balance(3,&plan.destination.owner,"6000001")]}});
    let proof = need(plan.receipt(&original, &status, &observed, 102)).document();
    assert_eq!(proof["amount_raw"], "1000001");
    assert_eq!(proof["network_fee"]["fee_payer"], payer);
    assert_eq!(proof["network_fee"]["sponsored"], true);
    assert_eq!(proof["network_fee"]["total_raw"], "10000");
    let mut wrong = observed.clone();
    wrong["meta"]["postBalances"][1] = json!(1);
    assert!(plan.receipt(&original, &status, &wrong, 102).is_err());
    let mut wrong = observed.clone();
    wrong["meta"]["postBalances"][0] = json!(9995000);
    assert!(plan.receipt(&original, &status, &wrong, 102).is_err());
    let mut wrong = observed.clone();
    wrong["meta"]["postTokenBalances"][0]["accountIndex"] = json!(1);
    assert!(plan.receipt(&original, &status, &wrong, 102).is_err());
    let mut failed = status.clone();
    let error = json!({"InstructionError":[0,{"Custom":1}]});
    failed["value"][0]["err"] = error.clone();
    observed["meta"]["err"] = error;
    observed["meta"]["postTokenBalances"] = observed["meta"]["preTokenBalances"].clone();
    let proof = need(plan.receipt(&original, &failed, &observed, 102)).document();
    assert_eq!(proof["execution_outcome"], "failed");
    assert_eq!(proof["amount_raw"], "0");
    assert_eq!(proof["network_fee"]["total_raw"], "10000");
}
