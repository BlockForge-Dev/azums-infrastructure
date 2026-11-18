//! One unfunded, device-local control proof. No broadcast or financial admission.
use crate::{Network, Result, alchemy::Alchemy, native, operator::save_report, turnkey::Turnkey};
use ring::signature::{ED25519, UnparsedPublicKey};
use secp256k1::{
    Message, Secp256k1,
    ecdsa::{RecoverableSignature, RecoveryId},
};
use serde_json::{Value, json};
use std::{fs::OpenOptions, io::Write, path::Path};
use uuid::Uuid;

fn read(path: &Path) -> Result<Value> {
    let raw = std::fs::read(path).map_err(|_| "original local evidence unavailable")?;
    if raw.len() > 2_097_152 {
        return Err("local evidence exceeds bound");
    }
    serde_json::from_slice(&raw).map_err(|_| "invalid local evidence")
}
fn uuid(value: &Value) -> Result<Uuid> {
    value
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or("provider identifier missing")
}
fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    value
        .get(name)
        .and_then(Value::as_str)
        .ok_or("provider field missing")
}
fn empty(value: &Value, name: &str) -> bool {
    value
        .get(name)
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty)
}
fn verify_challenge(
    network: Network,
    address: &str,
    payload: &[u8],
    signature: &Value,
) -> Result<()> {
    let r = native::unhex(field(signature, "r")?)?;
    let s = native::unhex(field(signature, "s")?)?;
    if r.len() != 32 || s.len() != 32 {
        return Err("control signature must contain exact scalars");
    }
    let compact = [r, s].concat();
    match network {
        Network::SolanaDevnet => UnparsedPublicKey::new(&ED25519, native::solana_public(address)?)
            .verify(payload, &compact)
            .map_err(|_| "customer Ed25519 control signature invalid"),
        Network::BaseSepolia => {
            let v = native::unhex(field(signature, "v")?)?;
            if v.len() != 1 || v[0] > 1 {
                return Err("control recovery ID invalid");
            }
            let recovery =
                RecoveryId::try_from(i32::from(v[0])).map_err(|_| "control recovery ID invalid")?;
            let sig = RecoverableSignature::from_compact(&compact, recovery)
                .map_err(|_| "control signature invalid")?;
            let key = Secp256k1::verification_only()
                .recover_ecdsa(Message::from_digest(native::keccak(payload)), &sig)
                .map_err(|_| "control public-key recovery failed")?;
            if !native::ethereum_public_address(&key).eq_ignore_ascii_case(address) {
                return Err("customer control signature belongs to another address");
            }
            Ok(())
        }
    }
}

pub(crate) async fn run(
    platform_file: &Path,
    customer_file: &Path,
    creation_file: &Path,
    alchemy_file: &Path,
    report_file: &Path,
) -> Result<()> {
    // One attempt per original proof file: uncertain provider signing is not retried.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(report_file)
        .map_err(|_| "original control proof exists; reconcile instead of repeating")?;
    file.write_all(
        br#"{"status":"in_progress","funding_enabled":false,"broadcast_enabled":false}"#,
    )
    .and_then(|_| file.sync_all())
    .map_err(|_| "control dispatch persistence failed")?;
    let result = verify(
        platform_file,
        customer_file,
        creation_file,
        alchemy_file,
        report_file,
    )
    .await;
    if let Err(reason) = result {
        let mut report = read(report_file)?;
        report["status"] = json!("INCOMPLETE");
        report["reason"] = json!(reason);
        save_report(report_file, &report)?;
    }
    result
}

