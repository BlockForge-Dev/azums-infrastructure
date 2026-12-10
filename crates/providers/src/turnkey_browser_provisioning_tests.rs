//! No external calls: actual stamping, frozen request and readback validation.
use super::*;
use uuid::Uuid;

const PUBLIC: &str = "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";
const TIME: u64 = 1_795_500_000_000;

fn need<T, E: std::fmt::Debug>(value: std::result::Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("browser provisioning local fixture: {e:?}"))
}

fn platform() -> Turnkey {
    let rng = SystemRandom::new();
    let bytes = need(EcdsaKeyPair::generate_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        &rng,
    ));
    Turnkey {
        http: need(client()),
        key: TurnkeyP256ApiKey {
            key: need(EcdsaKeyPair::from_pkcs8(
                &ECDSA_P256_SHA256_ASN1_SIGNING,
                bytes.as_ref(),
                &rng,
            )),
        },
        organization: Uuid::from_u128(1),
        role: "platform_staging".into(),
        #[cfg(feature = "local-lab")]
        lab: None,
    }
}

fn original(p: &Turnkey) -> Value {
    need(p.browser_provisioning_body(Uuid::from_u128(7), PUBLIC, TIME))
}

fn readback(body: &Value) -> Value {
    json!({"activity":{
        "id":Uuid::from_u128(2),"organizationId":Uuid::from_u128(1),
        "type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","status":"ACTIVITY_STATUS_COMPLETED",
        "intent":{"createSubOrganizationIntentV8":body["parameters"]},
        "result":{"createSubOrganizationResultV8":{"subOrganizationId":Uuid::from_u128(3),"wallet":{"walletId":Uuid::from_u128(4)}}},
        "votes":[{"userId":Uuid::from_u128(5),"activityId":Uuid::from_u128(2),"selection":"VOTE_SELECTION_APPROVED","scheme":"SIGNATURE_SCHEME_TK_API_P256"}]
    }})
}

fn inspect(raw: &Value, body: &Value) -> Result<(Uuid, Uuid, Uuid)> {
    inspect_browser_provisioning_activity(raw, Uuid::from_u128(1), Uuid::from_u128(5), body)
}

#[test]
fn scale_activity_match_is_bound_to_one_verified_child_and_original_service() {
    let body = original(&platform());
    let good = readback(&body)["activity"].clone();
    let find = |rows: &[Value]| {
        browser_provisioning_exact_match(
            Uuid::from_u128(1),
            Uuid::from_u128(5),
            Uuid::from_u128(3),
            &body,
            rows,
        )
    };
    assert_eq!(
        need(find(std::slice::from_ref(&good))),
        Some(Uuid::from_u128(2))
    );
    let mut unrelated = good.clone();
    unrelated["intent"]["createSubOrganizationIntentV8"]["subOrganizationName"] =
        json!("unrelated older request");
    assert_eq!(need(find(&vec![unrelated; 100])), None);
    for change in ["child", "author", "duplicate", "original_time"] {
        let mut changed = good.clone();
        let mut rows = vec![good.clone()];
        match change {
            "child" => {
                changed["result"]["createSubOrganizationResultV8"]["subOrganizationId"] =
                    json!(Uuid::from_u128(80))
            }
            "author" => changed["votes"][0]["userId"] = json!(Uuid::from_u128(81)),
            "original_time" => changed["timestampMs"] = json!((TIME + 1).to_string()),
            _ => {
                changed["id"] = json!(Uuid::from_u128(82));
                changed["votes"][0]["activityId"] = changed["id"].clone();
            }
        }
        if change == "duplicate" {
            rows.push(changed);
        } else {
            rows = vec![changed];
        }
        assert!(find(&rows).is_err(), "{change}");
    }
}

