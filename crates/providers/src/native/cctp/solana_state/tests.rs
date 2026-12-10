//! Synthetic account vectors; these never represent an accepted hosted route.
use super::*;
use crate::native::cctp::tests::need;

fn encoded(owner: &str, executable: bool, bytes: &[u8]) -> Value {
    json!({"owner":owner,"executable":executable,"data":[BASE64.encode(bytes),"base64"]})
}
fn state_bytes() -> Vec<u8> {
    let mut raw = sha2::Sha256::digest(b"account:MessageTransmitter")[..8].to_vec();
    raw.extend([31; 32]); // owner
    raw.extend([0; 32]); // pending owner
    raw.extend([32; 32]); // manager
    raw.extend([33; 32]); // pauser
    raw.push(0);
    raw.extend(5u32.to_le_bytes());
    raw.extend(1u32.to_le_bytes());
    raw.extend(2u32.to_le_bytes());
    raw.extend(2u32.to_le_bytes());
    for n in [35, 36] {
        raw.extend([0; 12]);
        raw.extend([n; 20]);
    }
    raw.extend(8192u64.to_le_bytes());
    raw
}
fn fixture() -> (Value, String) {
    let data = need(
        Pubkey::try_find_program_address(
            &[need(pubkey(SOL_TRANSMITTER)).as_ref()],
            &need(pubkey(LOADER)),
        )
        .ok_or("test PDA"),
    )
    .0
    .to_string();
    let mut program = 2u32.to_le_bytes().to_vec();
    program.extend(need(solana_public(&data)));
    let mut code = 3u32.to_le_bytes().to_vec();
    code.extend(99u64.to_le_bytes());
    code.push(1);
    code.extend([37; 32]);
    code.extend(b"\x7fELFisolated-test-program");
    let response = json!({"context":{"slot":100},"value":[encoded(LOADER,true,&program),encoded(LOADER,false,&code),encoded(SOL_TRANSMITTER,false,&state_bytes())]});
    (response, data)
}
#[test]
fn canonical_pd_as_program_data_and_borsh_attesters_bind_one_finalized_snapshot() {
    let (response, data) = fixture();
    let result = need(snapshot(&response, &data, 99, 1000));
    assert_eq!(result.network, Network::SolanaDevnet);
    assert_eq!(result.threshold, 2);
    assert_eq!(result.version, 1);
    assert_eq!(result.keys.len(), 2);
    assert_eq!(result.evidence["slot"], 100);
    assert_eq!(result.evidence["independent_finality_certified"], false);
    assert_ne!(need(state_address()), SOL_TRANSMITTER);
    assert!(!need(pubkey(&need(state_address()))).is_on_curve());
    assert!(snapshot(&response, &data, 101, 1000).is_err());
    assert!(snapshot(&response, SOL_MESSENGER, 99, 1000).is_err());
}
#[test]
fn account_substitution_wrong_owner_stale_slot_and_program_changes_are_rejected() {
    let (original, data) = fixture();
    for (pointer, value) in [
        ("/context/slot", json!(99)),
        ("/value/0/owner", json!(SOL_TRANSMITTER)),
        ("/value/0/executable", json!(false)),
        ("/value/1/owner", json!(SOL_TRANSMITTER)),
        ("/value/1/executable", json!(true)),
        ("/value/2/owner", json!(SOL_MESSENGER)),
        ("/value/2/executable", json!(true)),
        ("/value/2/data/1", json!("base64+zstd")),
        ("/value/2", Value::Null),
    ] {
        let mut response = original.clone();
        *need(response.pointer_mut(pointer).ok_or("test pointer")) = value;
        assert!(snapshot(&response, &data, 100, 1000).is_err(), "{pointer}");
    }
    for offset in [0, 4, 45] {
        let mut program = need(account_bytes(
            &original["value"][1],
            LOADER,
            false,
            MAX_PROGRAM_BYTES,
        ));
        program[offset] ^= 255;
        let mut response = original.clone();
        response["value"][1] = encoded(LOADER, false, &program);
        assert!(snapshot(&response, &data, 100, 1000).is_err());
    }
    let mut program = need(account_bytes(&original["value"][0], LOADER, true, 36));
    program[4] ^= 1;
    assert!(program_data_address(&encoded(LOADER, true, &program)).is_err());
}
#[test]
fn attester_state_rejects_truncation_wrong_domain_pause_duplicates_and_forged_quorums() {
    let original = state_bytes();
    for size in 0..original.len() {
        assert!(state(&original[..size]).is_err());
    }
    for offset in [0, 136, 137, 145, 149, 153] {
        let mut raw = original.clone();
        raw[offset] ^= 255;
        assert!(state(&raw).is_err(), "field {offset}");
    }
    let mut raw = original.clone();
    raw[217..225].fill(0);
    assert!(state(&raw).is_err());
    let mut raw = original.clone();
    raw[185..217].copy_from_slice(&original[153..185]);
    assert!(state(&raw).is_err());
    let mut raw = original.clone();
    raw[153..185].fill(0);
    assert!(state(&raw).is_err());
    // A reduced Borsh vector may leave allocated bytes; only the active vector
    // determines keys. Trailing bytes must not add a second enabled attester.
    let mut raw = original;
    raw[145..149].copy_from_slice(&1u32.to_le_bytes());
    raw[149..153].copy_from_slice(&1u32.to_le_bytes());
    raw[185..193].copy_from_slice(&8192u64.to_le_bytes());
    let (_, threshold, keys) = need(state(&raw));
    assert_eq!(threshold, 1);
    assert_eq!(keys.len(), 1);
    assert!(!keys.contains(&vec![36; 20]));
}
