use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    expected_revision: i64,
    enabled: bool,
    max_operation_raw: String,
    max_daily_raw: String,
    recipients: Vec<String>,
    wallet_ids: Vec<Uuid>,
    testnet_unscreened_acknowledged: bool,
    #[serde(default)]
    base_fee_estimates_acknowledged: bool,
    valid_for_seconds: u64,
}
pub(super) async fn read(state: &IdentityState, org: Uuid) -> Result<Value> {
    let raw:Option<String>=db::query_scalar("SELECT json_build_object('id',id,'revision',revision,'enabled',enabled,'max_operation_raw',max_operation_raw::text,'max_daily_raw',max_daily_raw::text,'recipients',recipients,'wallet_ids',wallet_ids,'testnet_unscreened_acknowledged',testnet_unscreened_acknowledged,'base_fee_estimates_acknowledged',base_fee_estimates_acknowledged,'expires_at',expires_at)::text FROM native_transfer_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1").bind(org).fetch_optional(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"policy":raw.map(|s|decode(&s)).transpose()?,"dispatch_enabled":transfers::dispatch_enabled(),"real_money_enabled":false,"external_compliance_clearance":false}),
    )
}
pub(super) async fn change(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Change = parse(body)?;
    canonical_amount(&input.max_operation_raw)?;
    let daily = input
        .max_daily_raw
        .parse::<u64>()
        .map_err(|_| bad("canonical daily raw units required"))?;
    if daily.to_string() != input.max_daily_raw
        || daily
            < input
                .max_operation_raw
                .parse::<u64>()
                .map_err(|_| internal())?
        || daily > 1_000_000_000
        || !input.testnet_unscreened_acknowledged
        || !(60..=86400).contains(&input.valid_for_seconds)
        || input.wallet_ids.is_empty()
        || input.wallet_ids.len() > 100
        || input.recipients.is_empty()
        || input.recipients.len() > 100
    {
        return Err(bad("explicit bounded testnet policy required"));
    }
    let mut recipients = std::collections::BTreeSet::new();
    for address in input.recipients {
        let address = if address.starts_with("0x") {
            azums_providers::native::evm_address(&address).map_err(bad)?;
            address.to_ascii_lowercase()
        } else {
            azums_providers::native::solana_public(&address).map_err(bad)?;
            address
        };
        if !recipients.insert(address) {
            return Err(bad("policy recipients must be distinct"));
        }
    }
    let ids: std::collections::BTreeSet<_> = input.wallet_ids.iter().copied().collect();
    if ids.len() != input.wallet_ids.len() {
        return Err(bad("policy wallets must be distinct"));
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let revision: i64 = db::query_scalar(
        "SELECT COALESCE(max(revision),0) FROM native_transfer_policies WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_one(&mut *tx)
    .await?;
    if revision != input.expected_revision {
        return Err(conflict("policy changed; review its current version"));
    }
    for id in &ids {
        let owned:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE a.id=$1 AND a.organization_id=$2 AND a.environment='staging' AND e.state='connected')").bind(id).bind(org).fetch_one(&mut *tx).await?;
        if !owned {
            return Err(missing());
        }
    }
    let id = Uuid::new_v4();
    db::query("WITH t AS(SELECT clock_timestamp() AS stamp) INSERT INTO native_transfer_policies(id,organization_id,revision,enabled,max_operation_raw,max_daily_raw,recipients,wallet_ids,testnet_unscreened_acknowledged,created_by,created_at,expires_at,base_fee_estimates_acknowledged) SELECT $1,$2,$3,$4,$5::numeric,$6::numeric,$7::jsonb,$8::jsonb,true,$9,stamp,stamp+($10*interval '1 second'),$11 FROM t")
 .bind(id).bind(org).bind(revision+1).bind(input.enabled).bind(&input.max_operation_raw).bind(&input.max_daily_raw).bind(serde_json::to_string(&recipients).map_err(|_|internal())?).bind(serde_json::to_string(&ids).map_err(|_|internal())?).bind(user).bind(input.valid_for_seconds as i64).bind(input.base_fee_estimates_acknowledged).execute(&mut *tx).await?;
    audit(&mut tx,Some(org),user,"native.financial_policy_changed",id,request,json!({"revision":revision+1,"testnet":true,"signing_authority_granted":false,"external_compliance_clearance":false})).await?;
    tx.commit().await?;
    read(state, org).await
}