#[test]
fn browser_provisioning_body_binds_original_customer_root_and_two_accounts() {
    let mut p = platform();
    let body = original(&p);
    assert_eq!(body.as_object().map(|v| v.len()), Some(4));
    assert_eq!(
        body["parameters"],
        need(crate::browser_oneoff::parameters(
            Uuid::from_u128(7),
            PUBLIC
        ))
    );
    assert_eq!(
        body["parameters"]["rootUsers"][0]["apiKeys"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        body["parameters"]["wallet"]["accounts"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert!(
        p.browser_provisioning_body(Uuid::nil(), PUBLIC, TIME)
            .is_err()
    );
    for time in [0, 999_999_999_999, 10_000_000_000_000, u64::MAX] {
        assert!(
            p.browser_provisioning_body(Uuid::from_u128(7), PUBLIC, time)
                .is_err()
        );
    }
    let own = hex(p.key.key.public_key().as_ref());
    assert!(
        p.browser_provisioning_body(Uuid::from_u128(7), &own, TIME)
            .is_err()
    );
    p.role = "customer_local".into();
    assert!(
        p.browser_provisioning_body(Uuid::from_u128(7), PUBLIC, TIME)
            .is_err()
    );
}

#[tokio::test]
async fn changed_browser_provisioning_never_reaches_transport() {
    let p = platform();
    let body = original(&p);
    for pointer in [
        "/extra",
        "/organizationId",
        "/type",
        "/parameters/disableEmailRecovery",
        "/parameters/rootQuorumThreshold",
        "/parameters/rootUsers/0/apiKeys/0/publicKey",
        "/parameters/wallet/accounts/0/path",
    ] {
        let mut changed = body.clone();
        if pointer == "/extra" {
            changed["extra"] = json!(true);
        } else {
            *need(changed.pointer_mut(pointer).ok_or("fixture pointer")) = json!("altered");
        }
        assert!(
            p.submit_browser_provisioning(Uuid::from_u128(7), PUBLIC, &changed)
                .await
                .is_err(),
            "{pointer}"
        );
    }
    assert!(
        p.submit_browser_provisioning(Uuid::from_u128(8), PUBLIC, &body)
            .await
            .is_err()
    );
}

#[test]
fn browser_provisioning_readback_requires_exact_completed_intent_and_service_vote() {
    let body = original(&platform());
    let good = readback(&body);
    assert_eq!(
        need(inspect(&good, &body)),
        (Uuid::from_u128(2), Uuid::from_u128(3), Uuid::from_u128(4))
    );
    for (pointer, value) in [
        ("/activity/id", json!(Uuid::nil())),
        ("/activity/organizationId", json!(Uuid::from_u128(9))),
        ("/activity/type", json!("ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2")),
        ("/activity/status", json!("ACTIVITY_STATUS_PENDING")),
        (
            "/activity/intent/createSubOrganizationIntentV8/disableEmailRecovery",
            json!(false),
        ),
        ("/activity/votes/0/userId", json!(Uuid::from_u128(9))),
        ("/activity/votes/0/activityId", json!(Uuid::from_u128(9))),
        (
            "/activity/votes/0/selection",
            json!("VOTE_SELECTION_REJECTED"),
        ),
        (
            "/activity/votes/0/scheme",
            json!("SIGNATURE_SCHEME_TK_WEBAUTHN"),
        ),
        (
            "/activity/result/createSubOrganizationResultV8/subOrganizationId",
            json!(Uuid::from_u128(1)),
        ),
        (
            "/activity/result/createSubOrganizationResultV8/wallet/walletId",
            json!(Uuid::nil()),
        ),
    ] {
        let mut changed = good.clone();
        *need(changed.pointer_mut(pointer).ok_or("fixture pointer")) = value;
        assert!(inspect(&changed, &body).is_err(), "{pointer}");
    }
    for votes in [
        json!([]),
        json!([
            good["activity"]["votes"][0].clone(),
            good["activity"]["votes"][0].clone()
        ]),
    ] {
        let mut changed = good.clone();
        changed["activity"]["votes"] = votes;
        assert!(inspect(&changed, &body).is_err());
    }
}

#[test]
fn browser_provisioning_optional_timestamps_reject_wrong_echo_and_invalid_window() {
    let body = original(&platform());
    let mut raw = readback(&body);
    raw["activity"]["timestampMs"] = body["timestampMs"].clone();
    raw["activity"]["createdAt"] = json!({"seconds":(TIME / 1000).to_string(),"nanos":"0"});
    assert!(inspect(&raw, &body).is_ok());
    raw["activity"]["timestampMs"] = json!((TIME + 1).to_string());
    assert!(inspect(&raw, &body).is_err());
    raw["activity"]["timestampMs"] = body["timestampMs"].clone();
    for created in [
        json!({"seconds":(TIME / 1000 - 301).to_string()}),
        json!({"seconds":(TIME / 1000 + 3601).to_string()}),
        json!({"seconds":(TIME / 1000).to_string(),"nanos":"1000000000"}),
        json!({"seconds":"not-a-time"}),
    ] {
        raw["activity"]["createdAt"] = created;
        assert!(inspect(&raw, &body).is_err());
    }
}

#[test]
fn browser_provisioning_pages_reject_conflicts_duplicates_and_unbounded_results() {
    let body = original(&platform());
    let row = readback(&body)["activity"].clone();
    let page = json!({"activities":[row.clone()]});
    let mut seen = std::collections::BTreeSet::new();
    assert_eq!(
        need(browser_provisioning_page(
            Uuid::from_u128(1),
            &page,
            &mut seen
        ))
        .len(),
        1
    );
    assert!(browser_provisioning_page(Uuid::from_u128(1), &page, &mut seen).is_err());
    for wrong in [
        json!({}),
        json!({"activities":vec![row.clone();101]}),
        json!({"activities":[row.clone(),row.clone()]}),
    ] {
        assert!(
            browser_provisioning_page(
                Uuid::from_u128(1),
                &wrong,
                &mut std::collections::BTreeSet::new()
            )
            .is_err()
        );
    }
    let mut wrong = row;
    wrong["organizationId"] = json!(Uuid::from_u128(9));
    assert!(
        browser_provisioning_page(
            Uuid::from_u128(1),
            &json!({"activities":[wrong]}),
            &mut std::collections::BTreeSet::new()
        )
        .is_err()
    );
}