async fn verify(
    platform_file: &Path,
    customer_file: &Path,
    creation_file: &Path,
    alchemy_file: &Path,
    report_file: &Path,
) -> Result<()> {
    let created = read(creation_file)?;
    if created.pointer("/activity/status").and_then(Value::as_str)
        != Some("ACTIVITY_STATUS_COMPLETED")
    {
        return Err("completed original provisioning activity required");
    }
    let result = created
        .pointer("/activity/result/createSubOrganizationResultV8")
        .ok_or("original customer creation result missing")?;
    let child = uuid(&result["subOrganizationId"])?;
    let wallet = uuid(&result["wallet"]["walletId"])?;
    let original_roots = result["rootUserIds"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("one original customer root required")?;
    let root = uuid(&original_roots[0])?;
    let dispatch = read(&creation_file.with_extension("dispatch.json"))?;
    let platform = Turnkey::load("staging", platform_file)?;
    let platform_identity = platform.validate_platform_identity().await?;
    if child == platform.organization {
        return Err("independent customer child required");
    }
    let customer = Turnkey::bind_customer(
        customer_file,
        child,
        field(&dispatch, "customer_public_key_sha256")?,
    )?;
    if customer.public_key() == platform.public_key() {
        return Err("customer credential is not independent");
    }
    let identity = customer.whoami().await?;
    if uuid(&identity["organizationId"])? != child || uuid(&identity["userId"])? != root {
        return Err("customer identity does not match original root and organization");
    }
    let config = customer.configs(child).await?;
    if config
        .pointer("/configs/quorum/threshold")
        .and_then(Value::as_u64)
        != Some(1)
        || config
            .pointer("/configs/quorum/userIds")
            .and_then(Value::as_array)
            != Some(original_roots)
    {
        return Err("customer-exclusive root quorum not verified");
    }
    let features = config
        .pointer("/configs/features")
        .and_then(Value::as_array)
        .ok_or("customer feature state unavailable")?;
    let prohibited = [
        "FEATURE_NAME_ROOT_USER_EMAIL_RECOVERY",
        "FEATURE_NAME_EMAIL_RECOVERY",
        "FEATURE_NAME_EMAIL_AUTH",
        "FEATURE_NAME_SMS_AUTH",
        "FEATURE_NAME_OTP_EMAIL_AUTH",
        "FEATURE_NAME_AUTH_PROXY",
    ];
    if features.iter().any(|v| {
        v.get("name")
            .and_then(Value::as_str)
            .is_some_and(|n| prohibited.contains(&n))
    }) {
        return Err("customer recovery or delegated authentication override detected");
    }
    let users = customer.users(child).await?;
    let list = users["users"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("exactly one customer user required")?;
    let user = &list[0];
    let keys = user["apiKeys"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("exactly one independent customer API key required")?;
    if uuid(&user["userId"])? != root
        || field(&keys[0]["credential"], "publicKey")? != customer.public_key()
        || !empty(user, "authenticators")
        || !empty(user, "oauthProviders")
        || !empty(user, "walletAuthenticators")
    {
        return Err("customer-exclusive credentials not verified");
    }
    // The authenticated parent must actually be able to read this child before denial probes.
    let parent_users = platform.users(child).await?;
    if parent_users["users"].as_array() != users["users"].as_array() {
        return Err("authenticated parent-child visibility mismatch");
    }
    let accounts = customer
        .request(
            "/public/v1/query/list_wallet_accounts",
            json!({"organizationId":child,"walletId":wallet}),
        )
        .await?;
    let accounts = accounts["accounts"]
        .as_array()
        .filter(|v| v.len() == 2)
        .ok_or("two original wallet accounts required")?;
    let alchemy = Alchemy::load("staging", alchemy_file)?;
    let mut report = json!({"status":"in_progress","scope":"ONE_UNFUNDED_CUSTOMER_CONTROL_PROOF_ONLY","platform_identity":platform_identity,"customer_organization":child,"customer_root_user":root,"wallet_id":wallet,"customer_exclusive_root_verified":true,"customer_exclusive_credentials_verified":true,"recovery_overrides_absent":true,"customer_key_uploaded":false,"funding_enabled":false,"broadcast_enabled":false,"production_approved":false,"accounts":[],"platform_denials":[]});
    save_report(report_file, &report)?;
    let mut proofs = Vec::new();
    let mut denials = Vec::new();
    for (network, format, curve, path) in [
        (
            Network::SolanaDevnet,
            "ADDRESS_FORMAT_SOLANA",
            "CURVE_ED25519",
            "m/44'/501'/0'/0'",
        ),
        (
            Network::BaseSepolia,
            "ADDRESS_FORMAT_ETHEREUM",
            "CURVE_SECP256K1",
            "m/44'/60'/0'/0/0",
        ),
    ] {
        let account = accounts
            .iter()
            .find(|v| v["addressFormat"] == format)
            .ok_or("original network account missing")?;
        if account["curve"] != curve
            || account["path"] != path
            || uuid(&account["organizationId"])? != child
            || uuid(&account["walletId"])? != wallet
        {
            return Err("original wallet account binding mismatch");
        }
        let address = field(account, "address")?;
        let network_identity = alchemy.verify_network(network).await?;
        let balance = match network {
            Network::SolanaDevnet => {
                native::solana_public(address)?;
                let value = alchemy
                    .read(
                        network,
                        "getBalance",
                        json!([address,{"commitment":"finalized"}]),
                    )
                    .await?;
                if value["value"].as_u64() != Some(0) {
                    return Err("test wallet is not unfunded");
                }
                "0".to_owned()
            }
            Network::BaseSepolia => {
                native::evm_address(address)?;
                let value = alchemy
                    .read(network, "eth_getBalance", json!([address, "latest"]))
                    .await?;
                if value.as_str() != Some("0x0") {
                    return Err("test wallet is not unfunded");
                }
                "0".to_owned()
            }
        };
        let challenge = format!(
            "AZUMS_UNFUNDED_CONTROL_PROOF_V1_NOT_A_TRANSACTION\nnetwork={}\norganization={child}\nwallet={wallet}\nnonce={}",
            network.name(),
            Uuid::new_v4()
        );
        let keccak = network == Network::BaseSepolia;
        let signed = customer
            .customer_sign(address, challenge.as_bytes(), keccak)
            .await?;
        if signed.pointer("/activity/status").and_then(Value::as_str)
            != Some("ACTIVITY_STATUS_COMPLETED")
        {
            return Err("customer signature outcome unresolved; do not repeat");
        }
        let signature = signed
            .pointer("/activity/result/signRawPayloadResult")
            .ok_or("customer signature result missing")?;
        verify_challenge(network, address, challenge.as_bytes(), signature)?;
        proofs.push(json!({"network":network,"address":address,"network_identity":network_identity,"native_balance_raw":balance,"challenge":challenge,"signature":signature,"signature_verified":true,"provider_activity_id":signed.pointer("/activity/id")}));
        report["accounts"] = json!(proofs);
        save_report(report_file, &report)?;
        let denied=platform.denial_evidence(child,"/public/v1/submit/sign_raw_payload","ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2",json!({"signWith":address,"payload":native::hex(challenge.as_bytes()),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":if keccak{"HASH_FUNCTION_KECCAK256"}else{"HASH_FUNCTION_NOT_APPLICABLE"}})).await?;
        denials.push(
            json!({"operation":"customer_challenge_signing","network":network,"result":denied}),
        );
        report["platform_denials"] = json!(denials);
        save_report(report_file, &report)?;
    }
    let denied = platform
        .denial_evidence(
            child,
            "/public/v1/submit/export_wallet",
            "ACTIVITY_TYPE_EXPORT_WALLET",
            json!({"walletId":wallet,"targetPublicKey":customer.export_recipient_public()}),
        )
        .await?;
    denials.push(json!({"operation":"wallet_export_to_customer_only_recipient","result":denied}));
    report["platform_denials"] = json!(denials);
    save_report(report_file, &report)?;
    // A valid no-op quorum write tests authority without ever adding the platform.
    let denied = platform
        .denial_evidence(
            child,
            "/public/v1/submit/update_root_quorum",
            "ACTIVITY_TYPE_UPDATE_ROOT_QUORUM",
            json!({"threshold":1,"userIds":original_roots}),
        )
        .await?;
    denials.push(json!({"operation":"unchanged_customer_root_quorum_write","result":denied}));
    let after = customer.configs(child).await?;
    if after.pointer("/configs/quorum") != config.pointer("/configs/quorum") {
        return Err("customer root quorum changed unexpectedly");
    }
    platform.validate_platform_identity().await?;
    let passed = denials.iter().all(|v| {
        v.pointer("/result/conclusive_permission_denial")
            .and_then(Value::as_bool)
            == Some(true)
    });
    report["platform_denials"] = json!(denials);
    report["root_quorum_unchanged"] = json!(true);
    report["status"] = json!(if passed { "PASS" } else { "INCOMPLETE" });
    save_report(report_file, &report)?;
    if !passed {
        return Err(
            "not all platform denials are conclusive; remove provisioning permission and review retained evidence",
        );
    }
    println!(
        "Genuine unfunded customer control proof completed; no funding or broadcast occurred."
    );
    Ok(())
}

/// Read-only verification after the founder removes the temporary rule.
/// Never probes revocation by attempting to create a second organization.
pub(crate) async fn finish(
    platform_file: &Path,
    creation_file: &Path,
    alchemy_file: &Path,
    policy_before_file: &Path,
    report_file: &Path,
) -> Result<()> {
    let created = read(creation_file)?;
    let original = created
        .pointer("/activity/result/createSubOrganizationResultV8")
        .ok_or("original customer creation missing")?;
    let child = uuid(&original["subOrganizationId"])?;
    let wallet = uuid(&original["wallet"]["walletId"])?;
    let before = read(policy_before_file)?;
    let policy_id = field(&before["policy"], "policyId")?;
    let policy_name = field(&before["policy"], "policyName")?;
    let platform = Turnkey::load("staging", platform_file)?;
    let identity = platform.validate_platform_identity().await?;
    let policies = platform
        .request(
            "/public/v1/query/list_policies",
            json!({"organizationId":platform.organization}),
        )
        .await?;
    let policies = policies["policies"]
        .as_array()
        .ok_or("provider policy list unavailable")?;
    if policies
        .iter()
        .any(|v| v["policyId"] == policy_id || v["policyName"] == policy_name)
    {
        return Err("temporary policy still exists; deletion not verified");
    }
    let children = platform
        .request(
            "/public/v1/query/list_suborgs",
            json!({"organizationId":platform.organization}),
        )
        .await?;
    let children = children["organizationIds"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("expected exactly one retained unfunded customer organization")?;
    if uuid(&children[0])? != child {
        return Err("retained child differs from original creation");
    }
    let config = platform.configs(child).await?;
    if config.pointer("/configs/quorum/userIds") != Some(&original["rootUserIds"])
        || config
            .pointer("/configs/quorum/threshold")
            .and_then(Value::as_u64)
            != Some(1)
    {
        return Err("customer root changed after permission removal");
    }
    let accounts = platform
        .request(
            "/public/v1/query/list_wallet_accounts",
            json!({"organizationId":child,"walletId":wallet}),
        )
        .await?;
    let accounts = accounts["accounts"]
        .as_array()
        .filter(|v| v.len() == 2)
        .ok_or("two retained original accounts required")?;
    let alchemy = Alchemy::load("staging", alchemy_file)?;
    let mut balances = Vec::new();
    for (network, format) in [
        (Network::SolanaDevnet, "ADDRESS_FORMAT_SOLANA"),
        (Network::BaseSepolia, "ADDRESS_FORMAT_ETHEREUM"),
    ] {
        alchemy.verify_network(network).await?;
        let account = accounts
            .iter()
            .find(|v| v["addressFormat"] == format)
            .ok_or("retained account missing")?;
        if uuid(&account["organizationId"])? != child || uuid(&account["walletId"])? != wallet {
            return Err("retained account context mismatch");
        }
        let address = field(account, "address")?;
        let zero = match network {
            Network::SolanaDevnet => {
                alchemy
                    .read(
                        network,
                        "getBalance",
                        json!([address,{"commitment":"finalized"}]),
                    )
                    .await?["value"]
                    .as_u64()
                    == Some(0)
            }
            Network::BaseSepolia => {
                alchemy
                    .read(network, "eth_getBalance", json!([address, "latest"]))
                    .await?
                    .as_str()
                    == Some("0x0")
            }
        };
        if !zero {
            return Err("retained proof wallet is no longer unfunded");
        }
        balances.push(json!({"network":network,"address":address,"native_balance_raw":"0"}));
    }
    save_report(
        report_file,
        &json!({
            "status":"PASS","scope":"TEMPORARY_POLICY_REMOVAL_AND_ONE_UNFUNDED_CHILD_RETENTION",
            "source":"genuine_turnkey_and_alchemy_readonly_apis","removed_policy_id":policy_id,
            "temporary_rule_absent":true,"remaining_parent_policies":policies.len(),
            "child_organizations_count":1,"customer_organization":child,"wallet_id":wallet,
            "customer_root_unchanged":true,"platform_identity":identity,
            "parent_default_read_access_retained":true,"balances":balances,
            "second_creation_attempted":false,"new_signatures_requested":false,
            "funding_enabled":false,"broadcast_enabled":false,"production_approved":false
        }),
    )?;
    println!(
        "Temporary provisioning rule removal verified; one unfunded customer workspace preserved."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn control_signatures_bind_the_challenge_and_expected_account() {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let key = Ed25519KeyPair::from_seed_unchecked(&[9; 32])
            .unwrap_or_else(|_| panic!("isolated Ed25519 key"));
        let message = b"AZUMS_UNFUNDED_CONTROL_PROOF_V1_NOT_A_TRANSACTION";
        let raw = key.sign(message);
        let raw = raw.as_ref();
        let sig = json!({"r":native::hex(&raw[..32]),"s":native::hex(&raw[32..]),"v":"00"});
        let address = native::base58(key.public_key().as_ref());
        assert!(verify_challenge(Network::SolanaDevnet, &address, message, &sig).is_ok());
        assert!(verify_challenge(Network::SolanaDevnet, &address, b"changed", &sig).is_err());
        let secp = Secp256k1::new();
        let secret = secp256k1::SecretKey::from_byte_array([7; 32])
            .unwrap_or_else(|_| panic!("isolated secp256k1 key"));
        let (v, bytes) = secp
            .sign_ecdsa_recoverable(Message::from_digest(native::keccak(message)), &secret)
            .serialize_compact();
        let sig = json!({"r":native::hex(&bytes[..32]),"s":native::hex(&bytes[32..]),"v":format!("{:02x}",i32::from(v))});
        let address =
            native::ethereum_public_address(&secp256k1::PublicKey::from_secret_key(&secp, &secret));
        assert!(verify_challenge(Network::BaseSepolia, &address, message, &sig).is_ok());
        assert!(verify_challenge(Network::BaseSepolia, &address, b"changed", &sig).is_err());
        assert!(
            verify_challenge(
                Network::BaseSepolia,
                "0x1111111111111111111111111111111111111111",
                message,
                &sig
            )
            .is_err()
        );
    }
}
